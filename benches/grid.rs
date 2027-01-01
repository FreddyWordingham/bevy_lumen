//! Measure gameplay grid updates for idle, lamp, door, roof and sky changes.

mod common;

use std::{hint::black_box, time::Instant};

use bevy::prelude::*;
use bevy_lumen::{IlluminationGrid, LightGridStats};
use common::{Settings, report};

fn measure<T>(settings: &Settings, case_name: &str, batch_size: usize, mut run: impl FnMut() -> T) -> T {
    let mut batch_times_ns = Vec::with_capacity(settings.samples);
    let mut last_result = None;

    for sample_index in 0..settings.warmup + settings.samples {
        let start = Instant::now();
        for _ in 0..batch_size {
            last_result = Some(black_box(run()));
        }

        if sample_index >= settings.warmup {
            batch_times_ns.push(start.elapsed().as_nanos());
        }
    }

    report(case_name, "tick", batch_size, &mut batch_times_ns);

    last_result.unwrap()
}

/// Place 256 lamps 16 cells apart.
/// Only the first lamp can illuminate the test cell.
fn lamp_cell(lamp_id: u32) -> IVec2 {
    (uvec2(lamp_id % 16, lamp_id / 16) * 16 + UVec2::splat(8)).as_ivec2()
}

fn main() {
    let Some(settings) = Settings::read() else {
        return;
    };

    // Place the test cell just beyond a door east of the first lamp.
    let mut grid = IlluminationGrid::new(IVec2::ZERO, UVec2::splat(256));
    let door_cell = lamp_cell(0) + IVec2::X;
    let test_cell = door_cell + IVec2::X;

    let westward_ray = vec2(-8.0, 0.0);
    grid.set_daylight(1.0, 0.25, 0.125, westward_ray).unwrap();

    for lamp_id in 0..256 {
        grid.set_light(lamp_id, lamp_cell(lamp_id), 8.0, 1.0).unwrap();
    }

    let initial_stats = grid.flush(|_| false, |_| false);
    assert_eq!((initial_stats.sky_cells, initial_stats.lights_retraced), (65_536, 256));

    // Batch idle ticks to reduce timer overhead.
    let stats = measure(&settings, "grid_idle", 256, || grid.flush(|_| false, |_| false));
    assert_eq!(stats, LightGridStats::default());

    // Changing lamp power should reuse all cached visibility weights.
    let mut lamp_power = 1.0;
    let stats = measure(&settings, "grid_power_32", 1, || {
        lamp_power = 1.5 - lamp_power;

        for lamp_id in 0..32 {
            grid.set_light(lamp_id, lamp_cell(lamp_id), 8.0, lamp_power).unwrap();
        }

        grid.flush(|_| false, |_| false)
    });

    assert_eq!((stats.lights_updated, stats.lights_retraced, stats.light_rays), (32, 0, 0));

    let lamp_contribution = lamp_power * 0.75 * 0.75;
    assert_eq!(grid.get(test_cell), Some(1.0 + lamp_contribution));

    // Only the edited roof cell should need a new sky sample.
    let mut roofed = false;
    let stats = measure(&settings, "grid_roof", 64, || {
        roofed = !roofed;
        grid.mark_roof_dirty(test_cell);
        grid.flush(|_| false, |position| roofed && position == test_cell)
    });

    assert_eq!((stats.sky_cells, stats.lights_updated), (1, 0));
    assert_eq!(grid.sample(test_cell).unwrap().roofed, roofed);

    // Leave the cell uncovered for the door tests.
    grid.mark_roof_dirty(test_cell);
    grid.flush(|_| false, |_| false);

    // Opening or closing the door invalidates both sky and lamp visibility.
    let mut door_closed = false;
    let stats = measure(&settings, "grid_door", 1, || {
        door_closed = !door_closed;
        grid.mark_cell_dirty(door_cell);
        grid.flush(|position| door_closed && position == door_cell, |_| false)
    });

    assert_eq!((stats.sky_cells, stats.lights_retraced), (9, 1));
    assert!(stats.light_rays > 0);
    assert_eq!(
        grid.get(test_cell),
        Some(if door_closed { 0.25 } else { 1.0 + lamp_contribution })
    );

    // Rebuild the full sky while alternating the sun direction.
    // Closing the door blocks the westward ray.
    grid.mark_cell_dirty(door_cell);
    grid.flush(|position| position == door_cell, |_| false);

    let mut sun_ray = westward_ray;
    let stats = measure(&settings, "grid_sun_full", 1, || {
        sun_ray = -sun_ray;
        grid.set_daylight(1.0, 0.25, 0.125, sun_ray).unwrap();
        grid.flush(|position| position == door_cell, |_| false)
    });

    assert_eq!((stats.sky_cells, stats.lights_updated), (65_536, 0));
    assert_eq!(grid.sample(test_cell).unwrap().sky_visible, sun_ray != westward_ray);

    // Limit each tick to 4,096 cells and keep the live direction until the new sky is ready.
    let stats = measure(&settings, "grid_sun_4096", 1, || {
        if !grid.sky_pending() {
            sun_ray = -sun_ray;
            grid.set_daylight(1.0, 0.25, 0.125, sun_ray).unwrap();
        }

        grid.flush_budgeted(4096, |position| position == door_cell, |_| false)
    });

    assert_eq!((stats.sky_cells, stats.lights_updated), (4096, 0));

    let committed_ray = if grid.sky_pending() { -sun_ray } else { sun_ray };
    assert_eq!(grid.committed_sun_ray(), committed_ray.as_ivec2());
    assert_eq!(grid.sample(test_cell).unwrap().sky_visible, committed_ray != westward_ray);
}
