//! Compare one bright lamp with three co-located lamps of equal total intensity.

use bevy::{camera::ScalingMode, prelude::*};
use bevy_lumen::{PointLight, prelude::*};

#[derive(Component)]
struct Fixture {
    lamp_origin: Vec2,
    is_blue: bool,
    is_primary: bool,
}

#[derive(Resource)]
struct Demo {
    split_intensity: bool,
    raise_blue_lamps: bool,
    offset_lamps: bool,
}

fn main() {
    let mut sky = Lighting::at_time(0.0, &LightingSettings::default());
    sky.point_light_scale = 1.0;

    App::new()
        .add_plugins(DefaultPlugins)
        .insert_resource(sky)
        .insert_resource(Demo {
            split_intensity: true,
            raise_blue_lamps: true,
            offset_lamps: false,
        })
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
        // Use the same shadow resolution for indexed and linear searches.
        ShadowAtlasSettings {
            min_tile: 128,
            max_tile: 128,
            ..default()
        },
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::AutoMin {
                min_width: 82.0,
                min_height: 47.0,
            },
            ..OrthographicProjection::default_2d()
        }),
    ));

    commands.spawn(Sprite::from_color(Color::srgb(0.12, 0.15, 0.2), Vec2::splat(200.0)));

    // Each room contains a wall, an anchored receiver and a light fixture.
    for fixture_index in 0_u16..48 {
        let column = f32::from(fixture_index % 8);
        let row = f32::from(fixture_index / 8);
        let room_center = vec2((column - 3.5) * 10.0, (row - 2.5) * 7.5);

        // The blue fixtures begin above the wall tops.
        let is_blue = (fixture_index + fixture_index / 8) % 4 == 0;
        let lamp_color = if is_blue {
            LinearRgba::rgb(0.12, 0.65, 1.0)
        } else {
            LinearRgba::rgb(1.0, 0.43, 0.10)
        };

        commands.spawn((
            Sprite::from_color(Color::srgb(0.62, 0.68, 0.77), vec2(9.9, 7.4)),
            Transform::from_translation(room_center.extend(0.1)),
        ));

        let wall_size = vec2(4.8, 0.8);
        commands.spawn((
            Sprite::from_color(Color::WHITE, wall_size),
            Transform::from_translation((room_center + vec2(0.0, 0.6)).extend(1.0)),
            ShadowCaster::new(OccluderShape::Rect(wall_size), 2.6, ShadowMobility::Static),
            ShadowReceiver::Top { height: 2.6 },
        ));

        commands.spawn((
            Sprite::from_color(Color::WHITE, Vec2::splat(0.76)),
            Transform::from_translation((room_center + vec2(2.7, -1.3)).extend(1.5)),
            ShadowReceiver::Anchored,
        ));

        let lamp_origin = room_center + vec2(-1.4, -1.3);

        // Split three units of intensity across three lamps or assign all three to the first lamp.
        for lamp_index in 0..3 {
            let mut lamp_entity = commands.spawn((
                Fixture {
                    lamp_origin,
                    is_blue,
                    is_primary: lamp_index == 0,
                },
                Transform::from_translation(lamp_origin.extend(2.0)),
                PointLight {
                    height: if is_blue { 3.5 } else { 1.5 },
                    intensity: 1.0,
                    ..PointLight::new(6.0, lamp_color)
                },
            ));

            // Use a single emissive marker for each group of lamps.
            if lamp_index == 0 {
                lamp_entity.insert((Sprite::from_color(Color::WHITE, Vec2::splat(0.38)), Emissive::default()));
            }
        }
    }

    info!(
        "L: 144/48 lights, H: blue lamp height, \
         M: move lamps, D: day/night"
    );
}

#[allow(clippy::needless_pass_by_value)]
fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    mut demo: ResMut<Demo>,
    mut sky: ResMut<Lighting>,
    settings: Res<LightingSettings>,
    mut fixtures: Query<(&Fixture, &mut PointLight, &mut Transform)>,
) {
    // Keep lamp intensity constant as daylight changes.
    if keys.just_pressed(KeyCode::KeyD) {
        let day_fraction = if sky.directional_light.elevation > 0.0 { 0.0 } else { 0.4 };
        sky.set_time(day_fraction, &settings);
        sky.point_light_scale = 1.0;
    }

    if keys.just_pressed(KeyCode::KeyL) {
        demo.split_intensity = !demo.split_intensity;
    }

    if keys.just_pressed(KeyCode::KeyH) {
        demo.raise_blue_lamps = !demo.raise_blue_lamps;
    }

    if keys.just_pressed(KeyCode::KeyM) {
        demo.offset_lamps = !demo.offset_lamps;
    }

    if !demo.is_changed() {
        return;
    }

    for (fixture, mut light, mut transform) in &mut fixtures {
        light.intensity = if demo.split_intensity {
            1.0
        } else if fixture.is_primary {
            3.0
        } else {
            0.0
        };

        light.height = if fixture.is_blue && demo.raise_blue_lamps { 3.5 } else { 1.5 };
        transform.translation.x = fixture.lamp_origin.x + if demo.offset_lamps { 2.8 } else { 0.0 };
    }

    info!(
        "{} lights, raised={}, shifted={}",
        if demo.split_intensity { 144 } else { 48 },
        demo.raise_blue_lamps,
        demo.offset_lamps,
    );
}
