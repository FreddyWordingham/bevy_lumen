mod common;

use std::{hint::black_box, time::Instant};

use bevy::prelude::*;
use bevy_lumen::{IlluminationGrid, LightGridStats};
use common::{Settings, report};

fn measure<T>(s: &Settings, name: &str, batch: usize, mut run: impl FnMut() -> T) -> T {
    let mut ns = Vec::with_capacity(s.samples);

    let mut last = None;

    for i in 0..s.warmup + s.samples {
        let start = Instant::now();

        for _ in 0..batch {
            last = Some(black_box(run()));
        }

        if i >= s.warmup {
            ns.push(start.elapsed().as_nanos());
        }
    }

    report(name, "tick", batch, &mut ns);

    last.unwrap()
}

/// 256 lamps, 16 cells apart.
///
/// Only the first lamp can illuminate our test cell.
fn lamp(id: u32) -> IVec2 {
    (uvec2(id % 16, id / 16) * 16 + UVec2::splat(8)).as_ivec2()
}

fn main() {
    let Some(settings) = Settings::read() else {
        return;
    };

    // --------------------------------------------------
    // Prepare the grid
    // --------------------------------------------------

    let mut grid = IlluminationGrid::new(IVec2::ZERO, UVec2::splat(256));

    let door = lamp(0) + IVec2::X;
    let cell = door + IVec2::X;

    let west = vec2(-8.0, 0.0);

    grid.set_daylight(1.0, 0.25, 0.125, west).unwrap();

    for id in 0..256 {
        grid.set_light(id, lamp(id), 8.0, 1.0).unwrap();
    }

    let initial = grid.flush(|_| false, |_| false);

    assert_eq!((initial.sky_cells, initial.lights_retraced), (65_536, 256),);

    // --------------------------------------------------
    // 1. An unchanged grid
    // --------------------------------------------------

    let s = measure(&settings, "grid_idle", 256, || grid.flush(|_| false, |_| false));

    assert_eq!(s, LightGridStats::default());

    // --------------------------------------------------
    // 2. Change lamp intensity
    // --------------------------------------------------

    let mut power = 1.0;

    let s = measure(&settings, "grid_power_32", 1, || {
        power = 1.5 - power;

        for id in 0..32 {
            grid.set_light(id, lamp(id), 8.0, power).unwrap();
        }

        grid.flush(|_| false, |_| false)
    });

    assert_eq!((s.lights_updated, s.lights_retraced, s.light_rays,), (32, 0, 0),);

    let lit = power * 0.75 * 0.75;

    assert_eq!(grid.get(cell), Some(1.0 + lit),);

    // --------------------------------------------------
    // 3. Change a single roof cell
    // --------------------------------------------------

    let mut covered = false;

    let s = measure(&settings, "grid_roof", 64, || {
        covered = !covered;

        grid.mark_roof_dirty(cell);

        grid.flush(|_| false, |p| covered && p == cell)
    });

    assert_eq!((s.sky_cells, s.lights_updated), (1, 0),);

    assert_eq!(grid.sample(cell).unwrap().roofed, covered,);

    // Restore the open roof.
    grid.mark_roof_dirty(cell);

    grid.flush(|_| false, |_| false);

    // --------------------------------------------------
    // 4. Open and close a door
    // --------------------------------------------------

    let mut closed = false;

    let s = measure(&settings, "grid_door", 1, || {
        closed = !closed;

        grid.mark_cell_dirty(door);

        grid.flush(|p| closed && p == door, |_| false)
    });

    assert_eq!((s.sky_cells, s.lights_retraced), (9, 1),);

    assert!(s.light_rays > 0);

    assert_eq!(grid.get(cell), Some(if closed { 0.25 } else { 1.0 + lit }),);

    // --------------------------------------------------
    // 5. Recalculate the entire sky exposure
    // --------------------------------------------------

    // Leave the door closed.
    // Only the westward ray is obstructed.
    grid.mark_cell_dirty(door);

    grid.flush(|p| p == door, |_| false);

    let mut ray = west;

    let s = measure(&settings, "grid_sun_full", 1, || {
        ray = -ray;

        grid.set_daylight(1.0, 0.25, 0.125, ray).unwrap();

        grid.flush(|p| p == door, |_| false)
    });

    assert_eq!((s.sky_cells, s.lights_updated), (65_536, 0),);

    assert_eq!(grid.sample(cell).unwrap().sky_visible, ray != west,);

    // --------------------------------------------------
    // 6. Budgeted sky exposure
    // --------------------------------------------------

    let s = measure(&settings, "grid_sun_4096", 1, || {
        if !grid.sky_pending() {
            ray = -ray;

            grid.set_daylight(1.0, 0.25, 0.125, ray).unwrap();
        }

        grid.flush_budgeted(4096, |p| p == door, |_| false)
    });

    assert_eq!((s.sky_cells, s.lights_updated), (4096, 0),);

    let committed = if grid.sky_pending() { -ray } else { ray };

    assert_eq!(grid.committed_sun_ray(), committed.as_ivec2(),);

    assert_eq!(grid.sample(cell).unwrap().sky_visible, committed != west,);
}
