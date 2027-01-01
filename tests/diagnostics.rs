//! Check atlas settings and per-camera statistics without a graphics device.

use bevy::prelude::*;
use bevy_lumen::prelude::*;

#[test]
fn capacity_counts_minimum_tiles_independently_of_upgrades() {
    let default_settings = ShadowAtlasSettings::default();
    assert_eq!(default_settings.capacity(), 1024);
    assert_eq!(default_settings.overflow, ShadowAtlasOverflow::DropLight);

    for (atlas_size, min_tile, max_tile, expected_capacity) in [
        (64, 64, 2048, 1),
        (1024, 128, 128, 64),
        (1024, 128, 512, 64),
        (4096, 64, 2048, 4096),
        (4096, 2048, 2048, 4),
    ] {
        let atlas = ShadowAtlasSettings {
            atlas_size,
            min_tile,
            max_tile,
            ..default_settings
        };
        assert!(atlas.is_valid());
        assert_eq!(atlas.capacity(), expected_capacity);
    }
}

#[test]
fn invalid_atlas_settings_report_no_usable_capacity() {
    let default_settings = ShadowAtlasSettings::default();
    let assert_invalid = |atlas: ShadowAtlasSettings| {
        assert!(!atlas.is_valid(), "{atlas:?}");
        assert_eq!(atlas.capacity(), 0);
    };

    for atlas_size in [0, 32, 96, 8192] {
        assert_invalid(ShadowAtlasSettings {
            atlas_size,
            ..default_settings
        });
    }

    for (min_tile, max_tile) in [(32, 64), (96, 128), (256, 128), (64, 192), (64, 4096)] {
        assert_invalid(ShadowAtlasSettings {
            min_tile,
            max_tile,
            ..default_settings
        });
    }

    for texels_per_pixel in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        assert_invalid(ShadowAtlasSettings {
            texels_per_pixel,
            ..default_settings
        });
    }
}

#[test]
fn utilisation_counts_texel_area_and_rendered_lights_include_fallbacks() {
    let mut stats = CameraLightingStats::default();
    assert!(stats.atlas_utilisation().abs() < f32::EPSILON);

    // Four 128-pixel tiles occupy the same area as one 256-pixel tile.
    stats.atlas_size = 512;
    stats.atlas_tiles_by_size = [0, 4, 1, 0, 0, 0];
    assert!((stats.atlas_utilisation() - 0.5).abs() < f32::EPSILON);

    stats.visible_lights = 9;
    stats.shadowed_lights = 5;
    stats.dropped_lights = 2;
    stats.fallback_lights = 1;
    stats.anchor_only_lights = 3;
    assert_eq!(stats.rendered_lights(), 7);
}

#[test]
fn diagnostics_stay_empty_without_a_render_world() {
    let mut app = App::new();
    app.add_plugins(LumenPlugin);
    let camera = app.world_mut().spawn((Camera2d, LumenCamera::default())).id();
    app.update();

    let stats = app.world().resource::<LightingStats>();
    assert_eq!(stats.source_frame(), None);
    assert_eq!(stats.iter().count(), 0);
    assert_eq!(stats.get(camera), None);
}
