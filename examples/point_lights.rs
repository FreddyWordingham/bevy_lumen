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
    // Lighting camera.
    commands.spawn((
        Camera2d,
        IsDefaultUiCamera,
        LumenCamera::default(),
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical { viewport_height: 12.0 },

            ..OrthographicProjection::default_2d()
        }),
    ));

    // Neutral tiled floor.
    for y in -14_i16..14 {
        for x in -20_i16..20 {
            let v = 0.02_f32.mul_add(f32::from((x + y).rem_euclid(3)), 0.64);

            commands.spawn((
                Sprite::from_color(Color::srgb(v, v, v), Vec2::splat(0.98)),
                Transform::from_xyz(f32::from(x) + 0.5, f32::from(y) + 0.5, 0.0),
            ));
        }
    }

    // Directional shadow casters.
    for (x, y, angle) in [(-5.0, -2.5, -0.5), (5.0, 2.5, -0.5)] {
        let size = vec2(3.6, 0.45);

        commands.spawn((
            Sprite::from_color(Color::WHITE, size),
            ShadowCaster::new(OccluderShape::Rect(size), 2.0, ShadowMobility::Static),
            Transform::from_xyz(x, y, 1.0).with_rotation(Quat::from_rotation_z(angle)),
        ));
    }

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

    spawn_lights(&mut commands, 0);
}

/// Spawn one of three lighting configurations.
fn spawn_lights(commands: &mut Commands, mode: usize) {
    let amber = LinearRgba::rgb(1.0, 0.36, 0.055);

    let blue = LinearRgba::rgb(0.035, 0.52, 1.0);

    let pink = LinearRgba::rgb(1.0, 0.055, 0.36);

    let light = |radius, color| PointLight {
        shadows: false,

        ..PointLight::new(radius, color)
    };

    if mode == 0 {
        // Three overlapping lights.
        commands.spawn((light(5.5, amber), Transform::from_xyz(-3.2, 0.9, 0.0)));

        commands.spawn((light(5.5, blue), Transform::from_xyz(3.2, 0.9, 0.0)));

        commands.spawn((Moving, light(4.3, pink), Transform::from_xyz(0.0, -1.5, 0.0)));
    } else if mode == 1 {
        // 20 × 15 = 300 lights.
        for row in 0_u16..15 {
            for col in 0_u16..20 {
                let x = (f32::from(col) - 9.5) * 0.92;

                let y = (f32::from(row) - 7.0).mul_add(0.65, -0.35);

                let index = usize::from((row + col / 3) % 3);

                let color = [amber, blue, pink][index];

                commands.spawn((light(0.82, color), Transform::from_xyz(x, y, 0.0)));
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
    lights: Query<Entity, With<PointLight>>,
    mut camera: Single<&mut LumenCamera>,
    mut text: Single<&mut Text>,
    mut mode: Local<usize>,
    mut day: Local<bool>,
) {
    let toggles = [KeyCode::Space, KeyCode::KeyD, KeyCode::KeyM, KeyCode::KeyL];

    if !text.0.is_empty() && !keys.any_just_pressed(toggles) {
        return;
    }

    if keys.just_pressed(KeyCode::Space) {
        // This example owns every point light.
        for id in &lights {
            commands.entity(id).despawn();
        }

        *mode = (*mode + 1) % 3;

        spawn_lights(&mut commands, *mode);
    }

    if keys.just_pressed(KeyCode::KeyD) {
        *day = !*day;
    }

    if keys.just_pressed(KeyCode::KeyM) {
        camera.show_mask = !camera.show_mask;
    }

    if keys.just_pressed(KeyCode::KeyL) {
        sky.enabled = !sky.enabled;
    }

    sky.set_time(if *day { 0.36 } else { 0.0 }, &settings);

    let count = [3, 300, 0][*mode];

    let view = if !sky.enabled {
        "BYPASS"
    } else if camera.show_mask {
        "MASK"
    } else if *day {
        "DAY"
    } else {
        "NIGHT"
    };

    text.0 = format!(
        "{view}  /  {count} lights   \
         Space count   Arrows move   \
         D day   M mask   L bypass"
    );
}

#[allow(clippy::needless_pass_by_value)]
fn move_light(keys: Res<ButtonInput<KeyCode>>, time: Res<Time>, mut moving: Query<&mut Transform, With<Moving>>) {
    let axis = |a, b| f32::from(keys.pressed(a)) - f32::from(keys.pressed(b));

    let dir = vec2(
        axis(KeyCode::ArrowRight, KeyCode::ArrowLeft),
        axis(KeyCode::ArrowUp, KeyCode::ArrowDown),
    );

    for mut t in &mut moving {
        t.translation += dir.normalize_or_zero().extend(0.0) * time.delta_secs() * 4.0;
    }
}
