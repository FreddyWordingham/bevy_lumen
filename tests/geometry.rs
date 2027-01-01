//! Check world-space outlines and projected shadow areas against known prism geometry.

use std::f32::consts::FRAC_PI_4;

use bevy::prelude::*;
use bevy_lumen::{DirectionalLight, PointLight, prelude::*};

const NO_TRIANGLES: [[Vec2; 3]; 0] = [];

fn slab(base_height: f32, top_height: f32) -> Option<ShadowFootprint> {
    ShadowCaster::new(OccluderShape::Rect(Vec2::ONE), top_height, ShadowMobility::Static)
        .with_base_height(base_height)
        .footprint(&GlobalTransform::IDENTITY)
}

#[test]
fn heights_are_measured_from_the_ground() {
    let footprint = slab(2.0, 3.0).unwrap();
    assert!((footprint.base_height() - 2.0).abs() < f32::EPSILON);
    assert!((footprint.top_height() - 3.0).abs() < f32::EPSILON);

    let mut mesh = ShadowMesh::default();
    let sun = DirectionalLight {
        azimuth: 0.0,
        elevation: FRAC_PI_4,
        radiance: Vec3::ONE,
    };
    mesh.directional(&footprint, &sun, 10.0);

    let x_coordinates = mesh.triangles.iter().flatten().map(|vertex| vertex.x);
    let left_edge = x_coordinates.clone().reduce(f32::min).unwrap();
    let right_edge = x_coordinates.reduce(f32::max).unwrap();
    assert!((left_edge + 3.5).abs() < 0.001);
    assert!((right_edge + 1.5).abs() < 0.001);

    // A lamp below the slab should cast no shadow.
    mesh.clear();
    let lamp = PointLight {
        height: 1.5,
        ..default()
    };
    mesh.point(&footprint, &lamp, Vec2::ZERO);
    assert_eq!(mesh.triangles, NO_TRIANGLES);
}

#[test]
fn rejects_invalid_heights() {
    for (base_height, top_height) in [(-1.0, 2.0), (2.0, 2.0), (3.0, 2.0), (f32::NAN, 2.0), (0.0, f32::INFINITY)] {
        assert!(slab(base_height, top_height).is_none());
    }
}

fn outline(shape: OccluderShape, transform: Transform) -> Option<ShadowFootprint> {
    ShadowCaster::new(shape, 2.0, ShadowMobility::Dynamic).footprint(&GlobalTransform::from(transform))
}

#[test]
fn mirrored_polygon_keeps_only_counterclockwise_hull_corners() {
    let polygon = OccluderShape::Polygon(vec![
        Vec2::ZERO,
        Vec2::Y,
        Vec2::ONE,
        Vec2::X,
        Vec2::ZERO,
        Vec2::splat(0.5),
        Vec2::Y * 0.5,
    ]);
    let transform = Transform::from_xyz(-8.0, 3.0, 99.0).with_scale(vec3(-2.0, 4.0, 3.0));
    let footprint = outline(polygon, transform).unwrap();

    let vertices = footprint.vertices();
    assert_eq!(vertices.len(), 4);
    for corner in [vec2(-8.0, 3.0), vec2(-10.0, 3.0), vec2(-10.0, 7.0), vec2(-8.0, 7.0)] {
        assert!(vertices.contains(&corner));
    }

    for corner_index in 0..4 {
        let previous = vertices[corner_index];
        let current = vertices[(corner_index + 1) % 4];
        let next = vertices[(corner_index + 2) % 4];
        assert!((current - previous).perp_dot(next - current) > 0.0);
    }

    assert!((footprint.top_height() - 2.0).abs() < f32::EPSILON);
}

#[test]
fn circle_uses_radius_while_ellipse_and_rectangle_use_full_size() {
    for (shape, half_size) in [
        (OccluderShape::Circle(3.0), Vec2::splat(3.0)),
        (OccluderShape::Ellipse(vec2(6.0, 2.0)), vec2(3.0, 1.0)),
        (OccluderShape::Rect(vec2(6.0, 2.0)), vec2(3.0, 1.0)),
    ] {
        let footprint = outline(shape, Transform::IDENTITY).unwrap();
        let bounds = footprint
            .vertices()
            .iter()
            .fold(Rect::EMPTY, |bounds, &vertex| bounds.union_point(vertex));
        assert!(bounds.min.abs_diff_eq(-half_size, 1e-5));
        assert!(bounds.max.abs_diff_eq(half_size, 1e-5));
    }
}

