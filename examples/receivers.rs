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
    // Predictable lighting for visual inspection.
    sky.outdoor_ambient = Vec3::splat(0.09);

    sky.directional_light.azimuth = PI;

    sky.directional_light.elevation = 0.55;

    sky.directional_light.radiance = vec3(0.95, 0.91, 0.82);

    sky.point_light_scale = 0.0;

    // Camera.
    commands.spawn((
        Camera2d,
        LumenCamera::default(),
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical { viewport_height: 10.0 },

            ..OrthographicProjection::default_2d()
        }),
    ));

    // Floor.
    commands.spawn(Sprite::from_color(Color::srgb(0.66, 0.68, 0.72), Vec2::splat(32.0)));

    let size = vec2(1.8, 2.2);

    // Two identical objects.
    for y in [-2.1, 2.1] {
        // The visual entity owns the physical object.
        let body = commands
            .spawn((
                Body,
                Sprite::from_color(Color::srgb(1.0, 0.64, 0.23), size),
                Transform::from_xyz(0.0, y, 1.0),
                ShadowReceiver::Surface,
            ))
            .id();

        // A separately spawned caster sharing its owner.
        commands.spawn((
            ShadowCaster::new(OccluderShape::Rect(size), 1.6, ShadowMobility::Dynamic),
            ShadowOwner(body),
            Transform::from_xyz(0.0, y, 0.0),
        ));

        // A point light beside each object.
        commands.spawn((
            PointLight {
                intensity: 5.0,

                ..PointLight::new(5.2, LinearRgba::rgb(1.0, 0.76, 0.44))
            },
            Transform::from_xyz(-3.1, y, 0.0),
        ));
    }

    // Independent obstacle beside the lower object.
    let wall = vec2(0.3, 1.1);

    commands.spawn((
        Gate,
        Sprite::from_color(Color::srgb(0.28, 0.66, 1.0), wall),
        ShadowCaster::new(OccluderShape::Rect(wall), 3.0, ShadowMobility::Dynamic),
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

    bodies: Query<Entity, With<Body>>,

    mut gate: Single<&mut Transform, With<Gate>>,

    mut disabled: Local<bool>,

    mut mode: Local<usize>,
) {
    // Move the independent obstacle.
    if keys.just_pressed(KeyCode::Space) {
        gate.translation.y = -5.75 - gate.translation.y;
    }

    // Switch between sunlight and point lights.
    if keys.just_pressed(KeyCode::KeyN) {
        let night = sky.point_light_scale == 0.0;

        sky.point_light_scale = f32::from(night);

        sky.directional_light.elevation = if night { -0.5 } else { 0.55 };
    }

    // Compare the original and corrected lighting.
    if keys.just_pressed(KeyCode::KeyR) {
        *disabled = !*disabled;
    }

    // Cycle through receiver modes.
    if keys.just_pressed(KeyCode::Tab) {
        *mode = (*mode + 1) % 5;
    }

    if keys.any_just_pressed([KeyCode::Tab, KeyCode::KeyR]) {
        let receiver = [
            ShadowReceiver::Surface,
            ShadowReceiver::Anchored,
            ShadowReceiver::Elevated { height: 1.6 },
            ShadowReceiver::Top { height: 3.0 },
            ShadowReceiver::NoShadows,
        ][*mode];

        for body in &bodies {
            if *disabled {
                commands.entity(body).remove::<ShadowReceiver>();
            } else {
                commands.entity(body).insert(receiver);
            }
        }

        info!("Receiver {receiver:?}, disabled {}", *disabled,);
    }
}
