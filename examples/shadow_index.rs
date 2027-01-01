//! Count potential blockers for 400 lamps among 10,000 static casters.

use bevy::prelude::*;
use bevy_lumen::{PointLight, prelude::*};

fn main() {
    let mut app = App::new();
    app.add_plugins((TransformPlugin, LumenPlugin));

    // Space the casters two metres apart in both directions.
    for row in -50_i16..50 {
        for column in -50_i16..50 {
            app.world_mut().spawn((
                ShadowCaster::new(OccluderShape::Rect(Vec2::splat(0.5)), 2.8, ShadowMobility::Static),
                Transform::from_xyz(f32::from(column) * 2.0, f32::from(row) * 2.0, 0.0),
            ));
        }
    }

    // Build the initial cache.
    app.update();
    let shadow_index = app.world().resource::<ShadowIndex>();
    println!("First update rebuilt {}", shadow_index.rebuilt());
    assert_eq!(shadow_index.rebuilt(), 10_000);

    // An idle frame should reuse every cached footprint.
    app.update();
    let shadow_index = app.world().resource::<ShadowIndex>();

    let light = PointLight {
        radius: 4.0,
        ..default()
    };

    let mut candidate_count = 0;
    let mut lamp_count = 0;

    // Count candidate pairs for a 20 by 20 grid of lamp positions.
    for row in -10_i16..10 {
        for column in -10_i16..10 {
            let lamp_position = vec2(f32::from(column), f32::from(row)) * 10.0 + Vec2::splat(4.0);
            shadow_index.visit_point(&light, lamp_position, true, |_, _| {
                candidate_count += 1;
            });
            lamp_count += 1;
        }
    }

    println!("Idle update rebuilt {}", shadow_index.rebuilt());
    println!(
        "{lamp_count} lights, {candidate_count} candidates out of {} pairs",
        lamp_count * shadow_index.len(),
    );

    assert_eq!(shadow_index.rebuilt(), 0);
    assert_eq!(candidate_count, 5_200);
}
