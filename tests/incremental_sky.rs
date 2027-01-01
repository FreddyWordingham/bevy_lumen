use bevy::prelude::*;
use bevy_lumen::prelude::*;

fn row() -> IlluminationGrid {
    let mut grid = IlluminationGrid::new(IVec2::ZERO, uvec2(6, 1));

    grid.set_daylight(1.0, 0.25, 0.125, -Vec2::X).unwrap();

    grid.flush(|_| false, |_| false);

    grid
}

#[test]
fn publish_the_entire_sky_and_latest_levels_together() {
    let mut grid = IlluminationGrid::new(IVec2::ZERO, uvec2(6, 1));

    let wall = |p: IVec2| p.x == 2;

    grid.set_daylight(1.0, 0.25, 0.125, Vec2::ZERO).unwrap();

    grid.flush(wall, |_| false);

    for step in 1_u16..=3 {
        grid.set_daylight(f32::from(step), 0.5, 0.1, vec2(1.9, 0.0)).unwrap();

        let stats = grid.flush_budgeted(2, wall, |_| false);

        assert_eq!(stats.sky_cells, 2);
        assert_eq!(grid.sky_pending(), step < 3);

        for x in 0..6 {
            let expected = if step < 3 {
                1.0
            } else if x < 2 {
                0.5
            } else {
                3.0
            };

            assert_eq!(grid.get(ivec2(x, 0)), Some(expected),);
        }
    }

    assert_eq!(grid.committed_sun_ray(), ivec2(2, 0),);
}

#[test]
fn prediction_repairs_doors_and_roofs_before_publication() {
    let mut grid = row();

    let ray = vec2(2.0, 0.0);
    let door = ivec2(2, 0);
    let roof = ivec2(4, 0);

    // Calculate the entire predicted map.
    assert_eq!(grid.prepare_sky(ray, 6, |_| false, |_| false,), Ok(6),);

    // Change the geometry after prediction.
    grid.mark_cell_dirty(door);
    grid.mark_roof_dirty(roof);

    let solid = |p| p == door;
    let covered = |p| p == roof;

    grid.flush(solid, covered);

    // The current sun still points west.
    assert_eq!(grid.get(ivec2(3, 0)), Some(0.25),);

    assert_eq!(grid.get(IVec2::ZERO), Some(1.0),);

    // Repair the door, roof and affected cells.
    assert_eq!(grid.prepare_sky(ray, 6, solid, covered,), Ok(4),);

    grid.set_daylight(1.0, 0.25, 0.125, ray).unwrap();

    // The prepared map can be published without
    // any additional exposure calculations.
    assert_eq!(grid.flush_budgeted(0, solid, covered,).sky_cells, 0,);

    assert!(!grid.sky_pending());

    // Shadows now fall in the opposite direction.
    assert_eq!(grid.get(IVec2::ZERO), Some(0.25),);

    assert_eq!(grid.get(ivec2(3, 0)), Some(1.0),);

    assert!(grid.sample(roof).unwrap().roofed);
}

#[test]
fn a_paused_rebuild_does_not_delay_a_lamp_or_lock_in_a_request() {
    let mut grid = row();

    grid.set_daylight(0.5, 0.25, 0.1, Vec2::Y).unwrap();

    grid.set_light(7, IVec2::ZERO, 1.0, 2.0).unwrap();

    let stats = grid.flush_budgeted(0, |_| false, |_| false);

    assert_eq!(stats.sky_cells, 0);

    // The lamp is visible immediately.
    assert_eq!(grid.get(IVec2::ZERO), Some(3.0),);

    grid.remove_light(7);

    // Change the requested direction before any
    // rebuilding work has started.
    grid.set_daylight(0.5, 0.25, 0.1, Vec2::X).unwrap();

    grid.flush_budgeted(3, |_| false, |_| false);

    assert_eq!(grid.get(IVec2::ZERO), Some(1.0),);

    grid.flush_budgeted(3, |_| false, |_| false);

    assert_eq!(grid.committed_sun_ray(), IVec2::X,);
}
