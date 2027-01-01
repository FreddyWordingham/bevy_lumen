//! Compare shadow priorities and overflow policies when eight lights compete for four atlas tiles.

use bevy::{camera::ScalingMode, prelude::*};
use bevy_lumen::{PointLight, prelude::*};

#[derive(Component)]
struct Panel;

#[derive(Component)]
struct Door;

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, LumenPlugin))
        .insert_resource(Lighting::at_time(0.0, &default()))
        .insert_resource(ClearColor(Color::srgb(0.03, 0.04, 0.06)))
        .add_systems(Startup, setup)
        .add_systems(Update, (controls, display))
        .run();
}

fn setup(mut commands: Commands) {
    // Use fixed tile sizes so that only four shadow maps fit at first.
    let camera = commands
        .spawn((
            Camera2d,
            Msaa::Off,
            LumenCamera::default(),
            ShadowAtlasSettings {
                atlas_size: 512,
                min_tile: 256,
                max_tile: 256,
                ..default()
            },
            Projection::Orthographic(OrthographicProjection {
                scaling_mode: ScalingMode::AutoMin {
                    min_width: 26.0,
                    min_height: 16.5,
                },
                ..OrthographicProjection::default_2d()
            }),
        ))
        .id();

    // Give the four amber lights priority over the four blue lights.
    for (column, room_x) in [-9.0, -3.0, 3.0, 9.0].into_iter().enumerate() {
        for (room_y, priority) in [(2.6, 1), (-3.4, -1)] {
            let lamp_color = if priority > 0 {
                LinearRgba::rgb(1.0, 0.41, 0.07)
            } else {
                LinearRgba::rgb(0.08, 0.62, 1.0)
            };

            commands.spawn((
                Sprite::from_color(Color::srgb(0.73, 0.77, 0.82), Vec2::splat(5.86)),
                Transform::from_xyz(room_x, room_y, 0.0),
            ));

            commands.spawn((
                PointLight::new(3.1, lamp_color),
                ShadowPriority(priority),
                Transform::from_xyz(room_x - 0.35, room_y, 0.5),
            ));

            // Only the upper-left room has a moving door.
            let wall_size = vec2(0.23, 1.65);
            let is_door = column == 0 && priority > 0;
            let mobility = if is_door {
                ShadowMobility::Dynamic
            } else {
                ShadowMobility::Static
            };

            let mut wall_entity = commands.spawn((
                Sprite::from_color(Color::WHITE, wall_size),
                ShadowCaster::new(OccluderShape::Rect(wall_size), 3.0, mobility),
                ShadowReceiver::Surface,
                Transform::from_xyz(room_x + 0.55, room_y, 1.0),
            ));

            if is_door {
                wall_entity.insert(Door);
            }

            // The small receiver and the floor behind the wall should receive the same shadow.
            commands.spawn((
                Sprite::from_color(Color::WHITE, Vec2::splat(0.42)),
                ShadowReceiver::Surface,
                Transform::from_xyz(room_x + 1.3, room_y, 1.0),
            ));
        }
    }

    // Show the counters and controls on the same camera as the test rooms.
    commands.spawn((
        UiTargetCamera(camera),
        Panel,
        Text::new("Waiting for the first lighting pass"),
        TextFont::from_font_size(19.0),
        TextColor(Color::srgb(0.86, 0.93, 1.0)),
        Node {
            position_type: PositionType::Absolute,
            top: px(18),
            left: percent(4),
            ..default()
        },
    ));

    commands.spawn((
        UiTargetCamera(camera),
        Text::new(
            "SPACE  Overflow policy      \
             A  Atlas size      \
             P  Swap priorities      \
             M  Move door",
        ),
        TextFont::from_font_size(17.0),
        TextColor(Color::srgb(0.58, 0.92, 0.84)),
        Node {
            position_type: PositionType::Absolute,
            bottom: px(18),
            left: percent(4),
            ..default()
        },
    ));
}

#[allow(clippy::needless_pass_by_value)]
fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    mut atlas_settings: Single<&mut ShadowAtlasSettings>,
    mut priorities: Query<&mut ShadowPriority>,
    mut door_transform: Single<&mut Transform, With<Door>>,
    mut animate_door: Local<bool>,
    time: Res<Time>,
) {
    if keys.just_pressed(KeyCode::Space) {
        atlas_settings.overflow = match atlas_settings.overflow {
            ShadowAtlasOverflow::DropLight => ShadowAtlasOverflow::DisableShadows,
            ShadowAtlasOverflow::DisableShadows => ShadowAtlasOverflow::DropLight,
        };
    }

    if keys.just_pressed(KeyCode::KeyA) {
        atlas_settings.atlas_size = if atlas_settings.atlas_size == 512 { 1024 } else { 512 };
    }

    if keys.just_pressed(KeyCode::KeyP) {
        for mut priority in &mut priorities {
            priority.0 = -priority.0;
        }
    }

    if keys.just_pressed(KeyCode::KeyM) {
        *animate_door = !*animate_door;
    }

    if *animate_door {
        door_transform.rotate_z(time.delta_secs() * 1.6);
    }
}

#[allow(clippy::needless_pass_by_value)]
fn display(
    stats: Res<LightingStats>,
    camera: Single<Entity, With<LumenCamera>>,
    mut panel: Single<&mut Text, With<Panel>>,
    mut previous_stats: Local<Option<CameraLightingStats>>,
) {
    let current_stats = stats.get(*camera).copied();

    // Avoid rebuilding the text when the counters have not changed.
    if current_stats == *previous_stats {
        return;
    }

    *previous_stats = current_stats;

    let Some(camera_stats) = current_stats else {
        panel.0 = "No lighting pass".into();
        return;
    };

    panel.0 = format!(
        "ATLAS  {} px    capacity {}    \
         {:.0}% used    redrawn {}    reused {}\n\
         LIGHTS  {}/{} drawn    shadowed {}    \
         dropped {}    fallback {}    projections {}",
        camera_stats.atlas_size,
        camera_stats.atlas_capacity,
        camera_stats.atlas_utilisation() * 100.0,
        camera_stats.atlas_tiles_redrawn,
        camera_stats.atlas_tiles_reused,
        camera_stats.rendered_lights(),
        camera_stats.visible_lights,
        camera_stats.shadowed_lights,
        camera_stats.dropped_lights,
        camera_stats.fallback_lights,
        camera_stats.shadow_projections,
    );
}
