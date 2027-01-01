//! Test illumination, visibility and cache invalidation through the public grid API.

use std::f32::consts::FRAC_PI_4;

use bevy::prelude::*;
use bevy_lumen::{DirectionalLight, prelude::*};

#[test]
fn a_door_invalidates_sky_and_light_but_power_reuses_visibility() {
    let mut grid = IlluminationGrid::new(IVec2::ZERO, UVec2::new(5, 1));
    let door = IVec2::X;
    let bench = IVec2::new(2, 0);

    grid.set_daylight(1.0, 0.25, 0.125, vec2(-2.0, 0.0)).unwrap();
    grid.set_light(7, IVec2::ZERO, 4.0, 1.0).unwrap();

    // The door blocks both sunlight and the lamp.
    grid.flush(|cell| cell == door, |_| false);
    assert_eq!(grid.get(bench), Some(0.25));

    // Opening the door leaves the committed reading unchanged until the next flush.
    grid.mark_cell_dirty(door);
    assert_eq!(grid.get(bench), Some(0.25));

    let stats = grid.flush(|_| false, |_| false);
    assert_eq!(stats.lights_retraced, 1);
    assert_eq!(grid.get(bench), Some(1.25));

    // Cutting power reuses the cached lamp visibility.
    grid.set_light(7, IVec2::ZERO, 4.0, 0.0).unwrap();
    let stats = grid.flush(|_| false, |_| false);
    assert_eq!(stats.light_rays, 0);
    assert_eq!(grid.get(bench), Some(1.0));

    // Roofing the bench only changes its sky exposure.
    grid.mark_roof_dirty(bench);
    let stats = grid.flush(|_| false, |cell| cell == bench);
    assert_eq!(stats.sky_cells, 1);
    assert_eq!(stats.light_rays, 0);
    assert_eq!(grid.get(bench), Some(0.125));
}

#[test]
fn two_touching_walls_block_a_diagonal() {
    let mut grid = IlluminationGrid::new(IVec2::ZERO, UVec2::splat(2));
    grid.set_light(1, IVec2::ZERO, 3.0, 1.0).unwrap();

    // Both orthogonal neighbours are solid.
    grid.flush(|cell| cell == IVec2::X || cell == IVec2::Y, |_| false);
    assert_eq!(grid.get(IVec2::ONE), Some(0.0));

    // Remove one of the walls.
    grid.mark_cell_dirty(IVec2::X);
    grid.flush(|cell| cell == IVec2::Y, |_| false);
    assert!(grid.get(IVec2::ONE).unwrap() > 0.0);
}

#[test]
fn empty_or_unrepresentable_grids_are_rejected_before_allocating() {
    for (origin, size) in [
        (IVec2::ZERO, uvec2(0, 1)),
        (IVec2::ZERO, uvec2(1, 0)),
        (IVec2::MAX, uvec2(2, 1)),
        (IVec2::MAX, uvec2(1, 2)),
        (IVec2::MIN, uvec2(u32::MAX, 1)),
        (IVec2::ZERO, UVec2::splat(65_536)),
    ] {
        assert!(
            matches!(IlluminationGrid::try_new(origin, size), Err(LightGridError::InvalidBounds)),
            "origin {origin}, size {size}"
        );
    }
}

#[test]
fn map_edges_at_integer_limits_clip_rays_without_wrapping() {
    for (edge, direction) in [(IVec2::MAX, IVec2::ONE), (IVec2::MIN, -IVec2::ONE)] {
        let mut grid = IlluminationGrid::try_new(edge, UVec2::ONE).unwrap();
        grid.set_daylight(1.0, 0.25, 0.125, direction.as_vec2()).unwrap();
        grid.set_light(1, edge, 2.0, 2.0).unwrap();
        grid.set_light(2, IVec2::ZERO, 2.0, 4.0).unwrap();

        let stats = grid.flush(
            |cell| panic!("unexpected wrapped coordinate {cell}"),
            |cell| {
                assert_eq!(cell, edge);
                false
            },
        );
        assert_eq!(stats.light_rays, 1);
        assert_eq!(grid.get(edge), Some(3.0));
        assert_eq!(grid.get(edge - direction), None);
        assert_eq!(grid.sample(IVec2::ZERO), None);
    }
}

