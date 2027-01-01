//! Observe how opening a workshop door and changing lamp power affect a workbench.

use bevy::prelude::*;
use bevy_lumen::prelude::*;

const BULB_CELL: IVec2 = IVec2::new(3, 3);
const DOOR_CELL: IVec2 = IVec2::new(6, 3);
const BENCH_CELL: IVec2 = IVec2::new(7, 3);

#[derive(Resource, Default)]
struct DoorOpen(bool);

#[allow(clippy::needless_pass_by_value)]
fn commit(door_open: Res<DoorOpen>, sky: Res<Lighting>, mut grid: ResMut<IlluminationGrid>, mut stats: ResMut<LightGridStats>) {
    // Only invalidate the door when its state changes.
    if door_open.is_changed() {
        grid.mark_cell_dirty(DOOR_CELL);
    }

    // Sample the visual sky using a representative wall height of 2.8 metres.
    grid.set_lighting(&sky, 2.8).unwrap();

    // Treat the cells east of the outer wall as roofed.
    *stats = grid.flush(
        |position| position.x == 2 || (position.x == 6 && (position != DOOR_CELL || !door_open.0)),
        |position| position.x > 2,
    );
}

fn main() {
    let mut app = App::new();
    app.add_plugins(LumenPlugin)
        .init_resource::<DoorOpen>()
        .init_resource::<LightGridStats>()
        .insert_resource(IlluminationGrid::new(IVec2::ZERO, UVec2::new(11, 7)))
        .add_systems(FixedUpdate, commit.in_set(LumenFixedUpdateSet::Commit));

    let world = app.world_mut();
    let settings = *world.resource::<LightingSettings>();

    // Mount the lamp on the wall.
    // Its visual position lies inside cell (2, 3).
    // Gameplay emission starts in cell (3, 3).
    let lamp_entity = world
        .spawn((
            PointLight::new(8.0, LinearRgba::WHITE),
            Transform::from_xyz(2.9, 3.5, 0.0),
            GridLight::follow_intensity(7),
            GridLightOffset(IVec2::X),
        ))
        .id();

    // Compare the workbench illumination and ray count after each change.
    for (label, day_fraction, door_open, lamp_power, expected_brightness, expected_rays) in [
        ("Closed", 0.0, false, 1.0, 0.00, 77),
        ("Open", 0.0, true, 1.0, 0.25, 77),
        ("Idle", 0.0, true, 1.0, 0.25, 0),
        ("Off", 0.0, true, 0.0, 0.00, 0),
        ("Noon", 0.5, true, 0.0, 0.00, 0),
    ] {
        // Avoid marking the resource changed unnecessarily.
        if world.resource::<DoorOpen>().0 != door_open {
            world.resource_mut::<DoorOpen>().0 = door_open;
        }

        world.resource_mut::<Lighting>().set_time(day_fraction, &settings);
        world.get_mut::<PointLight>(lamp_entity).unwrap().intensity = lamp_power;

        // Advance one simulation tick.
        world.run_schedule(FixedUpdate);

        let grid = world.resource::<IlluminationGrid>();
        let stats = world.resource::<LightGridStats>();
        let bench_sample = grid.sample(BENCH_CELL).unwrap();
        println!(
            "\n{label}: bench={:.3} artificial={:.2} yard={:.3} rays={} sky={}",
            bench_sample.total(),
            bench_sample.artificial,
            grid.get(IVec2::ZERO).unwrap(),
            stats.light_rays,
            stats.sky_cells,
        );

        // Check both the lighting result and the amount of visibility work.
        assert!(bench_sample.roofed);
        assert!((bench_sample.artificial - expected_brightness).abs() < 1.0e-5);
        assert_eq!(stats.light_rays, expected_rays);

        // Show which cells the lamp reaches.
        for row in (0..7).rev() {
            for column in 0..11 {
                let position = IVec2::new(column, row);
                let lamp_reaches_cell = grid.sample(position).unwrap().artificial > 0.0;

                let symbol = match position {
                    BULB_CELL => {
                        if lamp_reaches_cell {
                            'L'
                        } else {
                            'l'
                        }
                    }
                    DOOR_CELL => {
                        if door_open {
                            '/'
                        } else {
                            'D'
                        }
                    }
                    BENCH_CELL => {
                        if lamp_reaches_cell {
                            'B'
                        } else {
                            'b'
                        }
                    }
                    _ if column == 2 || column == 6 => '#',
                    _ if lamp_reaches_cell => '+',
                    _ => '.',
                };

                print!("{symbol}");
            }

            println!();
        }
    }
}
