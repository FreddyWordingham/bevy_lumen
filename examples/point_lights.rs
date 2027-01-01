//! Compare scenes with zero, three or 300 unshadowed lamps.

use bevy::{camera::ScalingMode, prelude::*, text::FontSize};
use bevy_lumen::{
    Lighting, LightingSettings, LumenCamera, LumenPlugin, OccluderShape, PointLight, ShadowCaster, ShadowMobility,
};

#[derive(Component)]
struct Moving;

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, LumenPlugin))
        .add_systems(Startup, setup)
        .add_systems(Update, (controls, move_light).chain())
        .run();
}

fn setup(mut commands: Commands) {
    commands.spawn((
        Camera2d,
        IsDefaultUiCamera,
        LumenCamera::default(),
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical { viewport_height: 12.0 },
            ..OrthographicProjection::default_2d()
        }),
    ));

    // Vary the floor brightness slightly between adjacent tiles.
    for tile_y in -14_i16..14 {
        for tile_x in -20_i16..20 {
            let tile_brightness = 0.02_f32.mul_add(f32::from((tile_x + tile_y).rem_euclid(3)), 0.64);
            commands.spawn((
                Sprite::from_color(
                    Color::srgb(tile_brightness, tile_brightness, tile_brightness),
                    Vec2::splat(0.98),
                ),
                Transform::from_xyz(f32::from(tile_x) + 0.5, f32::from(tile_y) + 0.5, 0.0),
            ));
        }
    }

    // Only the sun casts shadows from these walls.
    for (wall_x, wall_y, wall_rotation) in [(-5.0, -2.5, -0.5), (5.0, 2.5, -0.5)] {
        let wall_size = vec2(3.6, 0.45);
        commands.spawn((
            Sprite::from_color(Color::WHITE, wall_size),
            ShadowCaster::new(OccluderShape::Rect(wall_size), 2.0, ShadowMobility::Static),
            Transform::from_xyz(wall_x, wall_y, 1.0).with_rotation(Quat::from_rotation_z(wall_rotation)),
        ));
    }

    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(16),
            top: px(14),
            padding: UiRect::axes(px(14), px(9)),
            ..default()
        },
        BackgroundColor(Color::srgb(0.05, 0.08, 0.13)),
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(16.0),
            ..default()
        },
    ));

    spawn_lights(&mut commands, 0);
}

/// Spawn one of three lighting configurations.
fn spawn_lights(commands: &mut Commands, light_mode: usize) {
    let amber = LinearRgba::rgb(1.0, 0.36, 0.055);
    let blue = LinearRgba::rgb(0.035, 0.52, 1.0);
    let pink = LinearRgba::rgb(1.0, 0.055, 0.36);

    let unshadowed_lamp = |radius, color| PointLight {
        shadows: false,
        ..PointLight::new(radius, color)
    };

    if light_mode == 0 {
        // Move the pink lamp independently of the other two.
        commands.spawn((unshadowed_lamp(5.5, amber), Transform::from_xyz(-3.2, 0.9, 0.0)));
        commands.spawn((unshadowed_lamp(5.5, blue), Transform::from_xyz(3.2, 0.9, 0.0)));
        commands.spawn((Moving, unshadowed_lamp(4.3, pink), Transform::from_xyz(0.0, -1.5, 0.0)));
    } else if light_mode == 1 {
        // Arrange 300 lamps in 15 rows of 20.
        for row in 0_u16..15 {
            for column in 0_u16..20 {
                let lamp_x = (f32::from(column) - 9.5) * 0.92;
                let lamp_y = (f32::from(row) - 7.0).mul_add(0.65, -0.35);

                let color_index = usize::from((row + column / 3) % 3);
                let color = [amber, blue, pink][color_index];

                commands.spawn((unshadowed_lamp(0.82, color), Transform::from_xyz(lamp_x, lamp_y, 0.0)));
            }
        }
    }

    // Mode 2 deliberately contains no lights.
}

#[allow(clippy::needless_pass_by_value, clippy::too_many_arguments)]
fn controls(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<LightingSettings>,
    mut sky: ResMut<Lighting>,
    lamp_entities: Query<Entity, With<PointLight>>,
    mut camera: Single<&mut LumenCamera>,
    mut text: Single<&mut Text>,
    mut light_mode: Local<usize>,
    mut daytime: Local<bool>,
) {
    let control_keys = [KeyCode::Space, KeyCode::KeyD, KeyCode::KeyM, KeyCode::KeyL];

    if !text.0.is_empty() && !keys.any_just_pressed(control_keys) {
        return;
    }

    if keys.just_pressed(KeyCode::Space) {
        // Remove the previous configuration before spawning its replacement.
        for lamp_entity in &lamp_entities {
            commands.entity(lamp_entity).despawn();
        }

        *light_mode = (*light_mode + 1) % 3;
        spawn_lights(&mut commands, *light_mode);
    }

    if keys.just_pressed(KeyCode::KeyD) {
        *daytime = !*daytime;
    }

    if keys.just_pressed(KeyCode::KeyM) {
        camera.show_mask = !camera.show_mask;
    }

    if keys.just_pressed(KeyCode::KeyL) {
        sky.enabled = !sky.enabled;
    }

    sky.set_time(if *daytime { 0.36 } else { 0.0 }, &settings);

    let lamp_count = [3, 300, 0][*light_mode];
    let view_name = if !sky.enabled {
        "BYPASS"
    } else if camera.show_mask {
        "MASK"
    } else if *daytime {
        "DAY"
    } else {
        "NIGHT"
    };

    text.0 = format!(
        "{view_name}  /  {lamp_count} lights   \
         Space count   Arrows move   \
         D day   M mask   L bypass"
    );
}

#[allow(clippy::needless_pass_by_value)]
fn move_light(keys: Res<ButtonInput<KeyCode>>, time: Res<Time>, mut moving_lamps: Query<&mut Transform, With<Moving>>) {
    let axis = |positive_key, negative_key| f32::from(keys.pressed(positive_key)) - f32::from(keys.pressed(negative_key));
    let direction = vec2(
        axis(KeyCode::ArrowRight, KeyCode::ArrowLeft),
        axis(KeyCode::ArrowUp, KeyCode::ArrowDown),
    );

    for mut lamp_transform in &mut moving_lamps {
        lamp_transform.translation += direction.normalize_or_zero().extend(0.0) * time.delta_secs() * 4.0;
    }
}
