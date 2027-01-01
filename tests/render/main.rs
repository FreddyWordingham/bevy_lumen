//! Run the GPU integration tests with `cargo test --features visualizer --test render -- --ignored`.
//! These tests render to memory and require an adapter that supports sprite corrections.

#![cfg(all(feature = "visualizer", not(target_arch = "wasm32")))]

mod scene;

use std::f32::consts::FRAC_PI_4;

use bevy::{
    camera::{RenderTarget, visibility::RenderLayers},
    prelude::*,
    render::render_resource::TextureFormat,
    sprite::SpriteAlphaMode,
};
use bevy_lumen::{DirectionalLight, PointLight, prelude::*};
use scene::{Scene, expect_grey, expect_rgb};

#[test]
#[ignore = "requires a graphics adapter"]
fn directional_shadows_respect_ownership_and_emission() {
    let mut scene = Scene::new();
    scene.world().resource_mut::<Lighting>().directional_light = DirectionalLight {
        azimuth: 0.0,
        elevation: FRAC_PI_4,
        radiance: Vec3::splat(0.5),
    };

    let caster = scene.wall(8.0);
    let sprite = scene.sprite(ShadowReceiver::Surface);
    let image = scene.capture();
    expect_grey(&image, 64, 0.05);
    expect_grey(&image, 96, 0.55);

    // The sprite ignores its own caster while the adjacent ground still receives the shadow.
    scene.world().entity_mut(sprite).insert(ShadowOwner(caster));
    let image = scene.capture();
    expect_grey(&image, 64, 0.55);
    expect_grey(&image, 56, 0.05);

    // A second wall still blocks sunlight on the sprite.
    scene.wall(12.0);
    expect_grey(&scene.capture(), 64, 0.05);

    scene.world().entity_mut(sprite).insert(Emissive { intensity: 0.8 });
    expect_grey(&scene.capture(), 64, 0.8);
    scene.world().entity_mut(sprite).remove::<Emissive>();
    expect_grey(&scene.capture(), 64, 0.05);

    scene.world().entity_mut(sprite).insert(ShadowReceiver::NoShadows);
    expect_grey(&scene.capture(), 64, 0.55);
}

#[test]
#[ignore = "requires a graphics adapter"]
fn roofs_mix_ambient_and_direct_light_but_leave_lamps_alone() {
    let mut scene = Scene::new();
    scene.world().resource_mut::<Lighting>().directional_light = DirectionalLight {
        azimuth: 0.0,
        elevation: FRAC_PI_4,
        radiance: Vec3::splat(0.5),
    };

    for (width, coverage) in [(80.0, 0.5), (24.0, 1.0)] {
        scene
            .world()
            .spawn(Roof::new(OccluderShape::Rect(vec2(width, 20.0))).with_coverage(coverage));
    }

    let image = scene.capture();
    expect_grey(&image, 64, 0.15);
    expect_grey(&image, 96, 0.35);
    expect_grey(&image, 112, 0.55);
    let stats = scene.stats();
    assert_eq!((stats.visible_roofs, stats.roof_triangles), (2, 4));

    let lamp = scene.lamp(0.5, 24.0);
    scene.world().get_mut::<PointLight>(lamp).unwrap().intensity = 0.5;
    scene.world().resource_mut::<Lighting>().static_shadows = false;
    expect_grey(&scene.capture(), 64, 0.65);
}

