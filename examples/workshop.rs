use bevy::prelude::*;
use bevy_lumen::prelude::*;

const BULB: IVec2 = IVec2::new(3, 3);
const DOOR: IVec2 = IVec2::new(6, 3);
const BENCH: IVec2 = IVec2::new(7, 3);

#[derive(Resource, Default)]
struct Door(bool);

#[allow(clippy::needless_pass_by_value)]
fn commit(door: Res<Door>, sky: Res<Lighting>, mut grid: ResMut<IlluminationGrid>, mut stats: ResMut<LightGridStats>) {
    // Only invalidate the door when its state changes.
    if door.is_changed() {
        grid.mark_cell_dirty(DOOR);
    }

    // Use the Stage 1 lighting resource.
    grid.set_lighting(&sky, 2.8).unwrap();

    // Commit the current map state.
    *stats = grid.flush(|p| p.x == 2 || (p.x == 6 && (p != DOOR || !door.0)), |p| p.x > 2);
}

fn main() {
    let mut app = App::new();

    app.add_plugins(LumenPlugin)
        .init_resource::<Door>()
        .init_resource::<LightGridStats>()
        .insert_resource(IlluminationGrid::new(IVec2::ZERO, UVec2::new(11, 7)))
        .add_systems(FixedUpdate, commit.in_set(LumenFixedUpdateSet::Commit));

    let world = app.world_mut();

    let settings = *world.resource::<LightingSettings>();

    // A wall-mounted lamp.
    //
    // Its visual position lies inside cell (2, 3).
    // Gameplay emission starts in cell (3, 3).
    let lamp = world
        .spawn((
            PointLight::new(8.0, LinearRgba::WHITE),
            Transform::from_xyz(2.9, 3.5, 0.0),
            GridLight::follow_intensity(7),
            GridLightOffset(IVec2::X),
        ))
        .id();

    // Label, time, door open, power,
    // expected artificial brightness, expected rays.
    for (label, time, open, power, expected, rays) in [
        ("Closed", 0.0, false, 1.0, 0.00, 77),
        ("Open", 0.0, true, 1.0, 0.25, 77),
        ("Idle", 0.0, true, 1.0, 0.25, 0),
        ("Off", 0.0, true, 0.0, 0.00, 0),
        ("Noon", 0.5, true, 0.0, 0.00, 0),
    ] {
        // Avoid marking the resource changed unnecessarily.
        if world.resource::<Door>().0 != open {
            world.resource_mut::<Door>().0 = open;
        }

        world.resource_mut::<Lighting>().set_time(time, &settings);

        world.get_mut::<PointLight>(lamp).unwrap().intensity = power;

        // Advance one simulation tick.
        world.run_schedule(FixedUpdate);

        let grid = world.resource::<IlluminationGrid>();
        let stats = world.resource::<LightGridStats>();

        let bench = grid.sample(BENCH).unwrap();

        println!(
            "\n{label}: bench={:.3} artificial={:.2} yard={:.3} rays={} sky={}",
            bench.total(),
            bench.artificial,
            grid.get(IVec2::ZERO).unwrap(),
            stats.light_rays,
            stats.sky_cells,
        );

        // Verify the API.
        assert!(bench.roofed);

        assert!((bench.artificial - expected).abs() < 1.0e-5);

        assert_eq!(stats.light_rays, rays);

        // Print artificial lighting as a map.
        for y in (0..7).rev() {
            for x in 0..11 {
                let p = IVec2::new(x, y);

                let lit = grid.sample(p).unwrap().artificial > 0.0;

                let ch = match p {
                    BULB => {
                        if lit {
                            'L'
                        } else {
                            'l'
                        }
                    }

                    DOOR => {
                        if open {
                            '/'
                        } else {
                            'D'
                        }
                    }

                    BENCH => {
                        if lit {
                            'B'
                        } else {
                            'b'
                        }
                    }

                    _ if x == 2 || x == 6 => '#',

                    _ if lit => '+',

                    _ => '.',
                };

                print!("{ch}");
            }

            println!();
        }
    }
}
