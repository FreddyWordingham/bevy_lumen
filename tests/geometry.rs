use std::f32::consts::FRAC_PI_4;

use bevy::prelude::*;
use bevy_lumen::{DirectionalLight, PointLight, prelude::*};

fn slab(base: f32, top: f32) -> Option<ShadowFootprint> {
    ShadowCaster::new(OccluderShape::Rect(Vec2::ONE), top, ShadowMobility::Static)
        .with_base_height(base)
        .footprint(&GlobalTransform::IDENTITY)
}

#[test]
fn heights_are_measured_from_the_ground() {
    let fp = slab(2.0, 3.0).unwrap();

    let mut mesh = ShadowMesh::default();

    let sun = DirectionalLight {
        azimuth: 0.0,
        elevation: FRAC_PI_4,
        radiance: Vec3::ONE,
    };

    mesh.directional(&fp, &sun, 10.0);

    let xs = mesh.triangles.iter().flatten().map(|p| p.x);

    let min = xs.clone().reduce(f32::min).unwrap();
    let max = xs.reduce(f32::max).unwrap();

    assert!((min + 3.5).abs() < 0.001);
    assert!((max + 1.5).abs() < 0.001);

    mesh.clear();

    // A lamp underneath the slab should be unobstructed.
    let lamp = PointLight {
        height: 1.5,
        ..default()
    };

    mesh.point(&fp, &lamp, Vec2::ZERO);

    assert!(mesh.triangles.is_empty());
}

#[test]
fn rejects_invalid_heights() {
    for (base, top) in [(-1.0, 2.0), (2.0, 2.0), (3.0, 2.0), (f32::NAN, 2.0), (0.0, f32::INFINITY)] {
        assert!(slab(base, top).is_none());
    }
}