#[test]
#[ignore = "requires a graphics adapter"]
fn partial_atlas_redraw_erases_the_old_shadow_and_preserves_the_neighbour() {
    let mut scene = Scene::new();
    let left_lamp = scene.lamp(-32.0, 26.0);
    let left_door = scene.wall(-24.0);
    scene.lamp(32.0, 26.0);
    scene.wall(24.0);

    let stats = scene.stats();
    assert_eq!((stats.shadowed_lights, stats.atlas_tiles_redrawn), (2, 2));
    assert!(stats.atlas_triangles > 0);
    let image = scene.capture();
    expect_grey(&image, 44, 0.05);
    expect_grey(&image, 84, 0.05);

    scene.world().get_mut::<PointLight>(left_lamp).unwrap().intensity = 0.75;
    let stats = scene.stats();
    assert_eq!((stats.shadow_projections, stats.atlas_tiles_reused), (0, 2));

    scene.world().get_mut::<ShadowCaster>(left_door).unwrap().opacity = 0.5;
    let stats = scene.stats();
    assert_eq!(
        (stats.shadow_projections, stats.atlas_tiles_redrawn, stats.atlas_tiles_reused),
        (0, 1, 1)
    );
    expect_grey(&scene.capture(), 44, 0.18);

    scene.world().get_mut::<Transform>(left_door).unwrap().translation.x = -40.0;
    let stats = scene.stats();
    assert_eq!(
        (stats.shadow_projections, stats.atlas_tiles_redrawn, stats.atlas_tiles_reused),
        (1, 1, 1)
    );
    let image = scene.capture();
    expect_grey(&image, 44, 0.31);
    expect_grey(&image, 19, 0.18);
    expect_grey(&image, 84, 0.05);

    scene.world().resource_mut::<Lighting>().dynamic_shadows = false;
    assert_eq!(scene.stats().shadowed_lights, 0);
    expect_grey(&scene.capture(), 19, 0.31);
}

#[test]
#[ignore = "requires a graphics adapter"]
fn small_changes_in_pixel_density_do_not_reallocate_shadow_tiles() {
    let mut scene = Scene::new();
    scene.lamp(0.0, 32.0);
    scene.wall(8.0);
    let camera = scene.camera;

    // The lamp covers a diameter of 64 pixels.
    // Small changes near a tile boundary should preserve the current tile size.
    for (texels_per_pixel, expects_128_tile, expected_redraws) in [
        (1.0, false, 1),
        (1.05, false, 0),
        (1.2, true, 1),
        (0.95, true, 0),
        (0.8, false, 1),
    ] {
        scene.world().get_mut::<ShadowAtlasSettings>(camera).unwrap().texels_per_pixel = texels_per_pixel;
        let stats = scene.stats();
        assert_eq!(
            stats.atlas_tiles_by_size[usize::from(expects_128_tile)],
            1,
            "density {texels_per_pixel}"
        );
        assert_eq!(stats.atlas_tiles_redrawn, expected_redraws);
        assert_eq!(stats.atlas_tiles_reused, 1 - expected_redraws);
    }

    scene.world().get_mut::<ShadowAtlasSettings>(camera).unwrap().atlas_size = 128;
    let stats = scene.stats();
    assert_eq!(
        (stats.atlas_capacity, stats.atlas_tiles_redrawn, stats.shadow_projections),
        (4, 1, 0)
    );

    scene.world().get_mut::<ShadowAtlasSettings>(camera).unwrap().atlas_size = 96;
    assert_eq!(scene.stats().atlas_size, ShadowAtlasSettings::default().atlas_size);
}

