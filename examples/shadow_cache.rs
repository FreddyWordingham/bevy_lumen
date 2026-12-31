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
    // Camera.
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

    // Neutral floor.
    commands.spawn(Sprite::from_color(Color::srgb(0.74, 0.74, 0.74), Vec2::splat(32.0)));

    // Amber light.
    commands.spawn((
        PointLight::new(5.5, LinearRgba::rgb(1.0, 0.36, 0.04)),
        Transform::from_xyz(-4.5, 0.0, 0.0),
    ));

    // Blue light.
    commands.spawn((
        Blue,
        PointLight::new(5.5, LinearRgba::rgb(0.04, 0.48, 1.0)),
        Transform::from_xyz(4.5, 0.0, 0.0),
    ));

    // Shared obstacle construction.
    let obstacle = |x, y, angle, mobility| {
        let size = vec2(0.28, 1.7);

        (
            Sprite::from_color(Color::WHITE, size),
            ShadowCaster::new(OccluderShape::Rect(size), 3.0, mobility),
            Transform::from_xyz(x, y, 1.0).with_rotation(Quat::from_rotation_z(angle)),
        )
    };

    // Static obstacle beside the amber light.
    commands.spawn(obstacle(-5.9, -1.1, 0.65, ShadowMobility::Static));

    // Dynamic door beside the amber light.
    commands.spawn((Door, obstacle(-3.1, 0.0, 0.0, ShadowMobility::Dynamic)));

    // Static wall beside the blue light.
    commands.spawn((Wall, obstacle(3.0, 0.7, -0.4, ShadowMobility::Static)));

    info!(
        "Space door, W wall opacity, B brightness, \
         M move lamp, D dynamic shadows, R resolution"
    );
}

#[allow(clippy::needless_pass_by_value)]
fn controls(
    keys: Res<ButtonInput<KeyCode>>,

    mut door: Single<&mut Transform, (With<Door>, Without<Blue>)>,

    mut wall: Single<&mut ShadowCaster, With<Wall>>,

    mut blue: Single<(&mut Transform, &mut PointLight), With<Blue>>,

    mut settings: Single<&mut ShadowAtlasSettings>,

    mut sky: ResMut<Lighting>,
) {
    // Move the door between its two positions.
    if keys.just_pressed(KeyCode::Space) {
        door.translation.y = 2.0 - door.translation.y;
    }

    // Toggle wall opacity between 1.0 and 0.25.
    if keys.just_pressed(KeyCode::KeyW) {
        wall.opacity = 1.25 - wall.opacity;
    }

    // Toggle the blue light's intensity.
    if keys.just_pressed(KeyCode::KeyB) {
        blue.1.intensity = 2.5 - blue.1.intensity;
    }

    // Move the blue light.
    if keys.just_pressed(KeyCode::KeyM) {
        blue.0.translation.y = -1.0 - blue.0.translation.y;
    }

    // Toggle dynamic occluders.
    if keys.just_pressed(KeyCode::KeyD) {
        sky.dynamic_shadows = !sky.dynamic_shadows;
    }

    // Toggle the maximum shadow resolution.
    if keys.just_pressed(KeyCode::KeyR) {
        settings.max_tile = if settings.max_tile == 128 { 1024 } else { 128 };
    }
}
