use bevy::prelude::*;
use bevy_lumen::prelude::*;

#[test]
fn a_door_invalidates_sky_and_light_but_power_reuses_visibility() {
    let mut g = IlluminationGrid::new(IVec2::ZERO, UVec2::new(5, 1));

    let door = IVec2::X;
    let bench = IVec2::new(2, 0);

    g.set_daylight(1.0, 0.25, 0.125, vec2(-2.0, 0.0)).unwrap();

    g.set_light(7, IVec2::ZERO, 4.0, 1.0).unwrap();

    // The door blocks both sunlight and the lamp.
    g.flush(|p| p == door, |_| false);

    assert_eq!(g.get(bench), Some(0.25));

    // Opening the door stages an update.
    g.mark_cell_dirty(door);

    // The previous committed result is still visible.
    assert_eq!(g.get(bench), Some(0.25));

    let stats = g.flush(|_| false, |_| false);

    assert_eq!(stats.lights_retraced, 1);
    assert_eq!(g.get(bench), Some(1.25));

    // Cut power.
    g.set_light(7, IVec2::ZERO, 4.0, 0.0).unwrap();

    let stats = g.flush(|_| false, |_| false);

    assert_eq!(stats.light_rays, 0);
    assert_eq!(g.get(bench), Some(1.0));

    // Construct a roof over the bench.
    g.mark_roof_dirty(bench);

    let stats = g.flush(|_| false, |p| p == bench);

    assert_eq!(stats.sky_cells, 1);
    assert_eq!(stats.light_rays, 0);
    assert_eq!(g.get(bench), Some(0.125));
}

#[test]
fn two_touching_walls_block_a_diagonal() {
    let mut g = IlluminationGrid::new(IVec2::ZERO, UVec2::splat(2));

    g.set_light(1, IVec2::ZERO, 3.0, 1.0).unwrap();

    // Both orthogonal neighbours are solid.
    g.flush(|p| p == IVec2::X || p == IVec2::Y, |_| false);

    assert_eq!(g.get(IVec2::ONE), Some(0.0));

    // Remove one of the walls.
    g.mark_cell_dirty(IVec2::X);

    g.flush(|p| p == IVec2::Y, |_| false);

    assert!(g.get(IVec2::ONE).unwrap() > 0.0);
}
