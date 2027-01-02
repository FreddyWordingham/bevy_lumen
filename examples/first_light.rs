use bevy::{camera::ScalingMode, prelude::*};
use bevy_lumen::prelude::*;

mod shared;
use shared::CameraPlugin;

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, CameraPlugin, LumenPlugin))
        .init_resource::<DayClock>()
        .add_systems(Startup, (spawn_camera, spawn_terrain, spawn_block, spawn_lights))
        .add_systems(
            Update,
            (update_day_clock, update_lighting.run_if(resource_changed::<DayClock>)),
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

fn spawn_block(mut commands: Commands) {
    let footprint = Vec2::splat(2.0);
    let top_height = 2.0;

    commands.spawn((
        Sprite::from_color(Color::srgb(0.94, 0.46, 0.19), footprint),
        Transform::from_xyz(0.0, 0.0, 1.0),
        ShadowCaster {
            shape: OccluderShape::Rect(footprint),
            top_height,
            mobility: ShadowMobility::Static,
            ..default()
        },
        ShadowReceiver::Top { height: top_height },
    ));
}

fn spawn_lights(mut commands: Commands) {
    let colour = LinearRgba::rgb(1.0, 0.55, 0.22);
    commands.spawn((
        Sprite::from_color(Color::srgb(1.0, 0.85, 0.45), Vec2::splat(0.25)),
        PointLight::new(7.0, colour),
        Transform::from_xyz(-2.5, 1.5, 2.0),
    ));
}

fn update_day_clock(time: Res<Time>, mut day_clock: ResMut<DayClock>, mut window: Single<&mut Window>) {
    day_clock.fraction += time.delta_secs() / 60.0; // Example: 1 minute per second
    if day_clock.fraction > 1.0 {
        day_clock.fraction -= 1.0;
    }

    window.title = format!("Day Clock: {:.2}", day_clock.fraction);
}

fn update_lighting(day_clock: Res<DayClock>, lighting_settings: Res<LightingSettings>, mut lighting: ResMut<Lighting>) {
    lighting.set_time(day_clock.fraction, &lighting_settings);
}
