//! Test budgeted sky updates, speculative exposure scans and local map edits.

use bevy::prelude::*;
use bevy_lumen::prelude::*;

fn west_lit_row() -> IlluminationGrid {
    let mut grid = IlluminationGrid::new(IVec2::ZERO, uvec2(6, 1));
    grid.set_daylight(1.0, 0.25, 0.125, -Vec2::X).unwrap();
    grid.flush(|_| false, |_| false);

    grid
}

#[test]
fn publish_the_entire_sky_and_latest_levels_together() {
    let mut grid = IlluminationGrid::new(IVec2::ZERO, uvec2(6, 1));
    let is_wall = |cell: IVec2| cell.x == 2;
    grid.set_daylight(1.0, 0.25, 0.125, Vec2::ZERO).unwrap();
    grid.flush(is_wall, |_| false);

    for step in 1_u16..=3 {
        grid.set_daylight(f32::from(step), 0.5, 0.1, vec2(1.9, 0.0)).unwrap();
        let stats = grid.flush_budgeted(2, is_wall, |_| false);
        assert_eq!(stats.sky_cells, 2);
        assert_eq!(grid.sky_pending(), step < 3);

        for column in 0..6 {
            let expected_light = if step < 3 {
                1.0
            } else if column < 2 {
                0.5
            } else {
                3.0
            };
            assert_eq!(grid.get(ivec2(column, 0)), Some(expected_light));
        }
    }
    assert_eq!(grid.committed_sun_ray(), ivec2(2, 0));
}

#[test]
fn prediction_repairs_doors_and_roofs_before_publication() {
    let mut grid = west_lit_row();
    let predicted_ray = vec2(2.0, 0.0);
    let door = ivec2(2, 0);
    let roof = ivec2(4, 0);

    // Calculate the entire predicted map.
    assert_eq!(grid.prepare_sky(predicted_ray, 6, |_| false, |_| false), Ok(6));

    // Change the geometry after prediction.
    grid.mark_cell_dirty(door);
    grid.mark_roof_dirty(roof);
    let is_solid = |cell| cell == door;
    let is_roofed = |cell| cell == roof;
    grid.flush(is_solid, is_roofed);

    // The current sun still points west.
    assert_eq!(grid.get(ivec2(3, 0)), Some(0.25));
    assert_eq!(grid.get(IVec2::ZERO), Some(1.0));

    // Repair the door, roof and affected cells.
    assert_eq!(grid.prepare_sky(predicted_ray, 6, is_solid, is_roofed), Ok(4));
    grid.set_daylight(1.0, 0.25, 0.125, predicted_ray).unwrap();

    // Publish the prepared map without recalculating exposure.
    assert_eq!(grid.flush_budgeted(0, is_solid, is_roofed).sky_cells, 0);
    assert!(!grid.sky_pending());

    // Shadows now fall in the opposite direction.
    assert_eq!(grid.get(IVec2::ZERO), Some(0.25));
    assert_eq!(grid.get(ivec2(3, 0)), Some(1.0));
    assert!(grid.sample(roof).unwrap().roofed);
}

#[test]
fn a_paused_rebuild_does_not_delay_a_lamp_or_lock_in_a_request() {
    let mut grid = west_lit_row();
    grid.set_daylight(0.5, 0.25, 0.1, Vec2::Y).unwrap();
    grid.set_light(7, IVec2::ZERO, 1.0, 2.0).unwrap();

    // The lamp contributes immediately even when the sky budget is zero.
    let stats = grid.flush_budgeted(0, |_| false, |_| false);
    assert_eq!(stats.sky_cells, 0);
    assert_eq!(grid.get(IVec2::ZERO), Some(3.0));
    grid.remove_light(7);

    // Change the requested direction before the rebuild starts.
    grid.set_daylight(0.5, 0.25, 0.1, Vec2::X).unwrap();
    grid.flush_budgeted(3, |_| false, |_| false);
    assert_eq!(grid.get(IVec2::ZERO), Some(1.0));

    grid.flush_budgeted(3, |_| false, |_| false);
    assert_eq!(grid.committed_sun_ray(), IVec2::X);
}

#[test]
fn edits_during_initialisation_and_invalidation_repair_scanned_cells() {
    let mut grid = IlluminationGrid::new(IVec2::ZERO, uvec2(4, 1));
    grid.set_daylight(1.0, 0.25, 0.125, Vec2::X).unwrap();
    grid.flush_budgeted(3, |_| false, |_| false);

    grid.mark_roof_dirty(IVec2::ZERO);
    grid.mark_cell_dirty(ivec2(2, 0));

    // Three cells need repair and the last cell has yet to be scanned.
    for step in 1..=4 {
        let stats = grid.flush_budgeted(1, |cell| cell.x == 2, |cell| cell == IVec2::ZERO);
        assert_eq!(stats.sky_cells, 1);
        assert_eq!(grid.sky_pending(), step < 4);
        assert_eq!(grid.sample(IVec2::ZERO).unwrap().roofed, step == 4);
    }
    assert_eq!(grid.get(IVec2::X), Some(0.25));

    // After a bulk map edit even a complete prediction must be discarded.
    grid.prepare_sky(-Vec2::X, 4, |_| false, |_| true).unwrap();
    grid.set_daylight(1.0, 0.25, 0.125, -Vec2::X).unwrap();
    grid.invalidate_all();
    grid.flush_budgeted(3, |_| false, |_| false);
    assert!(grid.sky_pending());
    assert!(grid.sample(IVec2::ZERO).unwrap().roofed);

    grid.flush_budgeted(1, |_| false, |_| false);
    assert!(!grid.sky_pending());
    assert!(!grid.sample(IVec2::ZERO).unwrap().roofed);
}

