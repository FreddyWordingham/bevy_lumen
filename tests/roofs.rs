//! Check roof coverage after Bevy updates transforms and the roof index.

use std::f32::consts::FRAC_PI_4;

use bevy::{ecs::entity_disabling::Disabled, prelude::*};
use bevy_lumen::prelude::*;

fn scene() -> App {
    let mut app = App::new();
    app.add_plugins((TransformPlugin, LumenPlugin));
    app
}

fn assert_coverage(app: &App, point: Vec2, expected: f32) {
    let actual = app.world().resource::<RoofIndex>().coverage_at(point);
    assert!(
        (actual - expected).abs() < f32::EPSILON,
        "at {point:?} expected {expected}, got {actual}"
    );
}

#[test]
fn overlapping_roofs_use_the_greatest_coverage_without_casting_shadows() {
    let mut app = scene();
    app.world_mut()
        .spawn(Roof::new(OccluderShape::Rect(Vec2::splat(4.0))).with_coverage(0.5));
    let circular_roof = app
        .world_mut()
        .spawn(Roof::new(OccluderShape::Circle(1.0)).with_coverage(0.75))
        .id();
    app.update();

    assert_coverage(&app, Vec2::ZERO, 0.75);
    assert_coverage(&app, Vec2::splat(2.0), 0.5);
    assert!(app.world().resource::<ShadowIndex>().is_empty());

    let new_position = vec2(-12.0, 1.0);
    app.world_mut().get_mut::<Transform>(circular_roof).unwrap().translation = new_position.extend(0.0);
    app.update();
    assert_coverage(&app, Vec2::ZERO, 0.5);
    assert_coverage(&app, new_position, 0.75);

    app.world_mut().despawn(circular_roof);
    app.update();
    assert_coverage(&app, new_position, 0.0);
}

#[test]
fn disabling_removing_and_replacing_a_roof_updates_the_index() {
    let mut app = scene();
    let roof_entity = app.world_mut().spawn(Roof::new(OccluderShape::Circle(1.0))).id();
    app.update();
    assert_coverage(&app, Vec2::ZERO, 1.0);

    app.world_mut().entity_mut(roof_entity).insert(Disabled);
    app.update();
    assert_coverage(&app, Vec2::ZERO, 0.0);

    app.world_mut().entity_mut(roof_entity).remove::<Disabled>();
    app.update();
    assert_coverage(&app, Vec2::ZERO, 1.0);

    app.world_mut().entity_mut(roof_entity).remove::<Roof>();
    app.update();
    assert_coverage(&app, Vec2::ZERO, 0.0);

    app.world_mut()
        .entity_mut(roof_entity)
        .insert(Roof::new(OccluderShape::Circle(1.0)).with_coverage(0.25));
    app.update();
    assert_coverage(&app, Vec2::ZERO, 0.25);
}

#[test]
fn rotated_and_mirrored_roofs_use_the_polygon_inside_the_bounding_box() {
    let mut app = scene();
    app.world_mut().spawn((
        Roof::new(OccluderShape::Rect(vec2(6.0, 1.0))),
        Transform::from_rotation(Quat::from_rotation_z(FRAC_PI_4)).with_scale(vec3(-1.0, 1.0, 1.0)),
    ));
    app.update();

    assert_coverage(&app, vec2(1.0, 1.0), 1.0);
    assert_coverage(&app, vec2(1.0, -1.0), 0.0);
    assert_coverage(&app, Vec2::NAN, 0.0);
    assert_coverage(&app, Vec2::INFINITY, 0.0);
}

#[test]
fn editing_coverage_clamps_finite_values_and_discards_nonfinite_values() {
    let mut app = scene();
    let roof_entity = app.world_mut().spawn(Roof::new(OccluderShape::Rect(Vec2::ONE))).id();

    for (coverage, expected) in [
        (3.0, 1.0),
        (0.0, 0.0),
        (-0.5, 0.0),
        (0.75, 0.75),
        (f32::INFINITY, 0.0),
        (1.0, 1.0),
        (f32::NAN, 0.0),
    ] {
        app.world_mut().get_mut::<Roof>(roof_entity).unwrap().coverage = coverage;
        app.update();
        assert_coverage(&app, Vec2::ZERO, expected);
    }
}

#[test]
fn polygon_roofs_fill_concavities_and_include_boundary_points() {
    let mut app = scene();
    let polygon = OccluderShape::Polygon(vec![Vec2::ZERO, vec2(8.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 8.0)]);
    app.world_mut()
        .spawn((Roof::new(polygon), Transform::from_xyz(-8.0, -8.0, 50.0)));
    app.update();

    assert_coverage(&app, vec2(-8.0, -8.0), 1.0);
    assert_coverage(&app, vec2(-5.0, -5.0), 1.0);
    assert_coverage(&app, vec2(-4.0, -4.0), 1.0);
    assert_coverage(&app, vec2(-4.0, -3.99), 0.0);
}