#[test]
#[ignore = "requires a graphics adapter"]
fn priority_and_overflow_affect_both_ground_and_receivers() {
    let mut scene = Scene::new();
    let camera = scene.camera;
    scene.world().get_mut::<ShadowAtlasSettings>(camera).unwrap().atlas_size = 64;

    let left_lamp = scene.lamp(-32.0, 26.0);
    scene.wall(-24.0);
    let right_lamp = scene.lamp(32.0, 26.0);
    scene.wall(24.0);
    scene.world().entity_mut(left_lamp).insert(ShadowPriority(1));
    let sprite = scene.sprite(ShadowReceiver::Surface);
    scene.world().get_mut::<Transform>(sprite).unwrap().translation.x = 32.0;

    let stats = scene.stats();
    assert_eq!(
        (
            stats.visible_lights,
            stats.shadowed_lights,
            stats.dropped_lights,
            stats.rendered_lights()
        ),
        (2, 1, 1, 1)
    );
    let image = scene.capture();
    expect_grey(&image, 32, 1.0);
    expect_grey(&image, 96, 0.05);
    expect_grey(&image, 101, 0.05);

    scene.world().get_mut::<ShadowAtlasSettings>(camera).unwrap().overflow = ShadowAtlasOverflow::DisableShadows;
    let stats = scene.stats();
    assert_eq!(
        (stats.dropped_lights, stats.fallback_lights, stats.rendered_lights()),
        (0, 1, 2)
    );
    let image = scene.capture();
    expect_grey(&image, 96, 1.0);

    // The fallback lamp also reaches the ground behind the right wall.
    expect_grey(&image, 84, 0.43);
    assert!(scene.world().get::<PointLight>(right_lamp).unwrap().shadows);

    scene.world().entity_mut(right_lamp).insert(ShadowPriority(2));
    let image = scene.capture();
    expect_grey(&image, 44, 0.39);
    expect_grey(&image, 84, 0.05);
}

#[test]
#[ignore = "requires a graphics adapter"]
fn offscreen_anchor_works_with_both_small_and_indexed_light_sets() {
    let mut scene = Scene::new();
    let anchored_sprite = scene.sprite(ShadowReceiver::Anchored);
    scene.world().entity_mut(anchored_sprite).insert(LightAnchor(vec2(80.0, 0.0)));
    let offscreen_lamp = scene.lamp(80.0, 10.0);

    let stats = scene.stats();
    assert_eq!((stats.visible_lights, stats.anchor_only_lights), (0, 1));
    expect_grey(&scene.capture(), 64, 1.0);

    // Activate the spatial index with enough receivers and several groups of 64 lamps.
    // None of the extra lamps reaches the anchor.
    for lamp_index in 0..130_u16 {
        scene.lamp(f32::from(lamp_index % 32) - 54.0, 2.0);
    }
    for receiver_index in 0..32_u16 {
        let extra_receiver = scene.sprite(ShadowReceiver::Surface);
        scene.world().get_mut::<Transform>(extra_receiver).unwrap().translation =
            vec3(f32::from(receiver_index) - 48.0, 16.0, 0.0);
    }

    let stats = scene.stats();
    assert_eq!((stats.visible_lights, stats.anchor_only_lights), (130, 1));
    assert_eq!(
        (stats.drawn_receivers, stats.receiver_batches, stats.receiver_bind_groups),
        (33, 1, 1)
    );
    let image = scene.capture();
    expect_grey(&image, 64, 1.0);
    expect_grey(&image, 72, 0.05);

    // The visible sprite is outside this roof, but its light anchor is indoors.
    scene.world().spawn((
        Roof::new(OccluderShape::Rect(Vec2::splat(6.0))),
        Transform::from_xyz(80.0, 0.0, 0.0),
    ));
    scene.world().get_mut::<PointLight>(offscreen_lamp).unwrap().intensity = 0.5;
    expect_grey(&scene.capture(), 64, 0.65);

    scene.world().entity_mut(anchored_sprite).remove::<LightAnchor>();
    assert_eq!(scene.stats().anchor_only_lights, 0);
    expect_grey(&scene.capture(), 64, 0.05);
}

#[test]
#[ignore = "requires a graphics adapter"]
fn a_top_face_rejects_a_lower_lamp_while_a_two_sided_surface_accepts_it() {
    let mut scene = Scene::new();
    scene.lamp(0.0, 20.0);
    let sprite = scene.sprite(ShadowReceiver::Top { height: 5.0 });
    expect_grey(&scene.capture(), 64, 0.05);

    scene
        .world()
        .entity_mut(sprite)
        .insert(ShadowReceiver::Elevated { height: 5.0 });
    expect_grey(&scene.capture(), 64, 1.0);
}

