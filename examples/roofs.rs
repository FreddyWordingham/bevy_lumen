use bevy::{camera::ScalingMode, prelude::*};
use bevy_lumen::{PointLight, prelude::*};

const MIN: IVec2 = ivec2(0, -3);
const MAX: IVec2 = ivec2(6, 3);

const LAMP: IVec2 = ivec2(4, 1);

/// Whether a cell is inside the building.
///
/// MAX is exclusive.
fn room(p: IVec2) -> bool {
    p.cmpge(MIN).all() && p.cmplt(MAX).all()
}

/// A one-cell wall around the room, with a doorway
/// on the western side.
fn wall(p: IVec2) -> bool {
    let doorway = p.x == MIN.x - 1 && (-1..1).contains(&p.y);

    !room(p) && !doorway && p.cmpge(MIN - IVec2::ONE).all() && p.cmple(MAX).all()
}

fn main() {
    let mut settings = LightingSettings::default();

    settings.ambient_light.day_indoor = vec3(0.10, 0.14, 0.22);

    settings.ambient_light.night_indoor = vec3(0.025, 0.035, 0.06);

    // Keep the lamp equally strong during the day
    // and at night for this demonstration.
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
    // ------------------------------------------------
    // Camera
    // ------------------------------------------------

    commands.spawn((
        Camera2d,
        Msaa::Off,
        LumenCamera::default(),
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical { viewport_height: 10.0 },

            ..OrthographicProjection::default_2d()
        }),
    ));

    // ------------------------------------------------
    // Background
    // ------------------------------------------------

    commands.spawn(Sprite::from_color(Color::srgb(0.32, 0.38, 0.43), Vec2::splat(50.0)));

    // ------------------------------------------------
    // Floor and walls
    // ------------------------------------------------

    for y in -5..5 {
        for x in -10..10 {
            let cell = ivec2(x, y);

            let centre = cell.as_vec2() + 0.5;

            if wall(cell) {
                commands.spawn((
                    Sprite::from_color(Color::srgb(0.26, 0.31, 0.39), Vec2::splat(0.98)),
                    Transform::from_translation(centre.extend(1.0)),
                    ShadowCaster::new(OccluderShape::Rect(Vec2::ONE), 2.0, ShadowMobility::Static),
                    ShadowReceiver::Top { height: 2.0 },
                ));
            } else {
                commands.spawn((
                    Sprite::from_color(Color::srgb(0.70, 0.75, 0.78), Vec2::splat(0.98)),
                    Transform::from_translation(centre.extend(0.1)),
                ));
            }
        }
    }

    // ------------------------------------------------
    // Roof
    // ------------------------------------------------

    let size = (MAX - MIN).as_vec2();

    let centre = MIN.as_vec2() + size * 0.5;

    commands.spawn((
        Roof::new(OccluderShape::Rect(size)),
        Transform::from_translation(centre.extend(0.0)),
    ));

    // ------------------------------------------------
    // Receivers crossing the doorway
    // ------------------------------------------------

    let strip = Sprite::from_color(Color::srgb(1.0, 0.60, 0.18), vec2(3.0, 0.50));

    // Each pixel samples the lighting at its position.
    commands.spawn((strip.clone(), Transform::from_xyz(0.0, 0.45, 1.0), ShadowReceiver::Surface));

    // The entire sprite samples the lighting
    // at its anchor.
    commands.spawn((
        strip,
        Transform::from_xyz(0.0, -0.45, 1.0),
        ShadowReceiver::Anchored,
        LightAnchor(vec2(0.75, 0.0)),
    ));

    // ------------------------------------------------
    // Lamp and emissive indicator
    // ------------------------------------------------

    commands.spawn((
        Sprite::from_color(Color::srgb(1.0, 0.84, 0.46), Vec2::splat(0.42)),
        Emissive::default(),
        PointLight {
            intensity: 0.0,

            ..PointLight::new(5.0, LinearRgba::rgb(1.0, 0.55, 0.20))
        },
        GridLight::follow_intensity(1),
        Transform::from_translation((LAMP.as_vec2() + 0.5).extend(2.0)),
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
    // Cycle between fully covered, open and
    // partially covered.
    if keys.just_pressed(KeyCode::KeyR) {
        roof.coverage = if roof.coverage >= 1.0 { 0.0 } else { roof.coverage + 0.5 };
    }

    // Switch between noon and midnight.
    if keys.just_pressed(KeyCode::KeyN) {
        let time = if sky.directional_light.elevation > 0.0 { 0.0 } else { 0.5 };

        sky.set_time(time, &settings);
    }

    // Toggle the point light.
    // The emissive graphic remains illuminated.
    if keys.just_pressed(KeyCode::Space) {
        lamp.intensity = 3.0 - lamp.intensity;
    }

    // Move the anchor between the two sides
    // of the doorway.
    if keys.just_pressed(KeyCode::KeyA) {
        anchor.0.x *= -1.0;
    }

    // Disable or enable cast shadows.
    // Roof coverage should remain active.
    if keys.just_pressed(KeyCode::KeyS) {
        sky.static_shadows = !sky.static_shadows;
    }
}

#[allow(clippy::needless_pass_by_value)]
fn commit(roof: Single<Ref<Roof>>, sky: Res<Lighting>, mut grid: ResMut<IlluminationGrid>) {
    // This example has one stationary room.
    //
    // When its roof changes, only the interior
    // cells need their sky lighting recalculated.
    if roof.is_changed() {
        for y in MIN.y..MAX.y {
            for x in MIN.x..MAX.x {
                grid.mark_roof_dirty(ivec2(x, y));
            }
        }
    }

    grid.set_lighting(&sky, 2.0).unwrap();

    // The simulation considers a cell roofed
    // when coverage reaches 50%.
    let stats = grid.flush(wall, |p| room(p) && roof.coverage >= 0.5);

    if stats.sky_cells > 0 || stats.lights_updated > 0 {
        info!(
            "coverage={} lamp cell={:?} stats={stats:?}",
            roof.coverage,
            grid.sample(LAMP).unwrap(),
        );
    }
}
