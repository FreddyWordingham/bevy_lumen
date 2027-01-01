//! Inspect per-camera diagnostics as lights, doors and atlas settings change.

use bevy::{camera::ScalingMode, prelude::*};
use bevy_lumen::{PointLight, prelude::*};

#[derive(Component)]
struct Door;

#[derive(Component)]
struct Readout;

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, LumenPlugin))
        .insert_resource(Lighting::at_time(0.0, &default()))
        .insert_resource(ClearColor(Color::srgb(0.035, 0.055, 0.09)))
        .add_systems(Startup, setup)
        .add_systems(Update, (controls, display))
        .run();
}

fn setup(mut commands: Commands) {
    // Start with one fixed resolution for every shadow tile.
    let camera = commands
        .spawn((
            Camera2d,
            Msaa::Off,
            LumenCamera::default(),
            ShadowAtlasSettings {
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

    let lamp_colors = [
        LinearRgba::rgb(1.0, 0.38, 0.08),
        LinearRgba::rgb(0.06, 0.59, 1.0),
        LinearRgba::rgb(0.19, 1.0, 0.52),
        LinearRgba::rgb(0.78, 0.24, 1.0),
    ];

    // Arrange eight independent rooms in two rows.
    for (column, room_x) in [-9.0, -3.0, 3.0, 9.0].into_iter().enumerate() {
        for row in [1_i16, -1] {
            let room_y = f32::from(row).mul_add(3.0, -0.4);
            let room_center = vec2(room_x, room_y);

            let wall_size = vec2(0.24, 1.65);
            let is_door = column == 0 && row == 1;
            let mobility = if is_door {
                ShadowMobility::Dynamic
            } else {
                ShadowMobility::Static
            };

            commands.spawn((
                Sprite::from_color(Color::srgb(0.72, 0.76, 0.82), Vec2::splat(5.86)),
                Transform::from_translation(room_center.extend(0.0)),
            ));

            // The upper row has priority if the shadow atlas runs out of space.
            commands.spawn((
                PointLight::new(2.9, lamp_colors[column]),
                ShadowPriority(row),
                Transform::from_translation(room_center.extend(0.5)),
            ));

            let mut wall_entity = commands.spawn((
                Sprite::from_color(Color::WHITE, wall_size),
                ShadowCaster::new(OccluderShape::Rect(wall_size), 3.0, mobility),
                ShadowReceiver::Surface,
                Transform::from_xyz(room_x + f32::from(row), room_y, 1.0).with_rotation(Quat::from_rotation_z(0.36)),
            ));

            // Only the upper-left room has a moving door.
            if is_door {
                wall_entity.insert(Door);
            }

            // Cover the first column with roofs.
            if column == 0 {
                commands.spawn((
                    Roof::new(OccluderShape::Rect(Vec2::splat(5.86))),
                    Transform::from_translation(room_center.extend(0.0)),
                ));
            }
        }
    }

    // Display the statistics above the rooms and the controls below them.
    commands.spawn((
        UiTargetCamera(camera),
        Readout,
        Text::new("Waiting for the first lighting pass"),
        TextFont::from_font_size(18.0),
        TextColor(Color::srgb(0.85, 0.94, 1.0)),
        Node {
            position_type: PositionType::Absolute,
            left: percent(4),
            top: px(14),
            ..default()
        },
    ));

    commands.spawn((
        UiTargetCamera(camera),
        Text::new("SPACE  Move door     B  Brightness     O  Atlas pressure     D  Day/night     L  Lighting"),
        TextFont::from_font_size(16.0),
        TextColor(Color::srgb(0.52, 0.89, 0.82)),
        Node {
            position_type: PositionType::Absolute,
            left: percent(4),
            bottom: px(14),
            ..default()
        },
    ));
}

#[allow(clippy::needless_pass_by_value)]
fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut animate_door: Local<bool>,
    mut door_transform: Single<&mut Transform, With<Door>>,
    mut atlas_settings: Single<&mut ShadowAtlasSettings>,
    mut sky: ResMut<Lighting>,
    settings: Res<LightingSettings>,
) {
    if keys.just_pressed(KeyCode::Space) {
        *animate_door = !*animate_door;
    }

    if *animate_door {
        door_transform.rotate_z(time.delta_secs() * 1.7);
    }

    // Change intensity without changing geometry.
    if keys.just_pressed(KeyCode::KeyB) {
        sky.point_light_scale = if sky.point_light_scale > 0.5 { 0.25 } else { 1.0 };
    }

    // Force competition for atlas space.
    if keys.just_pressed(KeyCode::KeyO) {
        let tile_size = if atlas_settings.min_tile == 256 { 1024 } else { 256 };
        atlas_settings.min_tile = tile_size;
        atlas_settings.max_tile = tile_size;
    }

    // Toggle daytime while retaining lamp brightness.
    if keys.just_pressed(KeyCode::KeyD) {
        let day_fraction = if sky.directional_light.elevation > 0.0 { 0.0 } else { 0.38 };
        let lamp_scale = sky.point_light_scale;
        sky.set_time(day_fraction, &settings);
        sky.point_light_scale = lamp_scale;
    }

    if keys.just_pressed(KeyCode::KeyL) {
        sky.enabled = !sky.enabled;
    }
}

#[allow(clippy::needless_pass_by_value)]
fn display(
    stats: Res<LightingStats>,
    camera: Single<Entity, With<LumenCamera>>,
    mut readout: Single<&mut Text, With<Readout>>,
    mut previous_stats: Local<Option<CameraLightingStats>>,
) {
    let current_stats = stats.get(*camera).copied();

    // Only refresh the readout when the statistics change.
    if current_stats == *previous_stats {
        return;
    }

    *previous_stats = current_stats;

    let Some(camera_stats) = current_stats else {
        readout.0 = "No lighting pass".into();
        return;
    };

    readout.0 = format!(
        "LIGHTS  {}/{} drawn    {} shadowed    {} dropped       ATLAS  redrawn {}    reused {}    projections {}\n\
         SPRITES  {}/{} drawn    batches {}    bindings {}     ROOFS  {} ({} tris)    SUN  {} tris",
        camera_stats.rendered_lights(),
        camera_stats.visible_lights,
        camera_stats.shadowed_lights,
        camera_stats.dropped_lights,
        camera_stats.atlas_tiles_redrawn,
        camera_stats.atlas_tiles_reused,
        camera_stats.shadow_projections,
        camera_stats.drawn_receivers,
        camera_stats.visible_receivers,
        camera_stats.receiver_batches,
        camera_stats.receiver_bind_groups,
        camera_stats.visible_roofs,
        camera_stats.roof_triangles,
        camera_stats.directional_triangles,
    );
}
