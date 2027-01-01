//! Observe a visible sprite sampling a lamp beyond the camera bounds.

use bevy::{camera::ScalingMode, prelude::*};
use bevy_lumen::{PointLight, prelude::*};

fn main() {
    let mut sky = Lighting::at_time(0.0, &LightingSettings::default());
    sky.outdoor_ambient = vec3(0.06, 0.085, 0.13);
    sky.point_light_scale = 1.0;

    App::new()
        .add_plugins(DefaultPlugins)
        .insert_resource(sky)
        .add_plugins(LumenPlugin)
        .add_systems(Startup, setup)
        .add_systems(Update, controls)
        .run();
}

fn setup(mut commands: Commands) {
    commands.spawn((
        Camera2d,
        Msaa::Off,
        LumenCamera::default(),
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedHorizontal { viewport_width: 16.0 },
            ..OrthographicProjection::default_2d()
        }),
    ));

    commands.spawn(Sprite::from_color(Color::srgb(0.3, 0.4, 0.52), Vec2::splat(50.0)));

    let strip_sprite = || Sprite::from_color(Color::WHITE, vec2(14.0, 0.9));

    // The upper strip samples one position beyond the left edge of the view.
    commands.spawn((
        strip_sprite(),
        Transform::from_xyz(-3.0, 0.8, 1.0),
        ShadowReceiver::Anchored,
        LightAnchor(vec2(-6.25, 0.0)),
    ));

    // The lower strip samples each pixel independently.
    commands.spawn((strip_sprite(), Transform::from_xyz(-3.0, -0.8, 1.0), ShadowReceiver::Surface));

    // The light reaches x = -8.25.
    // The initial camera covers x = -8 to +8.
    commands.spawn((
        PointLight::new(2.0, LinearRgba::rgb(1.0, 0.35, 0.03)),
        Transform::from_xyz(-10.25, 0.8, 2.0),
        Sprite::from_color(Color::srgb(1.0, 0.83, 0.46), Vec2::splat(0.24)),
        Emissive::default(),
    ));

    // Mark the offscreen sample position so it becomes visible when the camera pans.
    commands.spawn((
        Sprite::from_color(Color::srgb(0.2, 0.85, 1.0), Vec2::splat(0.13)),
        Transform::from_xyz(-9.25, 0.8, 2.0),
        Emissive::default(),
    ));

    // The blocker can slide between the lamp and the sample position.
    let blocker_size = vec2(0.18, 1.2);
    commands.spawn((
        ShadowCaster::new(OccluderShape::Rect(blocker_size), 3.0, ShadowMobility::Dynamic),
        Sprite::from_color(Color::srgb(0.18, 0.22, 0.3), blocker_size),
        Transform::from_xyz(-9.75, 2.6, 2.0),
    ));

    info!(
        "Space cycles camera positions. \
         B moves the blocker. \
         L toggles the lamp."
    );
}

#[allow(clippy::needless_pass_by_value)]
fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    mut camera_index: Local<usize>,
    mut camera_transform: Single<&mut Transform, With<Camera2d>>,
    mut blocker_transform: Single<&mut Transform, (With<ShadowCaster>, Without<Camera2d>)>,
    mut light: Single<&mut PointLight>,
) {
    if keys.just_pressed(KeyCode::Space) {
        let camera_positions = [0.0, -0.5, -4.0];
        *camera_index = (*camera_index + 1) % camera_positions.len();
        camera_transform.translation.x = camera_positions[*camera_index];

        info!("Camera x = {}", camera_transform.translation.x);
    }

    if keys.just_pressed(KeyCode::KeyB) {
        blocker_transform.translation.y = if blocker_transform.translation.y > 1.0 { 0.8 } else { 2.6 };
    }

    if keys.just_pressed(KeyCode::KeyL) {
        light.intensity = if light.intensity > 0.0 { 0.0 } else { 2.0 };
    }
}
