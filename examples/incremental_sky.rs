use bevy::{camera::ScalingMode, prelude::*};
use bevy_lumen::prelude::*;

// ----------------------------------------------------
// Configuration
// ----------------------------------------------------

const SIZE: UVec2 = uvec2(32, 16);

const BUDGET: usize = 128;

const DOOR: IVec2 = ivec2(9, 7);

const LAMP: IVec2 = ivec2(7, 7);

// ----------------------------------------------------
// Components
// ----------------------------------------------------

#[derive(Component)]
struct Cell(IVec2);

#[derive(Component)]
struct Status;

// ----------------------------------------------------
// Map geometry
// ----------------------------------------------------

fn solid(p: IVec2, closed: bool) -> bool {
    (p.x == 9 && (3..13).contains(&p.y) && (p != DOOR || closed))
        || (p.y == 3 && (9..16).contains(&p.x))
        || (p.x == 22 && (5..12).contains(&p.y))
        || (p.y == 11 && (22..28).contains(&p.x))
}

fn roof(p: IVec2) -> bool {
    (23..28).contains(&p.x) && (6..11).contains(&p.y)
}

// ----------------------------------------------------
// Application
// ----------------------------------------------------

fn main() {
    let mut grid = IlluminationGrid::new(IVec2::ZERO, SIZE);

    grid.set_daylight(1.0, 0.18, 0.08, vec2(6.0, 2.0)).unwrap();

    // Initialise the map synchronously.
    grid.flush(|p| solid(p, false), roof);

    App::new()
        .add_plugins(DefaultPlugins)
        .insert_resource(ClearColor(Color::srgb(0.035, 0.055, 0.09)))
        .insert_resource(grid)
        .add_plugins(LumenPlugin)
        .add_systems(Startup, setup)
        .add_systems(Update, controls)
        .run();
}

// ----------------------------------------------------
// Scene creation
// ----------------------------------------------------

fn setup(mut commands: Commands) {
    // Display the CPU samples directly.
    // A LumenCamera would light these colours again.
    commands.spawn((
        Camera2d,
        Msaa::Off,
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::AutoMin {
                min_width: 1100.0,
                min_height: 660.0,
            },
            ..OrthographicProjection::default_2d()
        }),
    ));

    // Generate one sprite per gameplay cell.
    for y in 0..16_i16 {
        for x in 0..32_i16 {
            commands.spawn((
                Cell(ivec2(i32::from(x), i32::from(y))),
                Sprite::from_color(Color::WHITE, Vec2::splat(30.0)),
                Transform::from_xyz((f32::from(x) - 15.5) * 32.0, (f32::from(y) - 7.5) * 32.0, 0.0),
            ));
        }
    }

    // Instructions.
    commands.spawn((
        Text2d::new("SPACE  Step sun      P  Predict      D  Door      L  Lamp      F  Finish"),
        TextFont::from_font_size(19.0),
        Transform::from_xyz(0.0, -291.0, 1.0),
    ));

    // Current exposure state.
    commands.spawn((
        Text2d::new(""),
        TextFont::from_font_size(22.0),
        Transform::from_xyz(0.0, 291.0, 1.0),
        Status,
    ));
}

// ----------------------------------------------------
// Controls and visualisation
// ----------------------------------------------------

#[allow(clippy::needless_pass_by_value)]
fn controls(
    keys: Res<ButtonInput<KeyCode>>,

    mut grid: ResMut<IlluminationGrid>,

    mut closed: Local<bool>,
    mut powered: Local<bool>,

    mut cells: Query<(&Cell, &mut Sprite)>,

    mut label: Single<&mut Text2d, With<Status>>,
) {
    let pressed = |k| keys.just_pressed(k);

    if !label.0.is_empty()
        && ![KeyCode::Space, KeyCode::KeyP, KeyCode::KeyD, KeyCode::KeyL, KeyCode::KeyF]
            .into_iter()
            .any(pressed)
    {
        return;
    }

    // ------------------------------------------------
    // Door
    // ------------------------------------------------

    if pressed(KeyCode::KeyD) {
        *closed = !*closed;

        grid.mark_cell_dirty(DOOR);
    }

    // ------------------------------------------------
    // Lamp
    // ------------------------------------------------

    if pressed(KeyCode::KeyL) {
        *powered = !*powered;

        grid.set_light(1, LAMP, 7.0, if *powered { 1.0 } else { 0.0 }).unwrap();
    }

    // ------------------------------------------------
    // Sun direction
    // ------------------------------------------------

    let mut next = grid.committed_sun_ray().as_vec2();

    next.x = -next.x;

    if pressed(KeyCode::Space) && !grid.sky_pending() {
        grid.set_daylight(1.0, 0.18, 0.08, next).unwrap();
    }

    // ------------------------------------------------
    // Commit
    // ------------------------------------------------

    let wall = |p| solid(p, *closed);

    let stats = if pressed(KeyCode::KeyF) {
        grid.flush(wall, roof)
    } else {
        let budget = if pressed(KeyCode::Space) { BUDGET } else { 0 };

        grid.flush_budgeted(budget, wall, roof)
    };

    // ------------------------------------------------
    // Prediction
    // ------------------------------------------------

    let prepared = if pressed(KeyCode::KeyP) {
        grid.prepare_sky(next, BUDGET, wall, roof).unwrap()
    } else {
        0
    };

    // ------------------------------------------------
    // Diagnostics
    // ------------------------------------------------

    let ray = grid.committed_sun_ray();

    let phase = if grid.sky_pending() { "Building" } else { "Committed" };

    label.0 = format!(
        "{phase}    Sun ({}, {})    Sky work {}    Prediction {}",
        ray.x, ray.y, stats.sky_cells, prepared,
    );

    info!("{}", label.0);

    // ------------------------------------------------
    // Display actual gameplay samples
    // ------------------------------------------------

    for (cell, mut sprite) in &mut cells {
        let p = cell.0;

        let light = grid.sample(p).unwrap();

        let color = if wall(p) {
            // Walls.
            vec3(0.31, 0.39, 0.49)
        } else if p == LAMP && *powered {
            // Lamp source.
            vec3(1.0, 0.96, 0.66)
        } else {
            let base = if light.roofed {
                // Indoor cells.
                vec3(0.6, 0.45, 1.0)
            } else {
                // Outdoor cells.
                vec3(0.44, 0.85, 0.77)
            };

            base * light.daylight.sqrt() + vec3(1.0, 0.53, 0.12) * light.artificial
        };

        sprite.color = Color::srgb_from_array(color.min(Vec3::ONE).to_array());
    }
}
