//! Compare ordinary and emissive displays behind a moving shutter.

use std::f32::consts::PI;

use bevy::{camera::ScalingMode, prelude::*};
use bevy_lumen::{
    Emissive, Lighting, LumenCamera, LumenPlugin, OccluderShape, PointLight, ShadowCaster, ShadowMobility, ShadowReceiver,
};

#[derive(Component)]
struct Display;

#[derive(Component)]
struct Shutter;

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, LumenPlugin))
        .add_systems(Startup, setup)
        .add_systems(Update, controls)
        .run();
}

fn setup(mut commands: Commands, mut sky: ResMut<Lighting>) {
    // Use fixed lighting so the two displays are easy to compare.
    sky.outdoor_ambient = Vec3::splat(0.045);
    sky.directional_light.azimuth = PI;
    sky.directional_light.elevation = -0.6;
    sky.directional_light.radiance = vec3(0.87, 0.81, 0.73);
    sky.point_light_scale = 0.0;

    commands.spawn((
        Camera2d,
        Msaa::Off,
        LumenCamera::default(),
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical { viewport_height: 8.0 },
            ..OrthographicProjection::default_2d()
        }),
    ));

    commands.spawn(Sprite::from_color(Color::srgb(0.55, 0.61, 0.68), Vec2::splat(40.0)));

    // Build the same casing and three coloured strips for each display.
    for display_x in [-3.0, 3.0] {
        commands.spawn((
            Sprite::from_color(Color::srgb(0.32, 0.4, 0.5), vec2(4.6, 4.0)),
            Transform::from_xyz(display_x, 0.0, 1.0),
            ShadowReceiver::Surface,
        ));

        for (strip_y, strip_color) in [
            (1.0, Color::srgb(0.18, 0.94, 0.94)),
            (0.0, Color::srgb(1.0, 0.57, 0.16)),
            (-1.0, Color::srgba(0.18, 0.94, 0.94, 0.5)),
        ] {
            let mut strip_entity = commands.spawn((
                Sprite::from_color(strip_color, vec2(3.6, 0.56)),
                Transform::from_xyz(display_x, strip_y, 2.0),
                ShadowReceiver::Surface,
            ));

            // Only the right display is emissive.
            if display_x > 0.0 {
                strip_entity.insert((Display, Emissive::default()));
            }
        }
    }

    // Move the shutter independently of both displays.
    let shutter_size = vec2(0.8, 5.0);
    commands.spawn((
        Shutter,
        Sprite::from_color(Color::srgb(0.65, 0.69, 0.78), shutter_size),
        Transform::from_xyz(0.0, 0.0, 3.0),
        ShadowReceiver::Surface,
        ShadowCaster::new(OccluderShape::Rect(shutter_size), 2.6, ShadowMobility::Dynamic),
    ));

    // A separate lamp below the right display illuminates nearby surfaces.
    commands.spawn((
        PointLight::new(5.5, LinearRgba::rgb(0.4, 0.85, 1.0)),
        Transform::from_xyz(3.0, -2.5, 0.0),
    ));

    info!(
        "E emission, N daylight, P point light, \
         Space shutter, B brightness"
    );
}

#[allow(clippy::needless_pass_by_value)]
fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    mut sky: ResMut<Lighting>,
    display_strips: Query<(Entity, Option<&Emissive>), With<Display>>,
    mut shutter_transform: Single<&mut Transform, With<Shutter>>,
    mut dimmed: Local<bool>,
) {
    if keys.just_pressed(KeyCode::KeyN) {
        sky.directional_light.elevation *= -1.0;
    }

    if keys.just_pressed(KeyCode::KeyP) {
        sky.point_light_scale = 1.0 - sky.point_light_scale;
    }

    if keys.just_pressed(KeyCode::Space) {
        shutter_transform.translation.x = 3.0 - shutter_transform.translation.x;
    }

    if keys.just_pressed(KeyCode::KeyB) {
        *dimmed = !*dimmed;
    }

    if keys.any_just_pressed([KeyCode::KeyE, KeyCode::KeyB]) {
        let intensity = if *dimmed { 0.25 } else { 1.0 };
        for (strip_entity, emission) in &display_strips {
            let emission_enabled = emission.is_some() ^ keys.just_pressed(KeyCode::KeyE);

            if emission_enabled {
                commands.entity(strip_entity).insert(Emissive { intensity });
            } else {
                commands.entity(strip_entity).remove::<Emissive>();
            }
        }
    }
}
