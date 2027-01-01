//! Compare indoor, outdoor and anchored lighting at a doorway.

use bevy::{camera::ScalingMode, prelude::*};
use bevy_lumen::{PointLight, prelude::*};

const ROOM_MIN: IVec2 = ivec2(0, -3);
const ROOM_MAX: IVec2 = ivec2(6, 3);
const LAMP_CELL: IVec2 = ivec2(4, 1);

/// Check whether a cell is inside the building.
/// The upper room bound is exclusive.
fn inside_room(position: IVec2) -> bool {
    position.cmpge(ROOM_MIN).all() && position.cmplt(ROOM_MAX).all()
}

/// Surround the room with a one-cell wall and leave a doorway on the west side.
fn is_wall(position: IVec2) -> bool {
    let in_doorway = position.x == ROOM_MIN.x - 1 && (-1..1).contains(&position.y);
    !inside_room(position) && !in_doorway && position.cmpge(ROOM_MIN - IVec2::ONE).all() && position.cmple(ROOM_MAX).all()
}

fn main() {
    let mut settings = LightingSettings::default();
    settings.ambient_light.day_indoor = vec3(0.10, 0.14, 0.22);
    settings.ambient_light.night_indoor = vec3(0.025, 0.035, 0.06);

    // Keep the lamp equally bright during the day and at night.
    settings.point_light.day_scale = 1.0;
    settings.point_light.night_scale = 1.0;

    App::new()
        .add_plugins(DefaultPlugins)
        .insert_resource(settings)
        .insert_resource(IlluminationGrid::new(ivec2(-10, -6), uvec2(20, 12)))
        .add_plugins(LumenPlugin)
        .add_systems(Startup, setup)
        .add_systems(Update, controls)
        .add_systems(FixedUpdate, commit.in_set(LumenFixedUpdateSet::Commit))
        .run();
}

fn setup(mut commands: Commands) {
    commands.spawn((
        Camera2d,
        Msaa::Off,
        LumenCamera::default(),
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical { viewport_height: 10.0 },
            ..OrthographicProjection::default_2d()
        }),
    ));

    commands.spawn(Sprite::from_color(Color::srgb(0.32, 0.38, 0.43), Vec2::splat(50.0)));

    for row in -5..5 {
        for column in -10..10 {
            let cell = ivec2(column, row);
            let cell_center = cell.as_vec2() + 0.5;

            if is_wall(cell) {
                commands.spawn((
                    Sprite::from_color(Color::srgb(0.26, 0.31, 0.39), Vec2::splat(0.98)),
                    Transform::from_translation(cell_center.extend(1.0)),
                    ShadowCaster::new(OccluderShape::Rect(Vec2::ONE), 2.0, ShadowMobility::Static),
                    ShadowReceiver::Top { height: 2.0 },
                ));
            } else {
                commands.spawn((
                    Sprite::from_color(Color::srgb(0.70, 0.75, 0.78), Vec2::splat(0.98)),
                    Transform::from_translation(cell_center.extend(0.1)),
                ));
            }
        }
    }

    // Match the roof footprint to the room interior.
    let roof_size = (ROOM_MAX - ROOM_MIN).as_vec2();
    let roof_center = ROOM_MIN.as_vec2() + roof_size * 0.5;

    commands.spawn((
        Roof::new(OccluderShape::Rect(roof_size)),
        Transform::from_translation(roof_center.extend(0.0)),
    ));

    // Compare two sprites spanning the same doorway.
    let doorway_strip = Sprite::from_color(Color::srgb(1.0, 0.60, 0.18), vec2(3.0, 0.50));

    // Each pixel samples the lighting at its position.
    commands.spawn((
        doorway_strip.clone(),
        Transform::from_xyz(0.0, 0.45, 1.0),
        ShadowReceiver::Surface,
    ));

    // The entire lower sprite samples the lighting at its anchor.
    commands.spawn((
        doorway_strip,
        Transform::from_xyz(0.0, -0.45, 1.0),
        ShadowReceiver::Anchored,
        LightAnchor(vec2(0.75, 0.0)),
    ));

    // The same lamp supplies the visual and gameplay lighting.
    commands.spawn((
        Sprite::from_color(Color::srgb(1.0, 0.84, 0.46), Vec2::splat(0.42)),
        Emissive::default(),
        PointLight {
            intensity: 0.0,
            ..PointLight::new(5.0, LinearRgba::rgb(1.0, 0.55, 0.20))
        },
        GridLight::follow_intensity(1),
        Transform::from_translation((LAMP_CELL.as_vec2() + 0.5).extend(2.0)),
    ));

    info!(
        "R roof, N day/night, Space lamp, \
         A anchor, S cast shadows"
    );
}

#[allow(clippy::needless_pass_by_value)]
fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    mut roof: Single<&mut Roof>,
    mut lamp: Single<&mut PointLight>,
    mut anchor: Single<&mut LightAnchor>,
    mut sky: ResMut<Lighting>,
    settings: Res<LightingSettings>,
) {
    // Cycle between full, zero and partial roof coverage.
    if keys.just_pressed(KeyCode::KeyR) {
        roof.coverage = if roof.coverage >= 1.0 { 0.0 } else { roof.coverage + 0.5 };
    }

    // Switch between noon and midnight.
    if keys.just_pressed(KeyCode::KeyN) {
        let day_fraction = if sky.directional_light.elevation > 0.0 { 0.0 } else { 0.5 };
        sky.set_time(day_fraction, &settings);
    }

    // Toggle the point light.
    // The emissive graphic remains illuminated.
    if keys.just_pressed(KeyCode::Space) {
        lamp.intensity = 3.0 - lamp.intensity;
    }

    // Move the anchor between the two sides of the doorway.
    if keys.just_pressed(KeyCode::KeyA) {
        anchor.0.x *= -1.0;
    }

    // Roof coverage remains active even when shadows are disabled.
    if keys.just_pressed(KeyCode::KeyS) {
        sky.static_shadows = !sky.static_shadows;
    }
}

#[allow(clippy::needless_pass_by_value)]
fn commit(roof: Single<Ref<Roof>>, sky: Res<Lighting>, mut grid: ResMut<IlluminationGrid>) {
    // Only the interior cells need a sky update when the roof changes.
    if roof.is_changed() {
        for row in ROOM_MIN.y..ROOM_MAX.y {
            for column in ROOM_MIN.x..ROOM_MAX.x {
                grid.mark_roof_dirty(ivec2(column, row));
            }
        }
    }

    grid.set_lighting(&sky, 2.0).unwrap();

    // The simulation considers a cell roofed when coverage reaches 50%.
    let stats = grid.flush(is_wall, |position| inside_room(position) && roof.coverage >= 0.5);

    if stats.sky_cells > 0 || stats.lights_updated > 0 {
        info!(
            "coverage={} lamp cell={:?} stats={stats:?}",
            roof.coverage,
            grid.sample(LAMP_CELL).unwrap(),
        );
    }
}
