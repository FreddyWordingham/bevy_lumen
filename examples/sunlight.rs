use bevy::{camera::ScalingMode, prelude::*, text::FontSize};
use bevy_lumen::prelude::*;

#[derive(Component)]
struct Gate;

#[derive(Resource)]
struct Clock(f32);

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_plugins(LumenPlugin)
        .insert_resource(Clock(0.35))
        .add_systems(Startup, setup)
        .add_systems(Update, controls)
        .run();
}

fn setup(mut commands: Commands) {
    // Enable lighting for this camera.
    commands.spawn((
        Camera2d,
        IsDefaultUiCamera,
        LumenCamera::default(),
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical { viewport_height: 12.0 },
            ..OrthographicProjection::default_2d()
        }),
    ));

    // Terrain tiles.
    for y in -12_i16..12 {
        for x in -18_i16..18 {
            let path = (-1..=0).contains(&x) || (-1..=0).contains(&y);

            let shade = f32::from((x * 17 + y * 13).rem_euclid(5)) * 0.008;

            let color = if path {
                Color::srgb(0.84 + shade, 0.76 + shade, 0.61 + shade)
            } else {
                Color::srgb(0.46 + shade, 0.61 + shade, 0.45 + shade)
            };

            commands.spawn((
                Sprite::from_color(color, Vec2::splat(1.0)),
                Transform::from_xyz(f32::from(x) + 0.5, f32::from(y) + 0.5, 0.0),
            ));
        }
    }

    let stone = Color::srgb(0.94, 0.87, 0.72);
    let copper = Color::srgb(0.96, 0.46, 0.20);

    // Static walls.
    for (x, y, w, h, angle) in [
        (-4.5, 3.0, 4.0, 0.55, 0.0),
        (-2.5, 2.0, 0.55, 2.55, 0.0),
        (4.5, -1.6, 4.0, 0.55, 0.0),
        (6.5, -2.6, 0.55, 2.55, 0.0),
        (-4.5, -2.5, 3.5, 0.55, -0.45),
    ] {
        let size = vec2(w, h);

        commands.spawn((
            Sprite::from_color(stone, size),
            ShadowCaster::new(OccluderShape::Rect(size), 1.6, ShadowMobility::Static),
            Transform::from_xyz(x, y, 1.0).with_rotation(Quat::from_rotation_z(angle)),
        ));
    }

    // A rotating dynamic caster.
    let gate = vec2(2.2, 0.32);

    commands.spawn((
        Gate,
        Sprite::from_color(copper, gate),
        ShadowCaster::new(OccluderShape::Rect(gate), 1.9, ShadowMobility::Dynamic),
        Transform::from_xyz(0.0, 0.0, 2.0).with_rotation(Quat::from_rotation_z(0.35)),
    ));

    // A suspended, partially transparent shadow caster.
    let panel = vec2(2.7, 1.35);

    commands.spawn((
        Sprite::from_color(Color::srgb(0.12, 0.48, 0.53), panel),
        ShadowCaster::new(OccluderShape::Rect(panel), 3.0, ShadowMobility::Stationary)
            .with_base_height(2.5)
            .with_opacity(0.5),
        Transform::from_xyz(4.5, 3.0, 2.0),
    ));

    // UI remains outside the lighting pass.
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(16),
            top: px(14),
            padding: UiRect::axes(px(16), px(10)),
            ..default()
        },
        BackgroundColor(Color::srgb(0.06, 0.11, 0.18)),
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
    time: Res<Time>,
    mut clock: ResMut<Clock>,
    settings: Res<LightingSettings>,
    mut sky: ResMut<Lighting>,
    mut gate: Single<&mut Transform, With<Gate>>,
    mut camera: Single<&mut LumenCamera>,
    mut text: Single<&mut Text>,
) {
    let dt = time.delta_secs();

    let dx = f32::from(keys.pressed(KeyCode::ArrowRight)) - f32::from(keys.pressed(KeyCode::ArrowLeft));

    clock.0 = (dx * dt).mul_add(0.10, clock.0).rem_euclid(1.0);

    sky.set_time(clock.0, &settings);

    if keys.just_pressed(KeyCode::KeyL) {
        sky.enabled = !sky.enabled;
    }

    if keys.just_pressed(KeyCode::KeyM) {
        camera.show_mask = !camera.show_mask;
    }

    if keys.just_pressed(KeyCode::KeyS) {
        sky.static_shadows = !sky.static_shadows;
    }

    if keys.just_pressed(KeyCode::KeyD) {
        sky.dynamic_shadows = !sky.dynamic_shadows;
    }

    if keys.pressed(KeyCode::KeyR) {
        gate.rotate_z(dt);
    }

    let mode = if !sky.enabled {
        "BYPASS"
    } else if camera.show_mask {
        "MASK"
    } else {
        "LIT"
    };

    **text = Text::new(format!(
        "{mode}   /   {:.2}   |   Arrows time   R gate   M mask   S shadows   D dynamic   L bypass",
        clock.0,
    ));
}
