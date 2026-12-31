use bevy::prelude::*;
use bevy_lumen::{PointLight, prelude::*};

fn main() {
    let mut app = App::new();

    app.add_plugins((TransformPlugin, LumenPlugin));

    // 100 x 100 casters, spaced two metres apart.
    for y in -50_i16..50 {
        for x in -50_i16..50 {
            app.world_mut().spawn((
                ShadowCaster::new(OccluderShape::Rect(Vec2::splat(0.5)), 2.8, ShadowMobility::Static),
                Transform::from_xyz(f32::from(x) * 2.0, f32::from(y) * 2.0, 0.0),
            ));
        }
    }

    // Initial population of the cache.
    app.update();

    let index = app.world().resource::<ShadowIndex>();

    println!("First update rebuilt {}", index.rebuilt(),);

    assert_eq!(index.rebuilt(), 10_000);

    // Nothing has moved.
    app.update();

    let index = app.world().resource::<ShadowIndex>();

    let light = PointLight {
        radius: 4.0,
        ..default()
    };

    let mut candidates = 0;
    let mut lights = 0;

    // 20 x 20 point light positions.
    for y in -10_i16..10 {
        for x in -10_i16..10 {
            let pos = vec2(f32::from(x), f32::from(y)) * 10.0 + Vec2::splat(4.0);

            index.visit_point(&light, pos, true, |_, _| {
                candidates += 1;
            });

            lights += 1;
        }
    }

    println!("Idle update rebuilt {}", index.rebuilt(),);

    println!(
        "{lights} lights, {candidates} candidates out of {} pairs",
        lights * index.len(),
    );

    assert_eq!(index.rebuilt(), 0);
    assert_eq!(candidates, 5_200);
}
