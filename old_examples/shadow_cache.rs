//! Inspect shadow cache invalidation as doors, walls and lamps change.

use bevy::{camera::ScalingMode, prelude::*};
use bevy_lumen::{
    Lighting, LumenCamera, LumenPlugin, OccluderShape, PointLight, ShadowAtlasSettings, ShadowCaster, ShadowMobility,
};

#[derive(Component)]
struct Door;

#[derive(Component)]
struct Wall;

#[derive(Component)]
struct Blue;

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, LumenPlugin))
        .insert_resource(Lighting::at_time(0.0, &default()))
        .add_systems(Startup, setup)
        .add_systems(Update, controls)
        .run();
}

fn setup(mut commands: Commands) {
    // Log atlas work so cache hits and redraws are visible.
    commands.spawn((
        Camera2d,
        LumenCamera::default(),
        ShadowAtlasSettings {
            log_allocations: true,
            ..default()
        },
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical { viewport_height: 12.0 },
            ..OrthographicProjection::default_2d()
        }),
    ));

    commands.spawn(Sprite::from_color(Color::srgb(0.74, 0.74, 0.74), Vec2::splat(32.0)));

    commands.spawn((
        PointLight::new(5.5, LinearRgba::rgb(1.0, 0.36, 0.04)),
        Transform::from_xyz(-4.5, 0.0, 0.0),
    ));

    commands.spawn((
        Blue,
        PointLight::new(5.5, LinearRgba::rgb(0.04, 0.48, 1.0)),
        Transform::from_xyz(4.5, 0.0, 0.0),
    ));

    // Keep the obstacle geometry identical for both lamps.
    let obstacle = |obstacle_x, obstacle_y, rotation, mobility| {
        let obstacle_size = vec2(0.28, 1.7);
        (
            Sprite::from_color(Color::WHITE, obstacle_size),
            ShadowCaster::new(OccluderShape::Rect(obstacle_size), 3.0, mobility),
            Transform::from_xyz(obstacle_x, obstacle_y, 1.0).with_rotation(Quat::from_rotation_z(rotation)),
        )
    };

    // The amber light has a fixed obstacle and a moving door.
    commands.spawn(obstacle(-5.9, -1.1, 0.65, ShadowMobility::Static));
    commands.spawn((Door, obstacle(-3.1, 0.0, 0.0, ShadowMobility::Dynamic)));

    // The blue light has one wall with adjustable opacity.
    commands.spawn((Wall, obstacle(3.0, 0.7, -0.4, ShadowMobility::Static)));

    info!(
        "Space door, W wall opacity, B brightness, \
         M move lamp, D dynamic shadows, R resolution"
    );
}

#[allow(clippy::needless_pass_by_value)]
fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    mut door_transform: Single<&mut Transform, (With<Door>, Without<Blue>)>,
    mut wall_caster: Single<&mut ShadowCaster, With<Wall>>,
    mut blue_lamp: Single<(&mut Transform, &mut PointLight), With<Blue>>,
    mut atlas_settings: Single<&mut ShadowAtlasSettings>,
    mut sky: ResMut<Lighting>,
) {
    if keys.just_pressed(KeyCode::Space) {
        door_transform.translation.y = 2.0 - door_transform.translation.y;
    }

    // Toggle wall opacity between 1.0 and 0.25.
    if keys.just_pressed(KeyCode::KeyW) {
        wall_caster.opacity = 1.25 - wall_caster.opacity;
    }

    let (blue_transform, blue_light) = &mut *blue_lamp;
    if keys.just_pressed(KeyCode::KeyB) {
        blue_light.intensity = 2.5 - blue_light.intensity;
    }

    if keys.just_pressed(KeyCode::KeyM) {
        blue_transform.translation.y = -1.0 - blue_transform.translation.y;
    }

    if keys.just_pressed(KeyCode::KeyD) {
        sky.dynamic_shadows = !sky.dynamic_shadows;
    }

    if keys.just_pressed(KeyCode::KeyR) {
        atlas_settings.max_tile = if atlas_settings.max_tile == 128 { 1024 } else { 128 };
    }
}
