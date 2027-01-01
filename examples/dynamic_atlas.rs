//! Inspect point shadow resolution as the camera zooms and more lights compete for space.

use bevy::{camera::ScalingMode, prelude::*};
use bevy_lumen::{
    Lighting, LumenCamera, LumenPlugin, OccluderShape, PointLight, ShadowAtlasSettings, ShadowCaster, ShadowMobility,
    ShadowPriority,
};

#[derive(Component)]
struct Extra;

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, LumenPlugin))
        .insert_resource(Lighting::at_time(0.0, &default()))
        .add_systems(Startup, setup)
        .add_systems(Update, controls)
        .run();
}

fn setup(mut commands: Commands) {
    // Log atlas changes as the camera zooms.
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

    commands.spawn(Sprite::from_color(Color::srgb(0.73, 0.73, 0.73), Vec2::splat(100.0)));

    // Thin obstacles make resolution differences obvious.
    for (obstacle_x, obstacle_y, rotation) in [
        (0.0, 0.0, 0.0),
        (-4.9, 1.5, 0.65),
        (4.9, -1.5, 0.65),
        (-2.1, -1.5, -0.42),
        (2.1, 1.5, -0.42),
    ] {
        let obstacle_size = vec2(0.22, 1.6);
        commands.spawn((
            Sprite::from_color(Color::WHITE, obstacle_size),
            ShadowCaster::new(OccluderShape::Rect(obstacle_size), 3.0, ShadowMobility::Static),
            Transform::from_xyz(obstacle_x, obstacle_y, 1.0).with_rotation(Quat::from_rotation_z(rotation)),
        ));
    }

    commands.spawn((
        PointLight::new(7.0, LinearRgba::rgb(1.0, 0.35, 0.04)),
        Transform::from_xyz(-3.5, 0.0, 0.0),
    ));

    // Give the blue light a slight priority advantage over the amber light.
    commands.spawn((
        PointLight::new(6.5, LinearRgba::rgb(0.03, 0.48, 1.0)),
        ShadowPriority(1),
        Transform::from_xyz(3.5, 0.0, 0.0),
    ));

    // Six extra lights start switched off.
    for lamp_x in [-6.0, 0.0, 6.0] {
        for lamp_y in [-4.0, 4.0] {
            commands.spawn((
                Extra,
                PointLight {
                    radius: 7.5,
                    intensity: 0.0,
                    ..default()
                },
                Transform::from_xyz(lamp_x, lamp_y, 0.0),
            ));
        }
    }

    info!(
        "Up/down zoom, Space fixed/dynamic, \
         C crowd, P blue priority"
    );
}

#[allow(clippy::needless_pass_by_value)]
fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    mut camera: Single<(&mut Projection, &mut ShadowAtlasSettings)>,
    mut extra_lights: Query<&mut PointLight, With<Extra>>,
    mut blue_priority: Single<&mut ShadowPriority>,
) {
    let (projection, atlas_settings) = &mut *camera;

    if let Projection::Orthographic(orthographic) = &mut **projection {
        if keys.just_pressed(KeyCode::ArrowUp) {
            orthographic.scale = (orthographic.scale * 0.5).max(0.25);
        }

        if keys.just_pressed(KeyCode::ArrowDown) {
            orthographic.scale = (orthographic.scale * 2.0).min(8.0);
        }
    }

    // Switch between fixed and adaptive tile sizes.
    if keys.just_pressed(KeyCode::Space) {
        let fixed_resolution = atlas_settings.min_tile != atlas_settings.max_tile;
        (atlas_settings.min_tile, atlas_settings.max_tile) = if fixed_resolution { (128, 128) } else { (64, 1024) };

        info!("Fixed resolution = {fixed_resolution}");
    }

    // Introduce competition for atlas space.
    if keys.just_pressed(KeyCode::KeyC) {
        for mut light in &mut extra_lights {
            light.intensity = if light.intensity > 0.0 { 0.0 } else { 0.45 };
        }
    }

    if keys.just_pressed(KeyCode::KeyP) {
        blue_priority.0 = 1 - blue_priority.0;

        info!("Blue priority = {}", blue_priority.0);
    }
}
