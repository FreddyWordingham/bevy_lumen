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
    // --------------------------------------------------
    // Camera
    // --------------------------------------------------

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

    // --------------------------------------------------
    // Test rooms
    // --------------------------------------------------

    for (i, x) in [-9.0, -3.0, 3.0, 9.0].into_iter().enumerate() {
        for (y, priority) in [(2.6, 1), (-3.4, -1)] {
            let color = if priority > 0 {
                LinearRgba::rgb(1.0, 0.41, 0.07)
            } else {
                LinearRgba::rgb(0.08, 0.62, 1.0)
            };

            // Floor.
            commands.spawn((
                Sprite::from_color(Color::srgb(0.73, 0.77, 0.82), Vec2::splat(5.86)),
                Transform::from_xyz(x, y, 0.0),
            ));

            // Light source.
            commands.spawn((
                PointLight::new(3.1, color),
                ShadowPriority(priority),
                Transform::from_xyz(x - 0.35, y, 0.5),
            ));

            // Wall, or the dynamic door in the
            // upper-left room.
            let size = vec2(0.23, 1.65);

            let door = i == 0 && priority > 0;

            let mobility = if door {
                ShadowMobility::Dynamic
            } else {
                ShadowMobility::Static
            };

            let mut wall = commands.spawn((
                Sprite::from_color(Color::WHITE, size),
                ShadowCaster::new(OccluderShape::Rect(size), 3.0, mobility),
                ShadowReceiver::Surface,
                Transform::from_xyz(x + 0.55, y, 1.0),
            ));

            if door {
                wall.insert(Door);
            }

            // This small receiver behind the wall
            // should agree with its floor.
            commands.spawn((
                Sprite::from_color(Color::WHITE, Vec2::splat(0.42)),
                ShadowReceiver::Surface,
                Transform::from_xyz(x + 1.3, y, 1.0),
            ));
        }
    }

    // --------------------------------------------------
    // Diagnostic display
    // --------------------------------------------------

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
    mut atlas: Single<&mut ShadowAtlasSettings>,
    mut priorities: Query<&mut ShadowPriority>,
    mut door: Single<&mut Transform, With<Door>>,
    mut moving: Local<bool>,
    time: Res<Time>,
) {
    // Toggle overflow policy.
    if keys.just_pressed(KeyCode::Space) {
        atlas.overflow = match atlas.overflow {
            ShadowAtlasOverflow::DropLight => ShadowAtlasOverflow::DisableShadows,

            ShadowAtlasOverflow::DisableShadows => ShadowAtlasOverflow::DropLight,
        };
    }

    // Change the atlas resolution.
    if keys.just_pressed(KeyCode::KeyA) {
        atlas.atlas_size = if atlas.atlas_size == 512 { 1024 } else { 512 };
    }

    // Reverse allocation priority.
    if keys.just_pressed(KeyCode::KeyP) {
        for mut priority in &mut priorities {
            priority.0 = -priority.0;
        }
    }

    // Move the dynamic occluder.
    if keys.just_pressed(KeyCode::KeyM) {
        *moving = !*moving;
    }

    if *moving {
        door.rotate_z(time.delta_secs() * 1.6);
    }
}

#[allow(clippy::needless_pass_by_value)]
fn display(
    stats: Res<LightingStats>,
    camera: Single<Entity, With<LumenCamera>>,
    mut panel: Single<&mut Text, With<Panel>>,
    mut last: Local<Option<CameraLightingStats>>,
) {
    let current = stats.get(*camera).copied();

    // Avoid rebuilding the text when the counters
    // have not changed.
    if current == *last {
        return;
    }

    *last = current;

    let Some(s) = current else {
        panel.0 = "No lighting pass".into();

        return;
    };

    panel.0 = format!(
        "ATLAS  {} px    capacity {}    \
         {:.0}% used    redrawn {}    reused {}\n\
         LIGHTS  {}/{} drawn    shadowed {}    \
         dropped {}    fallback {}    projections {}",
        s.atlas_size,
        s.atlas_capacity,
        s.atlas_utilisation() * 100.0,
        s.atlas_tiles_redrawn,
        s.atlas_tiles_reused,
        s.rendered_lights(),
        s.visible_lights,
        s.shadowed_lights,
        s.dropped_lights,
        s.fallback_lights,
        s.shadow_projections,
    );
}