#[test]
fn advancing_clock_finishes_one_job_then_a_full_flush_uses_the_latest_request() {
    let mut grid = west_lit_row();

    for ray in [Vec2::Y, -Vec2::Y, Vec2::ONE] {
        grid.set_daylight(1.0, 0.25, 0.125, ray).unwrap();
        assert_eq!(grid.flush_budgeted(2, |_| false, |_| false).sky_cells, 2);
    }
    assert_eq!(grid.committed_sun_ray(), IVec2::Y);
    assert!(grid.sky_pending());
    assert_eq!(grid.prepare_sky(Vec2::X, 6, |_| false, |_| false), Ok(0));

    grid.flush_budgeted(1, |_| false, |_| false);
    grid.set_daylight(2.0, 0.5, 0.25, Vec2::X).unwrap();
    grid.flush(|_| false, |_| false);
    assert_eq!(grid.committed_sun_ray(), IVec2::X);
    assert_eq!(grid.get(IVec2::ZERO), Some(2.0));
    assert!(!grid.sky_pending());
}

#[test]
fn invalid_rays_preserve_a_partial_forecast_and_only_the_remainder_is_scanned() {
    let mut grid = west_lit_row();
    assert_eq!(grid.prepare_sky(Vec2::Y, 5, |_| false, |_| false), Ok(5));

    for invalid_ray in [Vec2::NAN, Vec2::INFINITY, vec2(-4096.5, 0.0), vec2(0.0, 4096.5)] {
        assert_eq!(
            grid.prepare_sky(invalid_ray, 3, |_| false, |_| false),
            Err(LightGridError::InvalidSky)
        );
        assert_eq!(grid.set_daylight(0.0, 0.0, 0.0, invalid_ray), Err(LightGridError::InvalidSky));
    }
    assert!(!grid.sky_pending());

    grid.set_daylight(1.0, 0.25, 0.125, vec2(-0.1, 1.2)).unwrap();
    assert_eq!(grid.flush(|_| false, |_| false).sky_cells, 1);
    assert_eq!(grid.committed_sun_ray(), IVec2::Y);
}

#[test]
fn returning_to_the_live_direction_cancels_a_scan_and_commits_new_levels() {
    let mut grid = west_lit_row();
    grid.set_daylight(2.0, 0.25, 0.125, Vec2::Y).unwrap();
    grid.flush_budgeted(2, |_| false, |_| false);
    grid.set_daylight(3.0, 0.25, 0.125, vec2(-1.2, 0.1)).unwrap();
    assert_eq!(grid.flush_budgeted(0, |_| false, |_| false).sky_cells, 0);
    assert!(!grid.sky_pending());
    assert_eq!(grid.committed_sun_ray(), -IVec2::X);
    assert_eq!(grid.get(IVec2::ZERO), Some(3.0));

    // The cancelled scan cannot occupy a subsequent request.
    grid.set_daylight(4.0, 0.25, 0.125, Vec2::X).unwrap();
    for _ in 0..3 {
        grid.flush_budgeted(2, |_| false, |_| false);
    }
    assert_eq!(grid.committed_sun_ray(), IVec2::X);
}

#[test]
fn exterior_blockers_repair_the_prediction_on_both_sides_of_a_corner() {
    let mut grid = west_lit_row();
    grid.prepare_sky(Vec2::ONE, 6, |_| false, |_| false).unwrap();

    grid.mark_cell_dirty(ivec2(6, 0));
    grid.mark_cell_dirty(ivec2(5, 1));
    grid.set_daylight(1.0, 0.25, 0.125, Vec2::ONE).unwrap();
    grid.flush(|cell| cell == ivec2(6, 0) || cell == ivec2(5, 1), |_| false);

    // The last ray passes exactly between the walls.
    // The adjacent ray ends in one.
    assert_eq!(grid.get(ivec2(5, 0)), Some(0.25));
    assert_eq!(grid.get(ivec2(4, 0)), Some(0.25));
    assert_eq!(grid.get(ivec2(3, 0)), Some(1.0));
}

#[test]
fn local_roof_edits_publish_even_when_the_rebuild_budget_is_zero() {
    let mut grid = west_lit_row();
    grid.set_daylight(2.0, 0.5, 0.25, Vec2::X).unwrap();
    grid.flush_budgeted(2, |_| false, |_| false);

    for _ in 0..3 {
        grid.mark_roof_dirty(IVec2::ZERO);
    }

    let is_roofed = |cell| cell == IVec2::ZERO;
    let stats = grid.flush_budgeted(0, |_| false, is_roofed);
    assert_eq!(stats.sky_cells, 1);
    assert_eq!(grid.get(IVec2::ZERO), Some(0.125));
    assert!(grid.sky_pending());

    // One repair and four new cells complete the replacement.
    assert_eq!(grid.flush_budgeted(5, |_| false, is_roofed).sky_cells, 5);
    assert_eq!(grid.get(IVec2::ZERO), Some(0.25));
    assert!(!grid.sky_pending());
}
