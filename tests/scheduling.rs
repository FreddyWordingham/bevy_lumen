//! Test fixed-tick synchronisation and ownership of tagged lights across map changes.

use bevy::{ecs::entity_disabling::Disabled, prelude::*};
use bevy_lumen::{PointLight, prelude::*};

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
    fn increase_intensity(mut lamp: Single<&mut PointLight>) {
        lamp.intensity += 1.0;
    }

    #[derive(Resource, Default)]
    struct Readings(Vec<f32>);

    #[allow(clippy::needless_pass_by_value)]
    fn record_illumination(grid: Res<IlluminationGrid>, mut readings: ResMut<Readings>) {
        readings.0.push(grid.get(IVec2::ZERO).unwrap());
    }

    let mut app = App::new();
    app.add_plugins(LumenPlugin)
        .insert_resource(IlluminationGrid::new(IVec2::ZERO, UVec2::ONE))
        .init_resource::<Readings>()
        .add_systems(
            FixedUpdate,
            (
                record_illumination.after(LumenFixedUpdateSet::Commit),
                commit.in_set(LumenFixedUpdateSet::Commit),
                increase_intensity.before(LumenFixedUpdateSet::Sync),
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
    assert_eq!(world.resource::<Readings>().0, vec![1.0, 2.0]);
}

fn simulation() -> App {
    let mut app = App::new();
    app.add_plugins(LumenPlugin)
        .insert_resource(IlluminationGrid::new(ivec2(-3, -3), UVec2::splat(7)))
        .add_systems(FixedUpdate, commit.in_set(LumenFixedUpdateSet::Commit));
    app
}

fn tick(world: &mut World) -> &IlluminationGrid {
    world.run_schedule(FixedUpdate);
    world.resource()
}

#[test]
fn sync_stages_a_change_until_the_game_commits_it() {
    let mut app = App::new();
    app.add_plugins(LumenPlugin)
        .insert_resource(IlluminationGrid::new(IVec2::ZERO, UVec2::ONE));
    let world = app.world_mut();
    world.spawn((PointLight::default(), GridLight::new(7, 3.0)));
    assert_eq!(tick(world).get(IVec2::ZERO), Some(0.0));

    let mut grid = world.resource_mut::<IlluminationGrid>();
    assert_eq!(grid.flush(|_| false, |_| false).lights_updated, 1);
    assert_eq!(grid.get(IVec2::ZERO), Some(3.0));
}

#[test]
fn explicit_and_followed_power_ignore_render_controls_and_untagged_lights() {
    let mut app = simulation();
    let world = app.world_mut();
    world.resource_mut::<Lighting>().point_light_scale = 0.0;
    world.resource_mut::<Lighting>().enabled = false;

    let lamp = PointLight {
        color: LinearRgba::BLACK,
        intensity: 4.0,
        ..default()
    };
    world.spawn(lamp);
    let fixed_power_lamp = world.spawn((lamp, GridLight::new(7, 1.5))).id();
    let intensity_driven_lamp = world.spawn((lamp, GridLight::follow_intensity(8))).id();
    assert_eq!(tick(world).get(IVec2::ZERO), Some(5.5));

    world.get_mut::<PointLight>(fixed_power_lamp).unwrap().intensity = 0.0;
    world.get_mut::<PointLight>(intensity_driven_lamp).unwrap().intensity = 2.0;
    assert_eq!(tick(world).get(IVec2::ZERO), Some(3.5));
}

#[test]
fn world_position_is_floored_before_applying_the_offset_each_tick() {
    let mut app = simulation();
    let world = app.world_mut();
    let parent = world
        .spawn(Transform::from_xyz(-1.0, 1.0, 0.0).with_scale(Vec3::splat(2.0)))
        .id();
    let lamp = world
        .spawn((
            ChildOf(parent),
            Transform::from_xyz(0.25, -0.75, 5.0),
            PointLight {
                radius: 1.0,
                ..default()
            },
            GridLight::new(12, 3.0),
            GridLightOffset(ivec2(1, 2)),
        ))
        .id();

    // The parent places the lamp at (-0.5, -0.5) in world space.
    // The grid applies the offset in whole cells after flooring both coordinates.
    assert_eq!(tick(world).get(IVec2::Y), Some(3.0));

    // Move the parent without running PostUpdate between the fixed ticks.
    world.get_mut::<Transform>(parent).unwrap().translation.x += 2.0;
    let grid = tick(world);
    assert_eq!(grid.get(IVec2::Y), Some(0.0));
    assert_eq!(grid.get(ivec2(2, 1)), Some(3.0));

    world.entity_mut(lamp).remove::<GridLightOffset>();
    assert_eq!(tick(world).get(ivec2(1, -1)), Some(3.0));
}

#[test]
fn disabling_untagging_and_despawning_remove_committed_light() {
    let mut app = simulation();
    let world = app.world_mut();
    let grid_light = GridLight::new(5, 4.0);
    let lamp = world.spawn((PointLight::default(), grid_light)).id();
    assert_eq!(tick(world).get(IVec2::ZERO), Some(4.0));

    world.entity_mut(lamp).insert(Disabled);
    assert_eq!(tick(world).get(IVec2::ZERO), Some(0.0));

    world.entity_mut(lamp).remove::<Disabled>();
    assert_eq!(tick(world).get(IVec2::ZERO), Some(4.0));

    world.entity_mut(lamp).remove::<GridLight>();
    assert_eq!(tick(world).get(IVec2::ZERO), Some(0.0));

    world.entity_mut(lamp).insert(grid_light);
    assert_eq!(tick(world).get(IVec2::ZERO), Some(4.0));

    world.despawn(lamp);
    assert_eq!(tick(world).get(IVec2::ZERO), Some(0.0));
}

#[test]
fn duplicate_ids_suppress_both_lamps_until_the_ambiguity_is_resolved() {
    let mut app = simulation();
    let world = app.world_mut();
    world.spawn((PointLight::default(), GridLight::new(7, 1.0)));
    assert_eq!(tick(world).get(IVec2::ZERO), Some(1.0));

    let second_lamp = world.spawn((PointLight::default(), GridLight::new(7, 2.0))).id();
    assert_eq!(tick(world).get(IVec2::ZERO), Some(0.0));

    world.get_mut::<GridLight>(second_lamp).unwrap().id = 8;
    assert_eq!(tick(world).get(IVec2::ZERO), Some(3.0));
}

#[test]
fn a_manual_light_keeps_its_id_until_released() {
    let mut app = simulation();
    let world = app.world_mut();
    world
        .resource_mut::<IlluminationGrid>()
        .set_light(7, IVec2::ZERO, 4.0, 9.0)
        .unwrap();
    world.spawn((PointLight::default(), GridLight::new(7, 2.0)));
    assert_eq!(tick(world).get(IVec2::ZERO), Some(9.0));

    world.resource_mut::<IlluminationGrid>().remove_light(7);
    assert_eq!(tick(world).get(IVec2::ZERO), Some(2.0));
}

#[test]
fn replacing_the_grid_does_not_remove_a_manual_light_on_the_new_map() {
    let mut app = simulation();
    let world = app.world_mut();
    let lamp = world.spawn((PointLight::default(), GridLight::new(7, 1.0))).id();
    assert_eq!(tick(world).get(IVec2::ZERO), Some(1.0));

    world.despawn(lamp);
    let mut replacement_grid = IlluminationGrid::new(IVec2::ZERO, UVec2::ONE);
    replacement_grid.set_light(7, IVec2::ZERO, 2.0, 3.0).unwrap();
    world.insert_resource(replacement_grid);
    assert_eq!(tick(world).get(IVec2::ZERO), Some(3.0));
}

#[test]
fn invalid_positions_and_power_remove_stale_light_and_allow_recovery() {
    let mut app = simulation();
    let world = app.world_mut();
    let lamp = world.spawn((PointLight::default(), GridLight::new(7, 2.0))).id();

    for (world_x, cell_offset_x) in [(f32::NAN, 0), (2_147_483_648.0, i32::MIN), (1.0, i32::MAX)] {
        assert_eq!(tick(world).get(IVec2::ZERO), Some(2.0));
        world.entity_mut(lamp).insert((
            Transform::from_xyz(world_x, 0.0, 0.0),
            GridLightOffset(ivec2(cell_offset_x, 0)),
        ));
        assert_eq!(tick(world).get(IVec2::ZERO), Some(0.0));
        world
            .entity_mut(lamp)
            .insert((Transform::IDENTITY, GridLightOffset::default()));
    }

    assert_eq!(tick(world).get(IVec2::ZERO), Some(2.0));
    world.get_mut::<GridLight>(lamp).unwrap().power = Some(-1.0);
    assert_eq!(tick(world).get(IVec2::ZERO), Some(0.0));

    world.get_mut::<GridLight>(lamp).unwrap().power = Some(4.0);
    assert_eq!(tick(world).get(IVec2::ZERO), Some(4.0));
}