#[test]
#[ignore = "requires a graphics adapter"]
fn reports_are_per_camera_and_expire_when_a_view_stops_rendering() {
    let mut scene = Scene::new();
    let main_camera = scene.camera;
    scene.lamp(0.0, 12.0);

    let second_target = scene.world().resource_mut::<Assets<Image>>().add(Image::new_target_texture(
        64,
        64,
        TextureFormat::Rgba8UnormSrgb,
        None,
    ));
    let second_camera = scene
        .world()
        .spawn((
            Camera2d,
            LumenCamera::default(),
            RenderTarget::Image(second_target.into()),
            Transform::from_xyz(120.0, 0.0, 0.0),
        ))
        .id();

    let stats = scene.report();
    assert_eq!(stats.iter().count(), 2);
    assert_eq!(stats.get(main_camera).unwrap().visible_lights, 1);
    assert_eq!(stats.get(second_camera).unwrap().visible_lights, 0);

    scene.world().despawn(second_camera);
    scene.frame();
    assert!(scene.world().resource::<LightingStats>().get(second_camera).is_some());
    scene.frame();
    assert!(scene.world().resource::<LightingStats>().get(second_camera).is_none());

    scene.world().resource_mut::<Lighting>().enabled = false;
    assert_eq!(scene.report().iter().count(), 0);

    scene.world().resource_mut::<Lighting>().enabled = true;
    assert!(scene.report().get(main_camera).is_some());

    scene.world().entity_mut(main_camera).remove::<LumenCamera>();
    assert!(scene.report().get(main_camera).is_none());
}

#[test]
#[ignore = "requires a graphics adapter"]
fn mask_mode_shows_only_directional_opacity() {
    let mut scene = Scene::new();
    let camera = scene.camera;
    scene.world().get_mut::<LumenCamera>(camera).unwrap().show_mask = true;
    scene.world().resource_mut::<Lighting>().directional_light = DirectionalLight {
        azimuth: 0.0,
        elevation: FRAC_PI_4,
        radiance: Vec3::ONE,
    };

    let wall = scene.wall(8.0);
    scene.world().get_mut::<ShadowCaster>(wall).unwrap().opacity = 0.6;
    scene.lamp(32.0, 18.0);
    scene.sprite(ShadowReceiver::NoShadows);
    scene.world().spawn(Roof::new(OccluderShape::Circle(40.0)));

    let image = scene.capture();
    expect_grey(&image, 64, 0.6);
    expect_grey(&image, 96, 0.0);
    let stats = scene.stats();
    assert!(stats.directional_triangles > 0);
    assert_eq!((stats.visible_lights, stats.visible_roofs, stats.drawn_receivers), (0, 0, 0));
}

#[test]
#[ignore = "requires a graphics adapter"]
fn emissive_corrections_preserve_tint_and_alpha_coverage() {
    let mut scene = Scene::new();
    let sprite = scene.sprite(ShadowReceiver::Surface);
    scene.world().entity_mut(sprite).insert(Emissive::default());
    scene.world().get_mut::<Sprite>(sprite).unwrap().color = Color::linear_rgba(0.25, 0.5, 1.0, 0.5);

    // The sprite and the lit white background each contribute half the final colour.
    expect_rgb(&scene.capture(), 64, vec3(0.15, 0.275, 0.525));

    scene.world().get_mut::<Sprite>(sprite).unwrap().alpha_mode = SpriteAlphaMode::Mask(0.75);
    expect_grey(&scene.capture(), 64, 0.05);

    scene.world().get_mut::<Sprite>(sprite).unwrap().alpha_mode = SpriteAlphaMode::Opaque;
    expect_rgb(&scene.capture(), 64, vec3(0.25, 0.5, 1.0));

    for intensity in [-1.0, f32::NAN, f32::INFINITY] {
        scene.world().entity_mut(sprite).insert(Emissive { intensity });
        expect_grey(&scene.capture(), 64, 0.0);
    }
}

