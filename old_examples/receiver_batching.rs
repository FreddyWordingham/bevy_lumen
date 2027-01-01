//! Compare receiver draw calls for interleaved textures, grouped textures and a shared atlas.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

use bevy::{
    camera::ScalingMode,
    image::ImageSampler,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use bevy_lumen::{PointLight, prelude::*};

const CELL_COUNT: u16 = 32 * 16;
const LAYER_COLORS: [[u8; 4]; 4] = [
    [255, 112, 68, 220],
    [45, 192, 240, 190],
    [78, 238, 184, 175],
    [255, 212, 110, 160],
];

#[derive(Resource)]
struct Palette {
    individual_images: [Handle<Image>; 4],
    atlas_image: Handle<Image>,
    layout: Handle<TextureAtlasLayout>,
}

#[derive(Component)]
struct Tile {
    cell_index: u16,
    layer_index: u16,
}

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

fn palette_image(colors: &[[u8; 4]]) -> Image {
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

fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>, mut layouts: ResMut<Assets<TextureAtlasLayout>>) {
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

    commands.spawn(Sprite::from_color(Color::srgb(0.15, 0.2, 0.28), Vec2::splat(100.0)));

    // Build both texture arrangements from the same colours.
    let palette = Palette {
        individual_images: LAYER_COLORS.map(|color| images.add(palette_image(&[color]))),
        atlas_image: images.add(palette_image(&LAYER_COLORS)),
        layout: layouts.add(TextureAtlasLayout::from_grid(UVec2::ONE, 4, 1, None, None)),
    };

    for cell_index in 0..CELL_COUNT {
        let cell_center = vec2(f32::from(cell_index % 32) - 15.5, f32::from(cell_index / 32) - 7.5);

        // Each cell contains four overlapping translucent diamonds.
        for layer_index in 0..4_u16 {
            let angle = f32::from(layer_index) * FRAC_PI_2;
            let sprite_position = cell_center + Vec2::from_angle(angle) * 0.16;
            let draw_depth = f32::from(cell_index * 4 + layer_index).mul_add(0.01, 1.0);

            let mut tile_entity = commands.spawn((
                Tile { cell_index, layer_index },
                Sprite {
                    image: palette.individual_images[usize::from(layer_index)].clone(),
                    custom_size: Some(Vec2::splat(0.44)),
                    ..default()
                },
                Transform::from_translation(sprite_position.extend(draw_depth)).with_rotation(Quat::from_rotation_z(FRAC_PI_4)),
                ShadowReceiver::Anchored,
            ));

            // The final layer is self-illuminating.
            if layer_index == 3 {
                tile_entity.insert(Emissive { intensity: 0.55 });
            }
        }
    }

    commands.insert_resource(palette);

    for (lamp_x, lamp_y, color) in [
        (-10.0, 2.0, LinearRgba::rgb(1.0, 0.34, 0.08)),
        (0.0, -3.0, LinearRgba::rgb(0.18, 0.82, 1.0)),
        (10.0, 2.0, LinearRgba::rgb(0.68, 0.34, 1.0)),
    ] {
        commands.spawn((PointLight::new(10.0, color), Transform::from_xyz(lamp_x, lamp_y, 0.0)));
    }

    info!(
        "Interleaved. \
         Space cycles arrangements. \
         R reverses layers. \
         L toggles lamps."
    );
}

#[allow(clippy::needless_pass_by_value)]
fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    palette: Res<Palette>,
    mut sky: ResMut<Lighting>,
    mut arrangement: Local<usize>,
    mut reverse_layers: Local<bool>,
    mut tiles: Query<(&Tile, &mut Sprite, &mut Transform)>,
) {
    if keys.just_pressed(KeyCode::KeyL) {
        sky.point_light_scale = 1.0 - sky.point_light_scale;
    }

    if keys.just_pressed(KeyCode::Space) {
        *arrangement = (*arrangement + 1) % 3;
    } else if keys.just_pressed(KeyCode::KeyR) {
        *reverse_layers = !*reverse_layers;
    } else {
        return;
    }

    // Only update sprite order and texture handles when the arrangement changes.
    for (tile, mut sprite, mut transform) in &mut tiles {
        let layer_rank = if *reverse_layers {
            3 - tile.layer_index
        } else {
            tile.layer_index
        };

        // Cells do not overlap one another.
        // Preserve the layer order inside each cell.
        let draw_order = if *arrangement == 1 {
            layer_rank * CELL_COUNT + tile.cell_index
        } else {
            tile.cell_index * 4 + layer_rank
        };

        transform.translation.z = f32::from(draw_order).mul_add(0.01, 1.0);

        let texture_index = usize::from(tile.layer_index);
        if *arrangement == 2 {
            sprite.image = palette.atlas_image.clone();
            sprite.texture_atlas = Some(TextureAtlas {
                layout: palette.layout.clone(),
                index: texture_index,
            });
        } else {
            sprite.image = palette.individual_images[texture_index].clone();
            sprite.texture_atlas = None;
        }
    }

    let arrangement_name = ["Interleaved", "Grouped", "Atlas"][*arrangement];
    info!("{arrangement_name}, reversed = {}", *reverse_layers);
}
