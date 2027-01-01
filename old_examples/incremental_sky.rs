//! Step through incremental sky updates, predictions and live door edits on a small gameplay grid.

use bevy::{camera::ScalingMode, prelude::*};
use bevy_lumen::prelude::*;

const GRID_SIZE: UVec2 = uvec2(32, 16);
const SKY_BUDGET: usize = 128;
const DOOR_CELL: IVec2 = ivec2(9, 7);
const LAMP_CELL: IVec2 = ivec2(7, 7);

#[derive(Component)]
struct Cell(IVec2);

#[derive(Component)]
struct Status;

fn is_wall(position: IVec2, door_closed: bool) -> bool {
    (position.x == 9 && (3..13).contains(&position.y) && (position != DOOR_CELL || door_closed))
        || (position.y == 3 && (9..16).contains(&position.x))
        || (position.x == 22 && (5..12).contains(&position.y))
        || (position.y == 11 && (22..28).contains(&position.x))
}

fn is_roofed(position: IVec2) -> bool {
    (23..28).contains(&position.x) && (6..11).contains(&position.y)
}

fn main() {
    let mut grid = IlluminationGrid::new(IVec2::ZERO, GRID_SIZE);
    grid.set_daylight(1.0, 0.18, 0.08, vec2(6.0, 2.0)).unwrap();

    // Initialise the map synchronously.
    grid.flush(|position| is_wall(position, false), is_roofed);

    App::new()
        .add_plugins(DefaultPlugins)
        .insert_resource(ClearColor(Color::srgb(0.035, 0.055, 0.09)))
        .insert_resource(grid)
        .add_plugins(LumenPlugin)
        .add_systems(Startup, setup)
        .add_systems(Update, controls)
        .run();
}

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
    for row in 0..16_i16 {
        for column in 0..32_i16 {
            commands.spawn((
                Cell(ivec2(i32::from(column), i32::from(row))),
                Sprite::from_color(Color::WHITE, Vec2::splat(30.0)),
                Transform::from_xyz((f32::from(column) - 15.5) * 32.0, (f32::from(row) - 7.5) * 32.0, 0.0),
            ));
        }
    }

    commands.spawn((
        Text2d::new("SPACE  Step sun      P  Predict      D  Door      L  Lamp      F  Finish"),
        TextFont::from_font_size(19.0),
        Transform::from_xyz(0.0, -291.0, 1.0),
    ));

    commands.spawn((
        Text2d::new(""),
        TextFont::from_font_size(22.0),
        Transform::from_xyz(0.0, 291.0, 1.0),
        Status,
    ));
}

#[allow(clippy::needless_pass_by_value)]
fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    mut grid: ResMut<IlluminationGrid>,
    mut door_closed: Local<bool>,
    mut lamp_powered: Local<bool>,
    mut cells: Query<(&Cell, &mut Sprite)>,
    mut status_text: Single<&mut Text2d, With<Status>>,
) {
    let pressed = |key| keys.just_pressed(key);

    if !status_text.0.is_empty()
        && ![KeyCode::Space, KeyCode::KeyP, KeyCode::KeyD, KeyCode::KeyL, KeyCode::KeyF]
            .into_iter()
            .any(pressed)
    {
        return;
    }

    if pressed(KeyCode::KeyD) {
        *door_closed = !*door_closed;
        grid.mark_cell_dirty(DOOR_CELL);
    }

    if pressed(KeyCode::KeyL) {
        *lamp_powered = !*lamp_powered;
        grid.set_light(1, LAMP_CELL, 7.0, if *lamp_powered { 1.0 } else { 0.0 })
            .unwrap();
    }

    // Reverse the horizontal component to preview sunlight from the other side.
    let mut next_sun_ray = grid.committed_sun_ray().as_vec2();
    next_sun_ray.x = -next_sun_ray.x;

    if pressed(KeyCode::Space) && !grid.sky_pending() {
        grid.set_daylight(1.0, 0.18, 0.08, next_sun_ray).unwrap();
    }

    // Finish the full sky update immediately or advance one step on demand.
    let is_solid = |position| is_wall(position, *door_closed);
    let grid_stats = if pressed(KeyCode::KeyF) {
        grid.flush(is_solid, is_roofed)
    } else {
        let budget = if pressed(KeyCode::Space) { SKY_BUDGET } else { 0 };
        grid.flush_budgeted(budget, is_solid, is_roofed)
    };

    // Precompute the next direction without changing the displayed lighting.
    let predicted_cells = if pressed(KeyCode::KeyP) {
        grid.prepare_sky(next_sun_ray, SKY_BUDGET, is_solid, is_roofed).unwrap()
    } else {
        0
    };

    let committed_ray = grid.committed_sun_ray();
    let sky_status = if grid.sky_pending() { "Building" } else { "Committed" };

    status_text.0 = format!(
        "{sky_status}    Sun ({}, {})    Sky work {}    Prediction {}",
        committed_ray.x, committed_ray.y, grid_stats.sky_cells, predicted_cells,
    );

    info!("{}", status_text.0);

    // Colour each cell using only the committed gameplay values.
    for (cell, mut sprite) in &mut cells {
        let position = cell.0;
        let sample = grid.sample(position).unwrap();
        let color = if is_solid(position) {
            vec3(0.31, 0.39, 0.49)
        } else if position == LAMP_CELL && *lamp_powered {
            vec3(1.0, 0.96, 0.66)
        } else {
            let ambient_tint = if sample.roofed {
                vec3(0.6, 0.45, 1.0)
            } else {
                vec3(0.44, 0.85, 0.77)
            };

            ambient_tint * sample.daylight.sqrt() + vec3(1.0, 0.53, 0.12) * sample.artificial
        };

        sprite.color = Color::srgb_from_array(color.min(Vec3::ONE).to_array());
    }
}
