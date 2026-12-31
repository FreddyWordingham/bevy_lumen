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
    // Camera and allocation settings.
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
    commands.spawn(Sprite::from_color(Color::srgb(0.73, 0.73, 0.73), Vec2::splat(100.0)));

    // Thin obstacles make resolution differences obvious.
    for (x, y, angle) in [
        (0.0, 0.0, 0.0),
        (-4.9, 1.5, 0.65),
        (4.9, -1.5, 0.65),
        (-2.1, -1.5, -0.42),
        (2.1, 1.5, -0.42),
    ] {
        let size = vec2(0.22, 1.6);

        commands.spawn((
            Sprite::from_color(Color::WHITE, size),
            ShadowCaster::new(OccluderShape::Rect(size), 3.0, ShadowMobility::Static),
            Transform::from_xyz(x, y, 1.0).with_rotation(Quat::from_rotation_z(angle)),
        ));
    }

    // Amber light.
    commands.spawn((
        PointLight::new(7.0, LinearRgba::rgb(1.0, 0.35, 0.04)),
        Transform::from_xyz(-3.5, 0.0, 0.0),
    ));

    // Blue light, with a slight allocation priority.
    commands.spawn((
        PointLight::new(6.5, LinearRgba::rgb(0.03, 0.48, 1.0)),
        ShadowPriority(1),
        Transform::from_xyz(3.5, 0.0, 0.0),
    ));

    // Six additional lights which can be enabled
    // to force competition for atlas space.
    for x in [-6.0, 0.0, 6.0] {
        for y in [-4.0, 4.0] {
            commands.spawn((
                Extra,
                PointLight {
                    radius: 7.5,
                    intensity: 0.0,

                    ..default()
                },
                Transform::from_xyz(x, y, 0.0),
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

    mut extras: Query<&mut PointLight, With<Extra>>,

    mut blue: Single<&mut ShadowPriority>,
) {
    let (projection, settings) = &mut *camera;

    // Zoom in and out.
    if let Projection::Orthographic(p) = &mut **projection {
        if keys.just_pressed(KeyCode::ArrowUp) {
            p.scale = (p.scale * 0.5).max(0.25);
        }

        if keys.just_pressed(KeyCode::ArrowDown) {
            p.scale = (p.scale * 2.0).min(8.0);
        }
    }

    // Toggle Stage 6B-style fixed resolution.
    if keys.just_pressed(KeyCode::Space) {
        let fixed = settings.min_tile != settings.max_tile;

        (settings.min_tile, settings.max_tile) = if fixed { (128, 128) } else { (64, 1024) };

        info!("Fixed resolution = {fixed}");
    }

    // Introduce competition for atlas space.
    if keys.just_pressed(KeyCode::KeyC) {
        for mut light in &mut extras {
            light.intensity = if light.intensity > 0.0 { 0.0 } else { 0.45 };
        }
    }

    // Toggle the blue light's allocation priority.
    if keys.just_pressed(KeyCode::KeyP) {
        blue.0 = 1 - blue.0;

        info!("Blue priority = {}", blue.0);
    }
}
