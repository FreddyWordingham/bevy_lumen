use bevy::prelude::*;
use bevy_lumen::prelude::*;

fn commit(mut grid: ResMut<IlluminationGrid>) {
    grid.flush(|_| false, |_| false);
}

#[test]
fn the_grid_is_optional() {
    let mut app = App::new();

    app.add_plugins(LumenPlugin)
        .add_systems(FixedUpdate, commit.in_set(LumenFixedUpdateSet::Commit));

    app.world_mut().run_schedule(FixedUpdate);

    assert!(!app.world().contains_resource::<IlluminationGrid>());
}

#[test]
fn power_changes_reach_readers_in_the_same_tick() {
    fn power(mut lamp: Single<&mut PointLight>) {
        lamp.intensity += 1.0;
    }

    #[derive(Resource, Default)]
    struct Readings(Vec<f32>);

    #[allow(clippy::needless_pass_by_value)]
    fn read(grid: Res<IlluminationGrid>, mut readings: ResMut<Readings>) {
        readings.0.push(grid.get(IVec2::ZERO).unwrap());
    }

    let mut app = App::new();

    app.add_plugins(LumenPlugin)
        .insert_resource(IlluminationGrid::new(IVec2::ZERO, UVec2::ONE))
        .init_resource::<Readings>()
        .add_systems(
            FixedUpdate,
            (
                read.after(LumenFixedUpdateSet::Commit),
                commit.in_set(LumenFixedUpdateSet::Commit),
                power.before(LumenFixedUpdateSet::Sync),
            ),
        );

    let world = app.world_mut();

    world.spawn((
        PointLight {
            intensity: 0.0,
            ..default()
        },
        GridLight::follow_intensity(7),
    ));

    world.run_schedule(FixedUpdate);
    world.run_schedule(FixedUpdate);

    assert_eq!(world.resource::<Readings>().0, vec![1.0, 2.0],);
}
