use bevy::{camera::ScalingMode, prelude::*};
use bevy_lumen::{PointLight, prelude::*};

// ----------------------------------------------------
// Components
// ----------------------------------------------------

#[derive(Component)]
struct Door;

#[derive(Component)]
struct Readout;

// ----------------------------------------------------
// Application
// ----------------------------------------------------

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, LumenPlugin))
        .insert_resource(Lighting::at_time(0.0, &default()))
        .insert_resource(ClearColor(Color::srgb(0.035, 0.055, 0.09)))
        .add_systems(Startup, setup)
        .add_systems(Update, (controls, display))
        .run();
}

// ----------------------------------------------------
// Scene creation
// ----------------------------------------------------

fn setup(mut commands: Commands) {
    // Camera.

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

    // Four light colours.

    let colors = [
        LinearRgba::rgb(1.0, 0.38, 0.08),
        LinearRgba::rgb(0.06, 0.59, 1.0),
        LinearRgba::rgb(0.19, 1.0, 0.52),
        LinearRgba::rgb(0.78, 0.24, 1.0),
    ];

    // Two rows of four independent lighting scenes.

    for (i, x) in [-9.0, -3.0, 3.0, 9.0].into_iter().enumerate() {
        for row in [1_i16, -1] {
            let y = f32::from(row).mul_add(3.0, -0.4);

            let center = vec2(x, y);

            let size = vec2(0.24, 1.65);

            let moving = i == 0 && row == 1;

            let mobility = if moving {
                ShadowMobility::Dynamic
            } else {
                ShadowMobility::Static
            };

            // Ground.

            commands.spawn((
                Sprite::from_color(Color::srgb(0.72, 0.76, 0.82), Vec2::splat(5.86)),
                Transform::from_translation(center.extend(0.0)),
            ));

            // The upper row has priority if the
            // shadow atlas runs out of space.

            commands.spawn((
                PointLight::new(2.9, colors[i]),
                ShadowPriority(row),
                Transform::from_translation(center.extend(0.5)),
            ));

            // Each light has an associated obstruction.

            let mut wall = commands.spawn((
                Sprite::from_color(Color::WHITE, size),
                ShadowCaster::new(OccluderShape::Rect(size), 3.0, mobility),
                ShadowReceiver::Surface,
                Transform::from_xyz(x + f32::from(row), y, 1.0).with_rotation(Quat::from_rotation_z(0.36)),
            ));

            // The upper-left obstruction is movable.

            if moving {
                wall.insert(Door);
            }

            // Cover the first column with roofs.

            if i == 0 {
                commands.spawn((
                    Roof::new(OccluderShape::Rect(Vec2::splat(5.86))),
                    Transform::from_translation(center.extend(0.0)),
                ));
            }
        }
    }

    // ------------------------------------------------
    // Diagnostic overlay
    // ------------------------------------------------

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

    // ------------------------------------------------
    // Instructions
    // ------------------------------------------------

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

// ----------------------------------------------------
// Controls
// ----------------------------------------------------

#[allow(clippy::needless_pass_by_value)]
fn controls(
    keys: Res<ButtonInput<KeyCode>>,

    time: Res<Time>,

    mut moving: Local<bool>,

    mut door: Single<&mut Transform, With<Door>>,

    mut atlas: Single<&mut ShadowAtlasSettings>,

    mut sky: ResMut<Lighting>,

    settings: Res<LightingSettings>,
) {
    // Toggle continuous movement.

    if keys.just_pressed(KeyCode::Space) {
        *moving = !*moving;
    }

    if *moving {
        door.rotate_z(time.delta_secs() * 1.7);
    }

    // Change intensity without changing geometry.

    if keys.just_pressed(KeyCode::KeyB) {
        sky.point_light_scale = if sky.point_light_scale > 0.5 { 0.25 } else { 1.0 };
    }

    // Force competition for atlas space.

    if keys.just_pressed(KeyCode::KeyO) {
        let side = if atlas.min_tile == 256 { 1024 } else { 256 };

        atlas.min_tile = side;

        atlas.max_tile = side;
    }

    // Toggle daytime while retaining lamp brightness.

    if keys.just_pressed(KeyCode::KeyD) {
        let t = if sky.directional_light.elevation > 0.0 { 0.0 } else { 0.38 };

        let scale = sky.point_light_scale;

        sky.set_time(t, &settings);

        sky.point_light_scale = scale;
    }

    // Toggle the entire lighting pass.

    if keys.just_pressed(KeyCode::KeyL) {
        sky.enabled = !sky.enabled;
    }
}

// ----------------------------------------------------
// Display public lighting statistics
// ----------------------------------------------------

#[allow(clippy::needless_pass_by_value)]
fn display(
    stats: Res<LightingStats>,

    camera: Single<Entity, With<LumenCamera>>,

    mut text: Single<&mut Text, With<Readout>>,

    mut last: Local<Option<CameraLightingStats>>,
) {
    let current = stats.get(*camera).copied();

    // Avoid rebuilding the text when the displayed
    // statistics have not changed.

    if current == *last {
        return;
    }

    *last = current;

    let Some(s) = current else {
        text.0 = "No lighting pass".into();

        return;
    };

    text.0 = format!(
        "LIGHTS  {}/{} drawn    {} shadowed    {} dropped       ATLAS  redrawn {}    reused {}    projections {}\n\
         SPRITES  {}/{} drawn    batches {}    bindings {}     ROOFS  {} ({} tris)    SUN  {} tris",
        s.rendered_lights(),
        s.visible_lights,
        s.shadowed_lights,
        s.dropped_lights,
        s.atlas_tiles_redrawn,
        s.atlas_tiles_reused,
        s.shadow_projections,
        s.drawn_receivers,
        s.visible_receivers,
        s.receiver_batches,
        s.receiver_bind_groups,
        s.visible_roofs,
        s.roof_triangles,
        s.directional_triangles,
    );
}
