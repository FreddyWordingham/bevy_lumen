//! Compare owner-aware lighting on two sprites as a separate gate moves across one of them.

use std::f32::consts::PI;

use bevy::{camera::ScalingMode, prelude::*};
use bevy_lumen::{
    Lighting, LumenCamera, LumenPlugin, OccluderShape, PointLight, ShadowCaster, ShadowMobility, ShadowOwner, ShadowReceiver,
};

#[derive(Component)]
struct Body;

#[derive(Component)]
struct Gate;

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, LumenPlugin))
        .add_systems(Startup, setup)
        .add_systems(Update, controls)
        .run();
}

fn setup(mut commands: Commands, mut sky: ResMut<Lighting>) {
    // Start with a fixed sun angle and switch the lamps off.
    sky.outdoor_ambient = Vec3::splat(0.09);
    sky.directional_light.azimuth = PI;
    sky.directional_light.elevation = 0.55;
    sky.directional_light.radiance = vec3(0.95, 0.91, 0.82);
    sky.point_light_scale = 0.0;

    commands.spawn((
        Camera2d,
        LumenCamera::default(),
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical { viewport_height: 10.0 },
            ..OrthographicProjection::default_2d()
        }),
    ));

    commands.spawn(Sprite::from_color(Color::srgb(0.66, 0.68, 0.72), Vec2::splat(32.0)));

    let body_size = vec2(1.8, 2.2);
    for body_y in [-2.1, 2.1] {
        // The sprite owns its separately spawned shadow caster.
        let body_entity = commands
            .spawn((
                Body,
                Sprite::from_color(Color::srgb(1.0, 0.64, 0.23), body_size),
                Transform::from_xyz(0.0, body_y, 1.0),
                ShadowReceiver::Surface,
            ))
            .id();

        // Share the owner so the sprite ignores its own shadow.
        commands.spawn((
            ShadowCaster::new(OccluderShape::Rect(body_size), 1.6, ShadowMobility::Dynamic),
            ShadowOwner(body_entity),
            Transform::from_xyz(0.0, body_y, 0.0),
        ));

        commands.spawn((
            PointLight {
                intensity: 5.0,
                ..PointLight::new(5.2, LinearRgba::rgb(1.0, 0.76, 0.44))
            },
            Transform::from_xyz(-3.1, body_y, 0.0),
        ));
    }

    // A gate with its own owner can still shade the lower sprite.
    let gate_size = vec2(0.3, 1.1);
    commands.spawn((
        Gate,
        Sprite::from_color(Color::srgb(0.28, 0.66, 1.0), gate_size),
        ShadowCaster::new(OccluderShape::Rect(gate_size), 3.0, ShadowMobility::Dynamic),
        ShadowReceiver::Surface,
        Transform::from_xyz(-1.65, -1.65, 1.0),
    ));

    info!("R receivers, Space gate, N night, Tab mode");
}

#[allow(clippy::needless_pass_by_value)]
fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    mut sky: ResMut<Lighting>,
    body_entities: Query<Entity, With<Body>>,
    mut gate_transform: Single<&mut Transform, With<Gate>>,
    mut receivers_disabled: Local<bool>,
    mut receiver_mode: Local<usize>,
) {
    if keys.just_pressed(KeyCode::Space) {
        gate_transform.translation.y = -5.75 - gate_transform.translation.y;
    }

    // Switch between sunlight and point lights.
    if keys.just_pressed(KeyCode::KeyN) {
        let switch_to_night = sky.point_light_scale == 0.0;
        sky.point_light_scale = f32::from(switch_to_night);
        sky.directional_light.elevation = if switch_to_night { -0.5 } else { 0.55 };
    }

    if keys.just_pressed(KeyCode::KeyR) {
        *receivers_disabled = !*receivers_disabled;
    }

    if keys.just_pressed(KeyCode::Tab) {
        *receiver_mode = (*receiver_mode + 1) % 5;
    }

    if keys.any_just_pressed([KeyCode::Tab, KeyCode::KeyR]) {
        let receiver = [
            ShadowReceiver::Surface,
            ShadowReceiver::Anchored,
            ShadowReceiver::Elevated { height: 1.6 },
            ShadowReceiver::Top { height: 3.0 },
            ShadowReceiver::NoShadows,
        ][*receiver_mode];

        for body_entity in &body_entities {
            if *receivers_disabled {
                commands.entity(body_entity).remove::<ShadowReceiver>();
            } else {
                commands.entity(body_entity).insert(receiver);
            }
        }

        info!("Receiver {receiver:?}, disabled {}", *receivers_disabled);
    }
}
