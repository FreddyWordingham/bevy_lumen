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

    if env::args().any(|arg| arg == "--many") {
        app.add_systems(Startup, many);
    } else {
        app.add_systems(Startup, room).add_systems(Update, (controls, move_light));
    }

    app.run();
}

/// Shared camera and floor.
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

    for y in -10_i16..10 {
        for x in -16_i16..16 {
            let v = 0.015_f32.mul_add(f32::from((x + y).rem_euclid(3)), 0.64);

            commands.spawn((
                Sprite::from_color(Color::srgb(v, v, v), Vec2::splat(0.98)),
                Transform::from_xyz(f32::from(x) + 0.5, f32::from(y) + 0.5, 0.0),
            ));
        }
    }
}

/// Two lights separated by a wall and sliding door.
fn room(mut commands: Commands) {
    // Position, dimensions, angle, top height and opacity.
    for (x, y, w, h, angle, top, opacity) in [
        // Central wall.
        (0.0, 2.75, 0.38, 3.5, 0.0, 3.0, 1.0),
        (0.0, -2.75, 0.38, 3.5, 0.0, 3.0, 1.0),
        // Diagonal obstacles.
        (-5.5, 1.9, 2.1, 0.38, 0.6, 3.0, 1.0),
        (5.4, -1.7, 2.1, 0.38, 0.6, 3.0, 1.0),
        // Low, partially transparent obstacle.
        (-4.0, -2.2, 2.2, 0.28, -0.2, 1.0, 0.5),
    ] {
        let size = vec2(w, h);

        commands.spawn((
            Sprite::from_color(Color::WHITE, size),
            ShadowCaster::new(OccluderShape::Rect(size), top, ShadowMobility::Static).with_opacity(opacity),
            Transform::from_xyz(x, y, 1.0).with_rotation(Quat::from_rotation_z(angle)),
        ));
    }

    // Dynamic sliding door.
    let size = vec2(0.38, 2.0);

    commands.spawn((
        Door,
        Sprite::from_color(Color::srgb(1.0, 0.6, 0.24), size),
        ShadowCaster::new(OccluderShape::Rect(size), 3.0, ShadowMobility::Dynamic),
        Transform::from_xyz(0.0, 0.0, 2.0),
    ));

    // Warm point light.
    commands.spawn((
        Amber,
        PointLight::new(7.5, LinearRgba::rgb(1.0, 0.35, 0.04)),
        Transform::from_xyz(-3.5, 0.0, 0.0),
    ));

    // Cool point light.
    commands.spawn((
        Blue,
        PointLight::new(7.5, LinearRgba::rgb(0.03, 0.48, 1.0)),
        Transform::from_xyz(3.5, 0.0, 0.0),
    ));

    // UI.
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
    mut door: Single<&mut Transform, With<Door>>,
    mut blue: Single<&mut PointLight, With<Blue>>,
    mut text: Single<&mut Text>,
    mut day: Local<bool>,
    mut open: Local<bool>,
) {
    let toggles = [KeyCode::Space, KeyCode::KeyS, KeyCode::KeyD, KeyCode::KeyB, KeyCode::KeyN];

    if !text.0.is_empty() && !keys.any_just_pressed(toggles) {
        return;
    }

    // Slide the door into the upper wall.
    if keys.just_pressed(KeyCode::Space) {
        *open = !*open;

        door.translation.y = if *open { 2.1 } else { 0.0 };
    }

    // Toggle all shadows.
    if keys.just_pressed(KeyCode::KeyS) {
        sky.static_shadows = !sky.static_shadows;
    }

    // Toggle dynamic casters.
    if keys.just_pressed(KeyCode::KeyD) {
        sky.dynamic_shadows = !sky.dynamic_shadows;
    }

    // Toggle shadows on the blue light independently.
    if keys.just_pressed(KeyCode::KeyB) {
        blue.shadows = !blue.shadows;
    }

    // Toggle daylight.
    if keys.just_pressed(KeyCode::KeyN) {
        *day = !*day;
    }

    sky.set_time(if *day { 0.36 } else { 0.0 }, &settings);

    let state = |on| if on { "on" } else { "off" };

    let gate = if *open { "open" } else { "closed" };

    text.0 = format!(
        "Space door {gate}   S shadows {}   \
         D dynamic {}   B blue {}   N day   Arrows move",
        state(sky.static_shadows),
        state(sky.dynamic_shadows),
        state(blue.shadows),
    );
}

/// Move the amber emitter independently.
#[allow(clippy::needless_pass_by_value)]
fn move_light(keys: Res<ButtonInput<KeyCode>>, time: Res<Time>, mut amber: Single<&mut Transform, With<Amber>>) {
    let axis = |a, b| f32::from(keys.pressed(a)) - f32::from(keys.pressed(b));

    let dir = vec2(
        axis(KeyCode::ArrowRight, KeyCode::ArrowLeft),
        axis(KeyCode::ArrowUp, KeyCode::ArrowDown),
    );

    if let Some(unit) = dir.try_normalize() {
        amber.translation += unit.extend(0.0) * time.delta_secs() * 4.0;
    }
}

/// Stress scene containing 300 lights and 300 obstacles.
fn many(mut commands: Commands) {
    let colors = [
        LinearRgba::rgb(1.0, 0.35, 0.04),
        LinearRgba::rgb(0.03, 0.48, 1.0),
        LinearRgba::rgb(0.12, 0.95, 0.56),
    ];

    for row in 0_u16..15 {
        for col in 0_u16..20 {
            let pos = vec2((f32::from(col) - 9.5) * 0.94, (f32::from(row) - 7.0) * 0.76);

            let angle = f32::from((col + row) % 8) * FRAC_PI_4;

            let color = colors[usize::from((col / 4 + row / 3) % 3)];

            commands.spawn((PointLight::new(0.58, color), Transform::from_translation(pos.extend(0.0))));

            // Place a small obstacle beside each light.
            let size = vec2(0.08, 0.22);

            let block = pos + Vec2::from_angle(angle) * 0.18;

            commands.spawn((
                Sprite::from_color(Color::WHITE, size),
                ShadowCaster::new(OccluderShape::Rect(size), 3.0, ShadowMobility::Static),
                Transform::from_translation(block.extend(1.0)).with_rotation(Quat::from_rotation_z(angle)),
            ));
        }
    }
}