#[test]
fn invalid_updates_preserve_the_last_valid_staged_values() {
    let mut grid = IlluminationGrid::new(IVec2::ZERO, UVec2::ONE);
    grid.set_light(1, IVec2::ZERO, 4096.0, 65_535.0).unwrap();
    grid.set_daylight(1.0, 0.25, 0.125, vec2(-4096.0, 4096.0)).unwrap();

    for invalid_value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.1] {
        for (open_sky, shaded, indoors) in [
            (invalid_value, 0.0, 0.0),
            (0.0, invalid_value, 0.0),
            (0.0, 0.0, invalid_value),
        ] {
            assert_eq!(
                grid.set_daylight(open_sky, shaded, indoors, Vec2::ZERO),
                Err(LightGridError::InvalidSky)
            );
        }
        assert_eq!(
            grid.set_light(1, IVec2::X, invalid_value, 1.0),
            Err(LightGridError::InvalidLight)
        );
        assert_eq!(
            grid.set_light(1, IVec2::X, 1.0, invalid_value),
            Err(LightGridError::InvalidLight)
        );
    }

    for (radius, power) in [(0.0, 1.0), (4096.5, 1.0), (1.0, 65_536.0)] {
        assert_eq!(grid.set_light(1, IVec2::X, radius, power), Err(LightGridError::InvalidLight));
    }

    assert_eq!(grid.get(IVec2::ZERO), Some(0.0));
    grid.flush(|_| false, |_| false);
    assert_eq!(grid.get(IVec2::ZERO), Some(65_536.0));
    assert_eq!(grid.committed_sun_ray(), ivec2(-4096, 4096));
}

#[test]
fn sampled_lighting_uses_linear_luminance_and_respects_the_horizon() {
    let mut grid = IlluminationGrid::new(IVec2::ZERO, uvec2(3, 1));
    let mut sky = Lighting {
        outdoor_ambient: Vec3::X,
        indoor_ambient: Vec3::Z,
        directional_light: DirectionalLight {
            azimuth: 0.0,
            elevation: FRAC_PI_4,
            radiance: Vec3::Y,
        },
        ..default()
    };

    let is_wall = |cell| cell == IVec2::X;
    let is_roofed = |cell| cell == IVec2::X * 2;

    grid.set_lighting(&sky, 1.0).unwrap();
    grid.flush(is_wall, is_roofed);
    assert_eq!(grid.committed_sun_ray(), IVec2::X);

    let shaded_cell = grid.sample(IVec2::ZERO).unwrap();
    let sunlit_cell = grid.sample(IVec2::X).unwrap();
    let indoor_cell = grid.sample(IVec2::X * 2).unwrap();
    assert!(!shaded_cell.sky_visible && !shaded_cell.roofed);
    assert!(sunlit_cell.sky_visible && !sunlit_cell.roofed);
    assert!(!indoor_cell.sky_visible && indoor_cell.roofed);
    assert!((shaded_cell.daylight - 0.2126).abs() < 1.0e-5);
    assert!((sunlit_cell.daylight - 0.9278).abs() < 1.0e-5);
    assert!((indoor_cell.daylight - 0.0722).abs() < 1.0e-5);

    for elevation in [0.0, -0.1] {
        sky.directional_light.elevation = elevation;
        grid.set_lighting(&sky, 1.0).unwrap();
        grid.flush(is_wall, is_roofed);
        assert_eq!(grid.committed_sun_ray(), IVec2::ZERO);
        assert_eq!(grid.get(IVec2::X), Some(shaded_cell.daylight));
    }
}

