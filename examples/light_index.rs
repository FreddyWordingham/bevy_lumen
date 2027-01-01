use bevy::{camera::ScalingMode, prelude::*};
use bevy_lumen::{PointLight, prelude::*};

#[derive(Component)]
struct Fixture {
    origin: Vec2,

    blue: bool,

    primary: bool,
}

#[derive(Resource)]
struct Demo {
    split: bool,

    raised: bool,

    shifted: bool,
}

fn main() {
    let mut sky = Lighting::at_time(0.0, &LightingSettings::default());

    sky.point_light_scale = 1.0;

    App::new()
        .add_plugins(DefaultPlugins)
        .insert_resource(sky)
        .insert_resource(Demo {
            split: true,
            raised: true,
            shifted: false,
        })
        .add_plugins(LumenPlugin)
        .add_systems(Startup, setup)
        .add_systems(Update, controls)
        .run();
}

fn setup(mut commands: Commands) {
    // ------------------------------------------------
    // Camera
    // ------------------------------------------------

    commands.spawn((
        Camera2d,
        Msaa::Off,
        LumenCamera::default(),
        // Keep shadow resolution identical on both
        // the indexed and linear paths.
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

    // ------------------------------------------------
    // Background
    // ------------------------------------------------

    commands.spawn(Sprite::from_color(Color::srgb(0.12, 0.15, 0.2), Vec2::splat(200.0)));

    // ------------------------------------------------
    // Lighting fixtures
    // ------------------------------------------------

    for i in 0_u16..48 {
        let col = f32::from(i % 8);

        let row = f32::from(i / 8);

        let centre = vec2((col - 3.5) * 10.0, (row - 2.5) * 7.5);

        // Every fourth fixture is elevated.
        let blue = (i + i / 8) % 4 == 0;

        let colour = if blue {
            LinearRgba::rgb(0.12, 0.65, 1.0)
        } else {
            LinearRgba::rgb(1.0, 0.43, 0.10)
        };

        // --------------------------------------------
        // Floor
        // --------------------------------------------

        commands.spawn((
            Sprite::from_color(Color::srgb(0.62, 0.68, 0.77), vec2(9.9, 7.4)),
            Transform::from_translation(centre.extend(0.1)),
        ));

        // --------------------------------------------
        // Wall
        // --------------------------------------------

        let size = vec2(4.8, 0.8);

        commands.spawn((
            Sprite::from_color(Color::WHITE, size),
            Transform::from_translation((centre + vec2(0.0, 0.6)).extend(1.0)),
            ShadowCaster::new(OccluderShape::Rect(size), 2.6, ShadowMobility::Static),
            ShadowReceiver::Top { height: 2.6 },
        ));

        // --------------------------------------------
        // Anchored receiver
        // --------------------------------------------

        commands.spawn((
            Sprite::from_color(Color::WHITE, Vec2::splat(0.76)),
            Transform::from_translation((centre + vec2(2.7, -1.3)).extend(1.5)),
            ShadowReceiver::Anchored,
        ));

        // --------------------------------------------
        // Point lights
        // --------------------------------------------

        let origin = centre + vec2(-1.4, -1.3);

        // One fixture emits either:
        //
        // 3 lights × 1 intensity
        // 1 light  × 3 intensity

        for j in 0..3 {
            let mut e = commands.spawn((
                Fixture {
                    origin,
                    blue,
                    primary: j == 0,
                },
                Transform::from_translation(origin.extend(2.0)),
                PointLight {
                    height: if blue { 3.5 } else { 1.5 },

                    intensity: 1.0,

                    ..PointLight::new(6.0, colour)
                },
            ));

            // Only the primary light needs a
            // visible emissive indicator.
            if j == 0 {
                e.insert((Sprite::from_color(Color::WHITE, Vec2::splat(0.38)), Emissive::default()));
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
    // ------------------------------------------------
    // Change daylight
    // ------------------------------------------------

    if keys.just_pressed(KeyCode::KeyD) {
        let t = if sky.directional_light.elevation > 0.0 { 0.0 } else { 0.4 };

        sky.set_time(t, &settings);

        sky.point_light_scale = 1.0;
    }

    // ------------------------------------------------
    // Change point light configuration
    // ------------------------------------------------

    if keys.just_pressed(KeyCode::KeyL) {
        demo.split = !demo.split;
    }

    if keys.just_pressed(KeyCode::KeyH) {
        demo.raised = !demo.raised;
    }

    if keys.just_pressed(KeyCode::KeyM) {
        demo.shifted = !demo.shifted;
    }

    if !demo.is_changed() {
        return;
    }

    for (f, mut light, mut transform) in &mut fixtures {
        light.intensity = if demo.split {
            1.0
        } else if f.primary {
            3.0
        } else {
            0.0
        };

        light.height = if f.blue && demo.raised { 3.5 } else { 1.5 };

        transform.translation.x = f.origin.x + if demo.shifted { 2.8 } else { 0.0 };
    }

    info!(
        "{} lights, raised={}, shifted={}",
        if demo.split { 144 } else { 48 },
        demo.raised,
        demo.shifted,
    );
}
