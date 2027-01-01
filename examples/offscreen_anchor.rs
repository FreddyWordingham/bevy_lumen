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
    // ------------------------------------------------
    // Camera
    // ------------------------------------------------

    commands.spawn((
        Camera2d,
        Msaa::Off,
        LumenCamera::default(),
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedHorizontal { viewport_width: 16.0 },

            ..OrthographicProjection::default_2d()
        }),
    ));

    // ------------------------------------------------
    // Background
    // ------------------------------------------------

    commands.spawn(Sprite::from_color(Color::srgb(0.3, 0.4, 0.52), Vec2::splat(50.0)));

    // ------------------------------------------------
    // Receiver sprites
    // ------------------------------------------------

    let strip = || Sprite::from_color(Color::WHITE, vec2(14.0, 0.9));

    // Upper strip samples a single position.
    commands.spawn((
        strip(),
        Transform::from_xyz(-3.0, 0.8, 1.0),
        ShadowReceiver::Anchored,
        LightAnchor(vec2(-6.25, 0.0)),
    ));

    // Lower strip samples each individual pixel.
    commands.spawn((strip(), Transform::from_xyz(-3.0, -0.8, 1.0), ShadowReceiver::Surface));

    // ------------------------------------------------
    // Point light
    // ------------------------------------------------

    // The light reaches x = -8.25.
    // The starting camera sees x = -8 to +8.

    commands.spawn((
        PointLight::new(2.0, LinearRgba::rgb(1.0, 0.35, 0.03)),
        Transform::from_xyz(-10.25, 0.8, 2.0),
        Sprite::from_color(Color::srgb(1.0, 0.83, 0.46), Vec2::splat(0.24)),
        Emissive::default(),
    ));

    // ------------------------------------------------
    // Anchor marker
    // ------------------------------------------------

    commands.spawn((
        Sprite::from_color(Color::srgb(0.2, 0.85, 1.0), Vec2::splat(0.13)),
        Transform::from_xyz(-9.25, 0.8, 2.0),
        Emissive::default(),
    ));

    // ------------------------------------------------
    // Movable occluder
    // ------------------------------------------------

    let size = vec2(0.18, 1.2);

    commands.spawn((
        ShadowCaster::new(OccluderShape::Rect(size), 3.0, ShadowMobility::Dynamic),
        Sprite::from_color(Color::srgb(0.18, 0.22, 0.3), size),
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

    mut view: Local<usize>,

    mut camera: Single<&mut Transform, With<Camera2d>>,

    mut blocker: Single<&mut Transform, (With<ShadowCaster>, Without<Camera2d>)>,

    mut light: Single<&mut PointLight>,
) {
    // ------------------------------------------------
    // Camera positions
    // ------------------------------------------------

    if keys.just_pressed(KeyCode::Space) {
        let positions = [0.0, -0.5, -4.0];

        *view = (*view + 1) % positions.len();

        camera.translation.x = positions[*view];

        info!("Camera x = {}", camera.translation.x,);
    }

    // ------------------------------------------------
    // Move the occluder
    // ------------------------------------------------

    if keys.just_pressed(KeyCode::KeyB) {
        blocker.translation.y = if blocker.translation.y > 1.0 { 0.8 } else { 2.6 };
    }

    // ------------------------------------------------
    // Toggle the lamp
    // ------------------------------------------------

    if keys.just_pressed(KeyCode::KeyL) {
        light.intensity = if light.intensity > 0.0 { 0.0 } else { 2.0 };
    }
}
