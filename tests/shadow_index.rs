//! Check shadow queries, cache invalidation and Bevy scheduling through the public API.

use std::f32::consts::FRAC_PI_4;

use bevy::{ecs::entity_disabling::Disabled, prelude::*};
use bevy_lumen::{DirectionalLight, PointLight, prelude::*};

fn scene() -> App {
    let mut app = App::new();
    app.add_plugins((TransformPlugin, LumenPlugin));
    app
}

fn caster(mobility: ShadowMobility) -> ShadowCaster {
    ShadowCaster::new(OccluderShape::Rect(Vec2::splat(2.0)), 4.0, mobility)
}

fn shadow_index(app: &App) -> &ShadowIndex {
    app.world().resource::<ShadowIndex>()
}

fn casters_in_rect(app: &App, area: Rect) -> Vec<Entity> {
    let mut matching_casters = Vec::new();
    shadow_index(app).visit_rect(area, |caster_entity, _| matching_casters.push(caster_entity));
    matching_casters
}

fn casters_near_lamp(app: &App, light: &PointLight, include_dynamic: bool) -> Vec<Entity> {
    let mut matching_casters = Vec::new();
    shadow_index(app).visit_point(light, Vec2::ZERO, include_dynamic, |caster_entity, _| {
        matching_casters.push(caster_entity);
    });
    matching_casters
}

#[test]
fn readers_after_sync_see_propagated_casters_and_roofs_in_the_same_frame() {
    #[derive(Resource, Default)]
    struct Samples(Vec<(usize, bool)>);

    #[allow(clippy::needless_pass_by_value)]
    fn record_coverage(shadows: Res<ShadowIndex>, roofs: Res<RoofIndex>, mut samples: ResMut<Samples>) {
        let mut caster_count = 0;
        shadows.visit_rect(Rect::from_center_size(Vec2::ZERO, Vec2::ONE), |_, _| caster_count += 1);
        samples.0.push((caster_count, roofs.coverage_at(Vec2::ZERO) > 0.0));
    }

    let mut app = scene();
    app.init_resource::<Samples>()
        .add_systems(PostUpdate, record_coverage.after(LumenPostUpdateSet::SyncCasters));

    let parent = app.world_mut().spawn(Transform::from_xyz(-16.0, 0.0, 0.0)).id();
    let child = app
        .world_mut()
        .spawn((
            ChildOf(parent),
            Transform::from_xyz(16.0, 0.0, 0.0),
            caster(ShadowMobility::Static),
            Roof::new(OccluderShape::Rect(Vec2::ONE)),
        ))
        .id();
    app.update();
    assert_eq!(shadow_index(&app).rebuilt(), 1);

    app.update();
    assert_eq!(shadow_index(&app).rebuilt(), 0);

    app.world_mut().get_mut::<Transform>(parent).unwrap().translation.x = 0.0;
    app.update();
    assert_eq!(shadow_index(&app).rebuilt(), 1);
    assert_eq!(app.world().resource::<Samples>().0, [(1, true), (1, true), (0, false)]);
    assert_eq!(
        casters_in_rect(&app, Rect::from_center_size(vec2(16.0, 0.0), Vec2::ONE)),
        [child]
    );
}

#[test]
fn disabling_removing_and_despawning_casters_evicts_stale_entries() {
    let mut app = scene();
    let caster_entity = app.world_mut().spawn(caster(ShadowMobility::Dynamic)).id();
    app.update();
    assert_eq!(shadow_index(&app).len(), 1);

    app.world_mut().entity_mut(caster_entity).insert(Disabled);
    app.update();
    assert!(shadow_index(&app).is_empty());

    app.world_mut().entity_mut(caster_entity).remove::<Disabled>();
    app.update();
    assert_eq!(shadow_index(&app).len(), 1);

    app.world_mut().entity_mut(caster_entity).remove::<ShadowCaster>();
    app.update();
    assert!(shadow_index(&app).is_empty());

    app.world_mut()
        .entity_mut(caster_entity)
        .insert(caster(ShadowMobility::Static));
    app.update();
    assert_eq!(shadow_index(&app).len(), 1);

    app.world_mut().despawn(caster_entity);
    app.update();
    assert!(shadow_index(&app).is_empty());
}

#[test]
fn invalidating_and_restoring_geometry_keeps_only_valid_shadow_casting_footprints() {
    let mut app = scene();
    let caster_entity = app.world_mut().spawn(caster(ShadowMobility::Static)).id();
    app.update();
    assert_eq!(shadow_index(&app).len(), 1);

    for opacity in [0.0, -0.5, f32::NAN, f32::INFINITY] {
        app.world_mut().get_mut::<ShadowCaster>(caster_entity).unwrap().opacity = opacity;
        app.update();
        assert!(shadow_index(&app).is_empty());

        app.world_mut().get_mut::<ShadowCaster>(caster_entity).unwrap().opacity = 0.25;
        app.update();
        assert_eq!(shadow_index(&app).len(), 1);
    }

    app.world_mut().get_mut::<ShadowCaster>(caster_entity).unwrap().top_height = 0.0;
    app.update();
    assert!(shadow_index(&app).is_empty());
}

