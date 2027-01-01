//! Inspect coloured lamp shadows around a door or run the 300-light scene with `--many`.

use std::{env, f32::consts::FRAC_PI_4};

use bevy::{camera::ScalingMode, prelude::*, text::FontSize};
use bevy_lumen::{
    Lighting, LightingSettings, LumenCamera, LumenPlugin, OccluderShape, PointLight, ShadowCaster, ShadowMobility,
};

#[derive(Component)]
struct Door;

#[derive(Component)]
struct Amber;

#[derive(Component)]
struct Blue;

fn main() {
    let mut app = App::new();
    app.add_plugins((DefaultPlugins, LumenPlugin))
        .insert_resource(Lighting::at_time(0.0, &default()))
        .add_systems(Startup, setup);

    if env::args().any(|argument| argument == "--many") {
        app.add_systems(Startup, many);
    } else {
        app.add_systems(Startup, room).add_systems(Update, (controls, move_light));
    }

    app.run();
}

/// Set up the same camera and tiled floor for both scenes.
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

    for tile_y in -10_i16..10 {
        for tile_x in -16_i16..16 {
            let tile_brightness = 0.015_f32.mul_add(f32::from((tile_x + tile_y).rem_euclid(3)), 0.64);
            commands.spawn((
                Sprite::from_color(
                    Color::srgb(tile_brightness, tile_brightness, tile_brightness),
                    Vec2::splat(0.98),
                ),
                Transform::from_xyz(f32::from(tile_x) + 0.5, f32::from(tile_y) + 0.5, 0.0),
            ));
        }
    }
}

/// Separate two lamps with a wall and a sliding door.
fn room(mut commands: Commands) {
    for (wall_x, wall_y, width, depth, rotation, top_height, opacity) in [
        // Leave a gap for the sliding door.
        (0.0, 2.75, 0.38, 3.5, 0.0, 3.0, 1.0),
        (0.0, -2.75, 0.38, 3.5, 0.0, 3.0, 1.0),
        // Angle the two outer walls.
        (-5.5, 1.9, 2.1, 0.38, 0.6, 3.0, 1.0),
        (5.4, -1.7, 2.1, 0.38, 0.6, 3.0, 1.0),
        // Let some light pass through the low wall.
        (-4.0, -2.2, 2.2, 0.28, -0.2, 1.0, 0.5),
    ] {
        let wall_size = vec2(width, depth);
        commands.spawn((
            Sprite::from_color(Color::WHITE, wall_size),
            ShadowCaster::new(OccluderShape::Rect(wall_size), top_height, ShadowMobility::Static).with_opacity(opacity),
            Transform::from_xyz(wall_x, wall_y, 1.0).with_rotation(Quat::from_rotation_z(rotation)),
        ));
    }

    let door_size = vec2(0.38, 2.0);
    commands.spawn((
        Door,
        Sprite::from_color(Color::srgb(1.0, 0.6, 0.24), door_size),
        ShadowCaster::new(OccluderShape::Rect(door_size), 3.0, ShadowMobility::Dynamic),
        Transform::from_xyz(0.0, 0.0, 2.0),
    ));

    commands.spawn((
        Amber,
        PointLight::new(7.5, LinearRgba::rgb(1.0, 0.35, 0.04)),
        Transform::from_xyz(-3.5, 0.0, 0.0),
    ));

    commands.spawn((
        Blue,
        PointLight::new(7.5, LinearRgba::rgb(0.03, 0.48, 1.0)),
        Transform::from_xyz(3.5, 0.0, 0.0),
    ));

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
}

#[allow(clippy::needless_pass_by_value, clippy::too_many_arguments)]
fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<LightingSettings>,
    mut sky: ResMut<Lighting>,
    mut door_transform: Single<&mut Transform, With<Door>>,
    mut blue_lamp: Single<&mut PointLight, With<Blue>>,
    mut text: Single<&mut Text>,
    mut daytime: Local<bool>,
    mut door_open: Local<bool>,
) {
    let control_keys = [KeyCode::Space, KeyCode::KeyS, KeyCode::KeyD, KeyCode::KeyB, KeyCode::KeyN];

    if !text.0.is_empty() && !keys.any_just_pressed(control_keys) {
        return;
    }

    // Slide the door into the upper wall.
    if keys.just_pressed(KeyCode::Space) {
        *door_open = !*door_open;
        door_transform.translation.y = if *door_open { 2.1 } else { 0.0 };
    }

    if keys.just_pressed(KeyCode::KeyS) {
        sky.static_shadows = !sky.static_shadows;
    }

    if keys.just_pressed(KeyCode::KeyD) {
        sky.dynamic_shadows = !sky.dynamic_shadows;
    }

    // Toggle shadows on the blue light independently.
    if keys.just_pressed(KeyCode::KeyB) {
        blue_lamp.shadows = !blue_lamp.shadows;
    }

    if keys.just_pressed(KeyCode::KeyN) {
        *daytime = !*daytime;
    }

    sky.set_time(if *daytime { 0.36 } else { 0.0 }, &settings);

    let state_label = |enabled| if enabled { "on" } else { "off" };
    let door_state = if *door_open { "open" } else { "closed" };

    text.0 = format!(
        "Space door {door_state}   S shadows {}   \
         D dynamic {}   B blue {}   N day   Arrows move",
        state_label(sky.static_shadows),
        state_label(sky.dynamic_shadows),
        state_label(blue_lamp.shadows),
    );
}

/// Move the amber emitter independently.
#[allow(clippy::needless_pass_by_value)]
fn move_light(keys: Res<ButtonInput<KeyCode>>, time: Res<Time>, mut amber_transform: Single<&mut Transform, With<Amber>>) {
    let axis = |positive_key, negative_key| f32::from(keys.pressed(positive_key)) - f32::from(keys.pressed(negative_key));
    let direction = vec2(
        axis(KeyCode::ArrowRight, KeyCode::ArrowLeft),
        axis(KeyCode::ArrowUp, KeyCode::ArrowDown),
    );

    if let Some(unit_direction) = direction.try_normalize() {
        amber_transform.translation += unit_direction.extend(0.0) * time.delta_secs() * 4.0;
    }
}

/// Pair each of the 300 lights with a nearby obstacle.
fn many(mut commands: Commands) {
    let lamp_colors = [
        LinearRgba::rgb(1.0, 0.35, 0.04),
        LinearRgba::rgb(0.03, 0.48, 1.0),
        LinearRgba::rgb(0.12, 0.95, 0.56),
    ];

    for row in 0_u16..15 {
        for column in 0_u16..20 {
            let lamp_position = vec2((f32::from(column) - 9.5) * 0.94, (f32::from(row) - 7.0) * 0.76);
            let rotation = f32::from((column + row) % 8) * FRAC_PI_4;
            let lamp_color = lamp_colors[usize::from((column / 4 + row / 3) % 3)];

            commands.spawn((
                PointLight::new(0.58, lamp_color),
                Transform::from_translation(lamp_position.extend(0.0)),
            ));

            let obstacle_size = vec2(0.08, 0.22);
            let obstacle_position = lamp_position + Vec2::from_angle(rotation) * 0.18;
            commands.spawn((
                Sprite::from_color(Color::WHITE, obstacle_size),
                ShadowCaster::new(OccluderShape::Rect(obstacle_size), 3.0, ShadowMobility::Static),
                Transform::from_translation(obstacle_position.extend(1.0)).with_rotation(Quat::from_rotation_z(rotation)),
            ));
        }
    }
}
