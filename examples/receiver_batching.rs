use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

use bevy::{
    camera::ScalingMode,
    image::ImageSampler,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use bevy_lumen::{PointLight, prelude::*};

// ----------------------------------------------------
// Configuration
// ----------------------------------------------------

const CELLS: u16 = 32 * 16;

const COLORS: [[u8; 4]; 4] = [
    [255, 112, 68, 220],
    [45, 192, 240, 190],
    [78, 238, 184, 175],
    [255, 212, 110, 160],
];

// ----------------------------------------------------
// Resources
// ----------------------------------------------------

#[derive(Resource)]
struct Palette {
    separate: [Handle<Image>; 4],

    sheet: Handle<Image>,

    layout: Handle<TextureAtlasLayout>,
}

// ----------------------------------------------------
// Components
// ----------------------------------------------------

#[derive(Component)]
struct Tile {
    cell: u16,

    layer: u16,
}

// ----------------------------------------------------
// Application
// ----------------------------------------------------

fn main() {
    let mut sky = Lighting::at_time(0.0, &LightingSettings::default());

    sky.outdoor_ambient = vec3(0.12, 0.16, 0.24);

    sky.point_light_scale = 1.0;

    App::new()
        .add_plugins(DefaultPlugins)
        .insert_resource(sky)
        .add_plugins(LumenPlugin)
        .add_systems(Startup, setup)
        .add_systems(Update, controls)
        .run();
}

// ----------------------------------------------------
// Texture generation
// ----------------------------------------------------

fn image(colors: &[[u8; 4]]) -> Image {
    let mut image = Image::new(
        Extent3d {
            width: u32::try_from(colors.len()).unwrap(),

            height: 1,

            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        colors.concat(),
        TextureFormat::Rgba8UnormSrgb,
        default(),
    );

    image.sampler = ImageSampler::nearest();

    image
}

// ----------------------------------------------------
// Scene creation
// ----------------------------------------------------

fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>, mut layouts: ResMut<Assets<TextureAtlasLayout>>) {
    // ------------------------------------------------
    // Camera
    // ------------------------------------------------

    commands.spawn((
        Camera2d,
        Msaa::Off,
        LumenCamera::default(),
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::AutoMin {
                min_width: 34.0,

                min_height: 18.0,
            },

            ..OrthographicProjection::default_2d()
        }),
    ));

    // ------------------------------------------------
    // Background
    // ------------------------------------------------

    commands.spawn(Sprite::from_color(Color::srgb(0.15, 0.2, 0.28), Vec2::splat(100.0)));

    // ------------------------------------------------
    // Textures
    // ------------------------------------------------

    let palette = Palette {
        // Four individual single-pixel images.
        separate: COLORS.map(|color| images.add(image(&[color]))),

        // A single image containing all four colours.
        sheet: images.add(image(&COLORS)),

        // Four columns, one row.
        layout: layouts.add(TextureAtlasLayout::from_grid(UVec2::ONE, 4, 1, None, None)),
    };

    // ------------------------------------------------
    // Receiver grid
    // ------------------------------------------------

    for cell in 0..CELLS {
        let centre = vec2(f32::from(cell % 32) - 15.5, f32::from(cell / 32) - 7.5);

        // Each cell contains four overlapping
        // translucent diamond-shaped sprites.
        for layer in 0..4_u16 {
            let angle = f32::from(layer) * FRAC_PI_2;

            let pos = centre + Vec2::from_angle(angle) * 0.16;

            let z = f32::from(cell * 4 + layer).mul_add(0.01, 1.0);

            let mut entity = commands.spawn((
                Tile { cell, layer },
                Sprite {
                    image: palette.separate[usize::from(layer)].clone(),

                    custom_size: Some(Vec2::splat(0.44)),

                    ..default()
                },
                Transform::from_translation(pos.extend(z)).with_rotation(Quat::from_rotation_z(FRAC_PI_4)),
                ShadowReceiver::Anchored,
            ));

            // The final layer is self-illuminating.
            if layer == 3 {
                entity.insert(Emissive { intensity: 0.55 });
            }
        }
    }

    commands.insert_resource(palette);

    // ------------------------------------------------
    // Point lights
    // ------------------------------------------------

    for (x, y, color) in [
        (-10.0, 2.0, LinearRgba::rgb(1.0, 0.34, 0.08)),
        (0.0, -3.0, LinearRgba::rgb(0.18, 0.82, 1.0)),
        (10.0, 2.0, LinearRgba::rgb(0.68, 0.34, 1.0)),
    ] {
        commands.spawn((PointLight::new(10.0, color), Transform::from_xyz(x, y, 0.0)));
    }

    info!(
        "Interleaved. \
         Space cycles arrangements. \
         R reverses layers. \
         L toggles lamps."
    );
}

// ----------------------------------------------------
// Controls
// ----------------------------------------------------

#[allow(clippy::needless_pass_by_value)]
fn controls(
    keys: Res<ButtonInput<KeyCode>>,

    palette: Res<Palette>,

    mut sky: ResMut<Lighting>,

    mut mode: Local<usize>,

    mut reverse: Local<bool>,

    mut tiles: Query<(&Tile, &mut Sprite, &mut Transform)>,
) {
    // ------------------------------------------------
    // Toggle point lights
    // ------------------------------------------------

    if keys.just_pressed(KeyCode::KeyL) {
        sky.point_light_scale = 1.0 - sky.point_light_scale;
    }

    // ------------------------------------------------
    // Change arrangement
    // ------------------------------------------------

    if keys.just_pressed(KeyCode::Space) {
        *mode = (*mode + 1) % 3;
    } else if keys.just_pressed(KeyCode::KeyR) {
        *reverse = !*reverse;
    } else {
        return;
    }

    // ------------------------------------------------
    // Update sprite ordering and textures
    // ------------------------------------------------

    for (tile, mut sprite, mut transform) in &mut tiles {
        let rank = if *reverse { 3 - tile.layer } else { tile.layer };

        // Cells do not overlap one another.
        // Preserve the layer order inside each cell.
        let order = if *mode == 1 {
            rank * CELLS + tile.cell
        } else {
            tile.cell * 4 + rank
        };

        transform.translation.z = f32::from(order).mul_add(0.01, 1.0);

        let index = usize::from(tile.layer);

        // --------------------------------------------
        // Shared sprite atlas
        // --------------------------------------------

        if *mode == 2 {
            sprite.image = palette.sheet.clone();

            sprite.texture_atlas = Some(TextureAtlas {
                layout: palette.layout.clone(),

                index,
            });
        } else {
            // ----------------------------------------
            // Separate textures
            // ----------------------------------------

            sprite.image = palette.separate[index].clone();

            sprite.texture_atlas = None;
        }
    }

    // ------------------------------------------------
    // Report the current arrangement
    // ------------------------------------------------

    let name = ["Interleaved", "Grouped", "Atlas"][*mode];

    info!("{name}, reversed = {}", *reverse,);
}