#[test]
fn coalesced_edits_move_and_resize_a_light_without_leaving_old_contributions() {
    let mut grid = IlluminationGrid::new(-IVec2::X, uvec2(4, 1));
    grid.set_light(7, -IVec2::X, 2.0, 4.0).unwrap();
    grid.set_light(8, IVec2::ZERO, 2.0, 2.0).unwrap();
    grid.flush(|_| false, |_| false);
    assert_eq!(grid.get(IVec2::ZERO), Some(3.0));

    grid.set_light(7, IVec2::ZERO, 4.0, 10.0).unwrap();
    grid.set_light(7, IVec2::X, 2.0, 8.0).unwrap();
    grid.remove_light(8);
    grid.remove_light(8);
    assert_eq!(grid.get(IVec2::ZERO), Some(3.0));

    let stats = grid.flush(|_| false, |_| false);
    assert_eq!(stats.lights_updated, 2);
    assert_eq!(stats.lights_retraced, 1);
    assert_eq!(grid.get(-IVec2::X), Some(0.0));
    assert_eq!(grid.get(IVec2::ZERO), Some(2.0));
    assert_eq!(grid.get(IVec2::X), Some(8.0));

    grid.set_light(7, IVec2::X, 1.0, 8.0).unwrap();
    assert_eq!(grid.flush(|_| false, |_| false).lights_retraced, 1);
    assert_eq!(grid.get(IVec2::ZERO), Some(0.0));

    grid.set_light(7, IVec2::X, 1.0, 8.0).unwrap();
    grid.remove_light(8);
    assert_eq!(grid.flush(|_| false, |_| false), LightGridStats::default());
}

#[test]
fn restored_light_sees_a_door_closed_in_the_same_tick() {
    let mut grid = IlluminationGrid::new(IVec2::ZERO, uvec2(3, 1));
    grid.set_light(7, IVec2::ZERO, 4.0, 1.0).unwrap();
    grid.flush(|_| false, |_| false);
    assert_eq!(grid.get(IVec2::X * 2), Some(0.25));

    grid.remove_light(7);
    grid.mark_cell_dirty(IVec2::X);
    grid.set_light(7, IVec2::ZERO, 4.0, 1.0).unwrap();
    let stats = grid.flush(|cell| cell == IVec2::X, |_| false);
    assert_eq!(grid.get(IVec2::X * 2), Some(0.0));
    assert_eq!(stats.lights_retraced, 1);
}

#[test]
fn an_exterior_wall_invalidates_only_the_nearby_light() {
    let mut grid = IlluminationGrid::new(IVec2::ZERO, uvec2(6, 1));
    grid.set_light(1, ivec2(-2, 0), 4.0, 4.0).unwrap();
    grid.set_light(2, ivec2(5, 0), 2.0, 2.0).unwrap();
    grid.flush(|_| false, |_| false);
    assert_eq!(grid.get(IVec2::ZERO), Some(1.0));

    grid.mark_cell_dirty(-IVec2::X);
    let stats = grid.flush(|cell| cell == -IVec2::X, |_| false);
    assert_eq!(stats.lights_retraced, 1);
    assert_eq!(stats.light_rays, 2);
    assert_eq!(grid.get(IVec2::ZERO), Some(0.0));
    assert_eq!(grid.get(ivec2(5, 0)), Some(2.0));

    grid.invalidate_all();
    let stats = grid.flush(|_| false, |_| false);
    assert_eq!(stats.lights_retraced, 2);
    assert_eq!(stats.sky_cells, 6);
    assert_eq!(grid.get(IVec2::ZERO), Some(1.0));
}

#[test]
fn overlapping_lights_can_be_dimmed_and_removed_without_drift() {
    let mut grid = IlluminationGrid::new(IVec2::ZERO, uvec2(2, 1));

    for power in [0.1, 65_535.0, 0.3, 0.0, 0.7] {
        for light_id in 0..256 {
            grid.set_light(light_id, IVec2::ZERO, 3.0, power).unwrap();
        }
        grid.flush(|_| false, |_| false);
        let expected_total = 256.0 * power;
        assert!((grid.get(IVec2::ZERO).unwrap() - expected_total).abs() < 0.002);
    }

    for light_id in (0..256).rev() {
        grid.remove_light(light_id);
    }

    let stats = grid.flush(|_| false, |_| false);
    assert_eq!(stats.lights_updated, 256);
    assert_eq!(stats.light_rays, 0);
    assert_eq!(grid.get(IVec2::ZERO), Some(0.0));
    assert_eq!(grid.get(IVec2::X), Some(0.0));
}