#[test]
fn mobility_changes_move_one_caster_between_query_layers() {
    let mut app = scene();
    let caster_entity = app.world_mut().spawn(caster(ShadowMobility::Static)).id();
    let lamp = PointLight::default();

    for mobility in [ShadowMobility::Static, ShadowMobility::Dynamic, ShadowMobility::Stationary] {
        app.world_mut().get_mut::<ShadowCaster>(caster_entity).unwrap().mobility = mobility;
        app.update();
        assert_eq!(shadow_index(&app).len(), 1);
        assert_eq!(casters_near_lamp(&app, &lamp, true), [caster_entity]);
        assert_eq!(
            casters_near_lamp(&app, &lamp, false).is_empty(),
            mobility == ShadowMobility::Dynamic
        );
    }
}

#[test]
fn point_queries_filter_by_disk_tangency_and_emitter_elevation() {
    let mut app = scene();
    let wall = caster(ShadowMobility::Static);
    let tangent_wall = app.world_mut().spawn((wall.clone(), Transform::from_xyz(6.0, 0.0, 0.0))).id();

    // This wall intersects the bounding square but lies outside the light disk.
    app.world_mut().spawn((wall.clone(), Transform::from_xyz(5.0, 5.0, 0.0)));
    let raised_wall = app.world_mut().spawn(wall.with_base_height(2.0)).id();
    app.update();

    let mut lamp = PointLight {
        height: 2.0,
        radius: 5.0,
        ..default()
    };
    assert_eq!(casters_near_lamp(&app, &lamp, true), [tangent_wall]);

    lamp.height = 3.0;
    lamp.radius = 4.5;
    assert_eq!(casters_near_lamp(&app, &lamp, true), [raised_wall]);

    lamp.shadows = false;
    assert_eq!(casters_near_lamp(&app, &lamp, true), []);
}

#[test]
fn directional_queries_extend_the_view_only_toward_the_sun() {
    let mut app = scene();
    let wall = caster(ShadowMobility::Dynamic);
    let east_wall = app.world_mut().spawn((wall.clone(), Transform::from_xyz(4.0, 0.0, 0.0))).id();
    app.world_mut().spawn((wall, Transform::from_xyz(-4.0, 0.0, 0.0)));
    app.update();

    let view_bounds = Rect::from_center_size(Vec2::ZERO, Vec2::ONE);
    let directional_casters = |elevation, max_shadow_length, include_dynamic| {
        let sun = DirectionalLight {
            azimuth: 0.0,
            elevation,
            radiance: Vec3::ONE,
        };
        let mut matching_casters = Vec::new();
        shadow_index(&app).visit_directional(&sun, view_bounds, max_shadow_length, include_dynamic, |caster_entity, _| {
            matching_casters.push(caster_entity);
        });
        matching_casters
    };

    assert_eq!(casters_in_rect(&app, view_bounds), []);
    assert_eq!(directional_casters(FRAC_PI_4, 5.0, true), [east_wall]);
    assert_eq!(directional_casters(FRAC_PI_4, 5.0, false), []);
    assert_eq!(directional_casters(FRAC_PI_4, 2.0, true), []);
    assert_eq!(directional_casters(0.0, 5.0, true), []);
}

#[test]
fn multi_cell_and_oversized_casting_shapes_are_visited_exactly_once() {
    let mut app = scene();
    let caster_entity = app.world_mut().spawn(caster(ShadowMobility::Static)).id();
    let local_bounds = Rect::from_corners(Vec2::splat(-20.0), Vec2::splat(4.0));
    let world_bounds = Rect::from_center_size(Vec2::ZERO, Vec2::splat(8192.0));

    for size in [32.0, 2048.0, 2.0] {
        app.world_mut().get_mut::<ShadowCaster>(caster_entity).unwrap().shape = OccluderShape::Rect(Vec2::splat(size));
        app.update();

        let corner = Vec2::splat(-size * 0.5);
        assert_eq!(casters_in_rect(&app, Rect::from_corners(corner, corner)), [caster_entity]);
        assert_eq!(casters_in_rect(&app, local_bounds), [caster_entity]);
        assert_eq!(casters_in_rect(&app, world_bounds), [caster_entity]);
        assert_eq!(casters_in_rect(&app, Rect::EMPTY), []);
        assert_eq!(
            casters_in_rect(&app, Rect::from_center_size(Vec2::splat(size), Vec2::ONE)),
            []
        );
    }
}