#[test]
#[ignore = "requires a graphics adapter"]
fn receiver_batches_preserve_z_order_and_reuse_image_bindings() {
    let mut scene = Scene::new();
    let middle_image = scene.world().resource_mut::<Assets<Image>>().add(Image::default());
    let mut sprite_entities = Vec::new();
    for layer_index in 0..3_u16 {
        let sprite_entity = scene.sprite(ShadowReceiver::Surface);
        let layer_depth = f32::from(layer_index);
        scene.world().entity_mut(sprite_entity).insert((
            Transform::from_xyz(0.0, 0.0, layer_depth),
            Emissive {
                intensity: (layer_depth + 1.0) / 4.0,
            },
        ));
        sprite_entities.push(sprite_entity);
    }
    scene.world().get_mut::<Sprite>(sprite_entities[1]).unwrap().image = middle_image;

    // In Z order the image handles are A, B, A.
    // Combining both A runs would put the wrong sprite on top.
    let stats = scene.stats();
    assert_eq!(
        (stats.drawn_receivers, stats.receiver_batches, stats.receiver_bind_groups),
        (3, 3, 2)
    );
    expect_grey(&scene.capture(), 64, 0.75);

    scene.world().entity_mut(sprite_entities[2]).insert(Visibility::Hidden);
    expect_grey(&scene.capture(), 64, 0.5);

    scene.world().entity_mut(sprite_entities[1]).insert(RenderLayers::layer(1));
    let stats = scene.stats();
    assert_eq!(
        (stats.visible_receivers, stats.drawn_receivers, stats.receiver_batches),
        (1, 1, 1)
    );
    expect_grey(&scene.capture(), 64, 0.25);
}

#[test]
#[ignore = "requires a graphics adapter"]
fn point_receivers_skip_their_own_wall_and_still_see_a_foreign_wall() {
    let mut scene = Scene::new();
    scene.lamp(16.0, 48.0);
    let wall = scene.wall(8.0);
    let sprite = scene.sprite(ShadowReceiver::Surface);
    expect_grey(&scene.capture(), 64, 0.05);

    scene.world().entity_mut(sprite).insert(ShadowOwner(wall));
    let image = scene.capture();
    expect_grey(&image, 64, 0.65);
    expect_grey(&image, 56, 0.05);

    scene.wall(12.0);
    expect_grey(&scene.capture(), 64, 0.05);
}

#[test]
#[ignore = "requires a graphics adapter"]
fn only_visible_lamps_with_valid_radiance_contribute_to_linear_rgb() {
    let mut scene = Scene::new();
    scene.world().resource_mut::<Lighting>().point_light_scale = 0.5;

    // Place both sources exactly at the centre of pixel (64, 32).
    let lamp_transform = Transform::from_xyz(0.5, -0.5, 0.0);
    for color in [LinearRgba::new(0.25, 0.0, 0.1, 0.0), LinearRgba::rgb(0.0, 0.5, 0.1)] {
        let mut lamp = PointLight::new(16.0, color);
        lamp.intensity = 2.0;
        scene.world().spawn((lamp, lamp_transform));
    }

    // Exclude the lamp beyond the right edge and lamps with invalid radii or intensities.
    scene.lamp(96.0, 16.0);
    scene.lamp(0.0, PointLight::MAX_RADIUS + 1.0);
    scene.lamp(0.0, f32::NAN);
    for intensity in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        scene.world().spawn((PointLight { intensity, ..default() }, lamp_transform));
    }

    let stats = scene.stats();
    assert_eq!((stats.rendered_lights(), stats.shadowed_lights), (2, 0));
    let image = scene.capture();
    expect_rgb(&image, 64, vec3(0.30, 0.55, 0.25));

    // Only ambient light reaches the exact edge of the disk.
    expect_grey(&image, 80, 0.05);

    scene.world().resource_mut::<Lighting>().point_light_scale = 0.0;
    assert_eq!(scene.stats().visible_lights, 0);
    expect_grey(&scene.capture(), 64, 0.05);
}
