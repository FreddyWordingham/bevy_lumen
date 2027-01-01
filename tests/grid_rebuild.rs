//! Compare incremental gameplay updates against fresh grids under deterministic map edits.

use std::collections::HashSet;

use bevy::prelude::*;
use bevy_lumen::IlluminationGrid;

const GRID_ORIGIN: IVec2 = ivec2(-8, -4);
const GRID_SIZE: UVec2 = uvec2(17, 9);

fn stage_daylight(grid: &mut IlluminationGrid, sun_ray: IVec2) {
    // Each direction has unique levels, so a premature colour update is observable.
    let open_sky_level = (sun_ray.as_vec2().dot(vec2(13.0, 1.0)) + 80.0) / 128.0;
    grid.set_daylight(
        open_sky_level,
        open_sky_level * 0.5,
        open_sky_level * 0.25,
        sun_ray.as_vec2() + vec2(0.1, -0.2),
    )
    .unwrap();
}

fn toggle(cells: &mut HashSet<IVec2>, cell: IVec2) {
    if !cells.insert(cell) {
        cells.remove(&cell);
    }
}

#[test]
fn incremental_samples_match_fresh_grids_through_clock_and_map_edits() {
    let sun_rays = [
        ivec2(5, 2),
        ivec2(4, 4),
        ivec2(-3, 1),
        ivec2(-4, -4),
        ivec2(0, -3),
        ivec2(3, -1),
        IVec2::ZERO,
    ];

    // A fixed seed makes every failing edit sequence reproducible.
    let mut seed = 0x5eed_10d0_u32;
    let mut random_below = |upper_bound: u16| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        u16::try_from(seed % u32::from(upper_bound)).unwrap()
    };

    let mut grid = IlluminationGrid::new(GRID_ORIGIN, GRID_SIZE);
    let mut walls = HashSet::from([IVec2::X, IVec2::Y, ivec2(9, 0)]);
    let mut roofs = HashSet::new();
    let mut lamps = [None; 4];
    stage_daylight(&mut grid, sun_rays[0]);
    grid.flush(|cell| walls.contains(&cell), |_| false);

    let mut target_ray_index = 0;
    let mut published_ray_changes = 0_usize;
    for tick in 0..512 {
        // Alternate steady periods with bursts of rapid changes.
        if tick % 8 == 0 || tick % 64 >= 56 {
            target_ray_index = (target_ray_index + 1) % sun_rays.len();
        }
        stage_daylight(&mut grid, sun_rays[target_ray_index]);

        // Deliberately include blockers just beyond all four grid edges.
        let wall_cell = GRID_ORIGIN + ivec2(i32::from(random_below(21)) - 2, i32::from(random_below(13)) - 2);
        toggle(&mut walls, wall_cell);
        grid.mark_cell_dirty(wall_cell);

        let roof_cell = GRID_ORIGIN + ivec2(i32::from(random_below(17)), i32::from(random_below(9)));
        toggle(&mut roofs, roof_cell);
        grid.mark_roof_dirty(roof_cell);

        let lamp_id = random_below(4);
        let lamp = &mut lamps[usize::from(lamp_id)];
        if tick % 5 == 0 {
            *lamp = None;
            grid.remove_light(u32::from(lamp_id));
        } else {
            let lamp_position = if tick % 3 == 0 { wall_cell } else { roof_cell };
            let power = f32::from(random_below(9)) * 0.25;
            *lamp = Some((lamp_position, power));
            grid.set_light(u32::from(lamp_id), lamp_position, 4.5, power).unwrap();
        }

        let is_wall = |cell| walls.contains(&cell);
        let is_roofed = |cell| roofs.contains(&cell);
        let rebuild_budget = if tick % 11 == 0 {
            0
        } else {
            usize::from(random_below(45)) + 1
        };
        let previous_ray = grid.committed_sun_ray();
        grid.flush_budgeted(rebuild_budget, is_wall, is_roofed);

        let committed_ray = grid.committed_sun_ray();
        published_ray_changes += usize::from(committed_ray != previous_ray);
        assert_eq!(grid.sky_pending(), committed_ray != sun_rays[target_ray_index]);

        // Deliberately make some forecasts incorrect.
        // Predictions must leave the committed lighting unchanged.
        let prediction_offset = if tick % 17 == 0 { 2 } else { 1 };
        let predicted_ray = sun_rays[(target_ray_index + prediction_offset) % sun_rays.len()];
        let cells_prepared = grid.prepare_sky(predicted_ray.as_vec2(), 29, is_wall, is_roofed).unwrap();
        assert!(cells_prepared <= 29);
        assert_eq!(grid.committed_sun_ray(), committed_ray);

        // Rebuild the current map for the published direction, even if the clock has moved on.
        let mut rebuilt_grid = IlluminationGrid::new(GRID_ORIGIN, GRID_SIZE);
        stage_daylight(&mut rebuilt_grid, committed_ray);
        for (lamp_id, lamp) in (0_u32..).zip(lamps) {
            if let Some((lamp_position, power)) = lamp {
                rebuilt_grid.set_light(lamp_id, lamp_position, 4.5, power).unwrap();
            }
        }
        rebuilt_grid.flush(is_wall, is_roofed);

        for row in -4..=4 {
            for column in -8..=8 {
                let cell = ivec2(column, row);
                assert_eq!(
                    grid.sample(cell),
                    rebuilt_grid.sample(cell),
                    "tick {tick}, cell {cell}, ray {committed_ray}"
                );
            }
        }
    }

    assert!(
        published_ray_changes > 20,
        "expected repeated sky publication, got {published_ray_changes}"
    );
}