#[test]
fn invalid_or_collapsed_outlines_are_rejected() {
    for shape in [
        OccluderShape::Circle(-1.0),
        OccluderShape::Rect(Vec2::Y),
        OccluderShape::Ellipse(Vec2::NAN),
        OccluderShape::Polygon(vec![Vec2::ZERO, Vec2::X, Vec2::X * 2.0]),
        OccluderShape::Polygon(vec![Vec2::ZERO, Vec2::Y, Vec2::NAN]),
    ] {
        assert!(outline(shape, Transform::IDENTITY).is_none());
    }

    assert!(outline(OccluderShape::Rect(Vec2::ONE), Transform::from_scale(vec3(1.0, 0.0, 1.0))).is_none());
}

fn area(mesh: &ShadowMesh) -> f32 {
    mesh.triangles
        .iter()
        .map(|&[first, second, third]| {
            let signed_area = (second - first).perp_dot(third - first) * 0.5;
            assert!(
                signed_area.is_finite() && signed_area > 0.0,
                "bad triangle {first:?} {second:?} {third:?}"
            );
            signed_area
        })
        .sum()
}

#[test]
fn directional_cap_limits_coverage_and_excludes_a_suspended_shadow_beyond_it() {
    let mut mesh = ShadowMesh::default();
    let sun = DirectionalLight {
        azimuth: 0.0,
        elevation: FRAC_PI_4,
        radiance: Vec3::ONE,
    };
    mesh.directional(&slab(3.0, 4.0).unwrap(), &sun, 2.0);
    assert_eq!(mesh.triangles, NO_TRIANGLES);

    // A 1 m square swept 2 m along -X covers 3 square metres.
    let wall = slab(0.0, 6.0).unwrap();
    mesh.directional(&wall, &sun, 2.0);
    assert!((area(&mesh) - 3.0).abs() < 1e-5);
    mesh.directional(&wall, &sun, 1.0);
    assert!((area(&mesh) - 5.0).abs() < 1e-5);

    mesh.clear();
    for elevation in [0.0, -0.5, f32::NAN] {
        mesh.directional(&wall, &DirectionalLight { elevation, ..sun }, 2.0);
        assert_eq!(mesh.triangles, NO_TRIANGLES);
    }
}

#[test]
fn raising_an_embedded_lamp_reveals_floor_beyond_the_projected_top() {
    let footprint = slab(0.0, 1.0).unwrap();
    let mut mesh = ShadowMesh::default();
    let mut light = PointLight {
        height: 0.5,
        radius: 4.0,
        ..default()
    };

    // The embedded lamp must leave the entire 8 by 8 shadow tile occluded.
    mesh.point(&footprint, &light, Vec2::ZERO);
    assert!((area(&mesh) - 64.0).abs() < 1e-5);

    // Doubling the distance along the rays doubles the projected side length.
    mesh.clear();
    light.height = 2.0;
    mesh.point(&footprint, &light, Vec2::ZERO);
    assert!((area(&mesh) - 4.0).abs() < 1e-5);
}

#[test]
fn lamp_level_with_the_top_projects_an_unbounded_shadow_clipped_to_the_tile() {
    let mut mesh = ShadowMesh::default();
    let lamp = PointLight {
        height: 2.0,
        radius: 6.0,
        ..default()
    };
    mesh.point(&slab(1.0, 2.0).unwrap(), &lamp, vec2(-2.0, 0.0));

    // The near edge at x = 1 spans y = ±1.
    // The far edge at x = 4 spans y = ±2.
    // This trapezoid has area 3 * (2 + 4) / 2.
    assert!((area(&mesh) - 9.0).abs() < 1e-5);
    for vertex in mesh.triangles.iter().flatten() {
        assert!(
            (1.0..=4.0).contains(&vertex.x) && vertex.y.abs() <= (vertex.x + 2.0) / 3.0 + 1e-5,
            "{vertex:?}"
        );
    }
}

#[test]
fn disabled_or_invalid_point_shadows_add_no_triangles() {
    let footprint = slab(0.0, 1.0).unwrap();
    let mut mesh = ShadowMesh::default();

    for lamp in [
        PointLight {
            shadows: false,
            ..default()
        },
        PointLight {
            height: f32::NAN,
            ..default()
        },
        PointLight {
            radius: 0.0,
            ..default()
        },
        PointLight {
            radius: PointLight::MAX_RADIUS + 1.0,
            ..default()
        },
    ] {
        mesh.point(&footprint, &lamp, Vec2::ZERO);
        assert_eq!(mesh.triangles, NO_TRIANGLES);
    }

    mesh.point(&footprint, &PointLight::default(), Vec2::NAN);
    assert_eq!(mesh.triangles, NO_TRIANGLES);
}
