use bevy::{
    camera::{Hdr, ScalingMode},
    core_pipeline::tonemapping::Tonemapping,
    input::common_conditions::input_just_pressed,
    post_process::bloom::Bloom,
    prelude::*,
};
use bevy_lumen::{PointLight, prelude::*};

mod shared;
use shared::CameraPlugin;

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, CameraPlugin, LumenPlugin))
        .init_resource::<DayClock>()
        .add_systems(Startup, (spawn_camera, spawn_terrain, spawn_altar))
        .add_systems(
            Update,
            (
                toggle_gizmos,
                toggle_flicker.run_if(input_just_pressed(KeyCode::KeyF)),
                toggle_self_occlusion.run_if(input_just_pressed(KeyCode::KeyO)),
                update_day_clock,
                update_lighting.run_if(resource_changed::<DayClock>),
            ),
        )
        .run();
}

#[derive(Resource)]
struct DayClock {
    fraction: f32,
}

impl Default for DayClock {
    fn default() -> Self {
        Self { fraction: 0.20 }
    }
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Camera2d,
        LumenCamera::default(),
        Hdr,
        Tonemapping::SomewhatBoringDisplayTransform,
        Bloom::default(),
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical { viewport_height: 10.0 },
            ..OrthographicProjection::default_2d()
        }),
    ));
}

fn spawn_terrain(mut commands: Commands) {
    // Each square measures one metre on the ground.
    for tile_y in -5_i16..5 {
        for tile_x in -5_i16..5 {
            let colour = if (tile_x + tile_y) % 2 == 0 {
                Color::srgb(0.63, 0.73, 0.58)
            } else {
                Color::srgb(0.68, 0.78, 0.63)
            };

            commands.spawn((
                Sprite::from_color(colour, Vec2::ONE),
                Transform::from_xyz(f32::from(tile_x) + 0.5, f32::from(tile_y) + 0.5, 0.0),
            ));
        }
    }
}

const ALTAR_FLICKER: LightFlicker = LightFlicker {
    amplitude: 0.55,
    frequency_hz: 12.0,
    seed: Some(42),
};

#[derive(Component)]
struct AltarFlame;

fn spawn_altar(mut commands: Commands, asset_server: Res<AssetServer>) {
    let artwork_size = vec2(3.0, 2.6);
    let top_height = 1.0;

    let altar = commands
        .spawn((
            Sprite {
                image: asset_server.load("altar.png"),
                custom_size: Some(artwork_size),
                ..default()
            },
            Transform::from_xyz(0.0, 0.0, 2.0),
            ShadowCaster {
                shape: OccluderShape::Rect(vec2(2.75, 1.2)),
                top_height,
                local_transform: Isometry2d::from_xy(0.0, -0.55),
                ..default()
            },
            ShadowReceiver::Top { height: top_height },
        ))
        .id();

    // The flame sprite, bloom and pool of light share a single flicker pattern.
    commands.spawn((
        AltarFlame,
        ChildOf(altar),
        ShadowOwner(altar),
        ALTAR_FLICKER,
        Sprite {
            image: asset_server.load("emissive.png"),
            color: Color::linear_rgb(0.42, 1.0, 0.20),
            custom_size: Some(artwork_size),
            ..default()
        },
        Emissive { intensity: 7.0 },
        PointLight {
            color: LinearRgba::rgb(0.55, 1.0, 0.25),
            radius: 7.0,
            intensity: 0.2,
            self_occlusion: false,
            ..default()
        },
        Transform::from_xyz(0.0, 0.0, 0.01),
    ));
}

fn update_day_clock(time: Res<Time>, mut day_clock: ResMut<DayClock>, mut window: Single<&mut Window>) {
    day_clock.fraction += time.delta_secs() / 60.0;

    if day_clock.fraction > 1.0 {
        day_clock.fraction -= 1.0;
    }

    window.title = format!("Day Clock: {:.2}", day_clock.fraction,);
}

fn update_lighting(day_clock: Res<DayClock>, lighting_settings: Res<LightingSettings>, mut lighting: ResMut<Lighting>) {
    lighting.set_time(day_clock.fraction, &lighting_settings);
}

fn toggle_self_occlusion(mut light: Single<&mut PointLight, With<AltarFlame>>) {
    light.self_occlusion = !light.self_occlusion;

    info!("Altar self-occlusion is {}", light.self_occlusion,);
}

fn toggle_gizmos(
    keys: Res<ButtonInput<KeyCode>>,
    active: Option<Res<LumenGizmos>>,
    mut saved: Local<LumenGizmos>,
    mut commands: Commands,
) {
    if keys.just_pressed(KeyCode::KeyG) {
        if let Some(settings) = active {
            *saved = *settings;
            commands.remove_resource::<LumenGizmos>();
        } else {
            commands.insert_resource(*saved);
        }
    } else if keys.just_pressed(KeyCode::KeyH) {
        let all_layers = LumenGizmos::all();

        if active.as_deref() == Some(&all_layers) {
            commands.insert_resource(LumenGizmos::default());
        } else {
            commands.insert_resource(all_layers);
        }
    }
}

fn toggle_flicker(mut commands: Commands, flame: Single<(Entity, Has<LightFlicker>), With<AltarFlame>>) {
    let (entity, enabled) = *flame;

    if enabled {
        commands.entity(entity).remove::<LightFlicker>();
    } else {
        commands.entity(entity).insert(ALTAR_FLICKER);
    }

    info!("Altar flicker is {}", !enabled);
}
