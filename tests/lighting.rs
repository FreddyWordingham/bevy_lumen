//! Check fractional time, sky profiles and the link between visual and gameplay lighting.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::prelude::*;
use bevy_lumen::prelude::*;

fn assert_close(actual: f32, expected: f32) {
    assert!((actual - expected).abs() < 1.0e-5, "expected {expected}, got {actual}");
}

#[test]
fn defaults_preserve_the_original_sky_and_sun_path() {
    let settings = LightingSettings::default();
    let smooth = |progress: f32| {
        let clamped = progress.clamp(0.0, 1.0);
        clamped * clamped * clamped.mul_add(-2.0, 3.0)
    };

    for time in [0.0, 0.225, 0.25, 0.265, 0.3125, 0.5, 0.6875, 0.75, 0.775] {
        let (sun_height, east_component) = ((time - 0.25_f32) * TAU).sin_cos();
        let daylight_blend = smooth((sun_height + 0.26) / 0.80);
        let sun_tint = vec3(1.05, 0.46, 0.15).lerp(vec3(0.79, 0.76, 0.64), smooth(sun_height / 0.68));
        let lighting = Lighting::at_time(time, &settings);
        let sun = lighting.directional_light;

        assert_close(sun.elevation, sun_height * 1.07);
        assert_close(sun.azimuth, (-east_component).atan2(0.65) + FRAC_PI_2);
        assert!(sun.radiance.abs_diff_eq(sun_tint * smooth(sun_height / 0.20), 1.0e-5));
        assert_close(lighting.outdoor_ambient.y, daylight_blend.mul_add(0.48 - 0.104, 0.104));
        assert_close(lighting.indoor_ambient.y, daylight_blend.mul_add(0.30 - 0.066, 0.066));
        assert_close(lighting.point_light_scale, daylight_blend.mul_add(-0.57, 1.0));
    }
}

#[test]
fn time_wraps_without_resetting_render_controls() {
    let settings = LightingSettings::default();
    let mut lighting = Lighting {
        max_shadow_length: 2.0,
        static_shadows: false,
        dynamic_shadows: false,
        enabled: false,
        ..default()
    };
    let expected = Lighting::at_time(0.375, &settings);

    for time in [-1.625, 0.375, 3.375] {
        lighting.set_time(time, &settings);
        assert_close(lighting.directional_light.azimuth, expected.directional_light.azimuth);
        assert_close(lighting.directional_light.elevation, expected.directional_light.elevation);
        assert_close(lighting.max_shadow_length, 2.0);
        assert!(!lighting.enabled && !lighting.static_shadows && !lighting.dynamic_shadows);
    }
}

#[test]
fn plugin_samples_the_supplied_settings() {
    let mut settings = LightingSettings::default();
    settings.day_cycle.sunrise = 0.125;
    settings.day_cycle.sunset = 0.875;
    settings.ambient_light.day_outdoor = vec3(0.5, 0.4, 0.3);
    settings.ambient_light.day_indoor = vec3(0.2, 0.1, 0.05);
    settings.directional_light.peak_radiance = vec3(1.2, 0.6, 0.2);
    settings.point_light.day_scale = 0.125;

    let mut app = App::new();
    app.insert_resource(settings).add_plugins(LumenPlugin);
    let lighting = app.world().resource::<Lighting>();

    assert_close(app.world().resource::<LightingSettings>().daylight_fraction(), 0.75);
    assert!(
        lighting
            .outdoor_ambient
            .abs_diff_eq(settings.ambient_light.day_outdoor, 1.0e-5)
    );
    assert!(lighting.indoor_ambient.abs_diff_eq(settings.ambient_light.day_indoor, 1.0e-5));
    assert!(
        lighting
            .directional_light
            .radiance
            .abs_diff_eq(settings.directional_light.peak_radiance, 1.0e-5)
    );
    assert_close(lighting.point_light_scale, settings.point_light.day_scale);
}

#[test]
fn rotating_and_reversing_the_path_moves_the_shadows() {
    let mut settings = LightingSettings::default();
    settings.directional_light.noon_azimuth = 0.0;
    settings.directional_light.azimuth_sweep = FRAC_PI_2;
    settings.directional_light.max_elevation = 0.8;

    let noon = Lighting::at_time(0.5, &settings);
    assert_close(noon.directional_light.elevation, 0.8);
    assert_close(noon.directional_light.azimuth, 0.0);

    let shadow_offset_at =
        |time, settings: &LightingSettings| Lighting::at_time(time, settings).directional_light.shadow_offset(2.0, 10.0);
    let morning_shadow = shadow_offset_at(0.375, &settings);
    assert!(morning_shadow.x < 0.0 && morning_shadow.y > 0.0);

    settings.directional_light.azimuth_sweep = -FRAC_PI_2;
    assert!(settings.is_valid());
    assert!(shadow_offset_at(0.375, &settings).y < 0.0);
    assert!(shadow_offset_at(0.625, &settings).abs_diff_eq(morning_shadow, 1.0e-5));
}

#[test]
fn twilight_changes_ambient_light_and_lamps_without_casting_shadows() {
    let mut settings = LightingSettings::default();
    settings.day_cycle.twilight = 0.125;
    let sample = |time| Lighting::at_time(time, &settings);

    let night = sample(0.125);
    let dawn = sample(0.1875);
    let dusk = sample(0.8125);

    assert!(
        night
            .outdoor_ambient
            .abs_diff_eq(settings.ambient_light.night_outdoor, 1.0e-5)
    );
    assert!(dawn.outdoor_ambient.y > night.outdoor_ambient.y);
    assert!(dawn.indoor_ambient.y > night.indoor_ambient.y);
    assert!(dawn.point_light_scale < night.point_light_scale);
    assert_close(dawn.point_light_scale, dusk.point_light_scale);
    assert!(dusk.outdoor_ambient.abs_diff_eq(dawn.outdoor_ambient, 1.0e-5));

    for time in [0.1875, 0.25, 0.75, 0.8125] {
        assert_eq!(sample(time).directional_light.radiance, Vec3::ZERO);
        assert_eq!(sample(time).grid_sun_ray(2.8), Vec2::ZERO);
    }

    settings.day_cycle.twilight = 0.0;
    settings.day_cycle.daylight_fade = 0.0;
    for time in [0.1875, 0.75] {
        assert_close(
            Lighting::at_time(time, &settings).point_light_scale,
            settings.point_light.night_scale,
        );
    }
    assert_close(
        Lighting::at_time(0.25, &settings).point_light_scale,
        settings.point_light.day_scale,
    );
}

#[test]
fn cycles_can_wrap_or_hold_a_constant_sky() {
    let mut settings = LightingSettings::default();
    settings.day_cycle.sunrise = 0.875;
    settings.day_cycle.sunset = 0.125;
    assert!(settings.is_valid());
    assert_close(settings.daylight_fraction(), 0.25);
    assert_close(
        Lighting::at_time(0.0, &settings).directional_light.elevation,
        settings.directional_light.max_elevation,
    );
    assert!(Lighting::at_time(0.5, &settings).directional_light.elevation < 0.0);

    for (sunset, expected_scale) in [(0.0, settings.point_light.night_scale), (1.0, settings.point_light.day_scale)] {
        settings.day_cycle.sunrise = 0.0;
        settings.day_cycle.sunset = sunset;
        assert!(settings.is_valid());
        for cycle_percent in 0_u16..=100 {
            let sky = Lighting::at_time(f32::from(cycle_percent) / 100.0, &settings);
            assert_close(sky.point_light_scale, expected_scale);
            assert_close(sky.directional_light.azimuth, settings.directional_light.noon_azimuth);
            assert!(sky.directional_light.elevation.is_finite());
        }
    }
}

#[test]
fn sweep_endpoints_are_independent_of_curve_and_tint() {
    let mut settings = LightingSettings::default();
    let sun_path = &mut settings.directional_light;
    sun_path.noon_azimuth = 0.0;
    sun_path.azimuth_sweep = 2.0;
    sun_path.azimuth_curve = 0.0;
    sun_path.peak_color_at = 1.0;
    sun_path.full_intensity_at = 1.0;
    sun_path.horizon_radiance = Vec3::ZERO;
    sun_path.peak_radiance = Vec3::ONE;

    // At 1/12 of a cycle after sunrise, normalised height is 0.5.
    // Both the colour and intensity ramps are at their midpoint.
    let sun = Lighting::at_time(1.0 / 3.0, &settings).directional_light;
    assert_close(sun.radiance.x, 0.25);
    assert_close(sun.azimuth, -0.75_f32.sqrt());

    settings.directional_light.azimuth_curve = 3.0;
    assert!(Lighting::at_time(1.0 / 3.0, &settings).directional_light.azimuth < sun.azimuth);
    assert_close(Lighting::at_time(0.25, &settings).directional_light.azimuth, -1.0);
    assert_close(Lighting::at_time(0.75, &settings).directional_light.azimuth, 1.0);

    settings.directional_light.azimuth_sweep = 0.0;
    assert_close(Lighting::at_time(0.375, &settings).directional_light.azimuth, 0.0);
}

#[test]
fn invalid_values_do_not_poison_the_lighting_sample() {
    let mut settings = LightingSettings::default();
    settings.directional_light.max_elevation = 0.6;

    for time in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_close(Lighting::at_time(time, &settings).directional_light.elevation, 0.6);
    }

    let mut invalid_profiles = [settings; 5];
    invalid_profiles[0].day_cycle.twilight = -0.01;
    invalid_profiles[1].directional_light.noon_azimuth = f32::NAN;
    invalid_profiles[2].directional_light.full_intensity_at = 0.0;
    invalid_profiles[3].ambient_light.day_outdoor.x = f32::INFINITY;
    invalid_profiles[4].point_light.day_scale = f32::INFINITY;

    for profile in invalid_profiles {
        assert!(!profile.is_valid());
        let fallback_sky = Lighting::at_time(0.5, &profile);
        assert_close(
            fallback_sky.directional_light.elevation,
            Lighting::default().directional_light.elevation,
        );
        assert!(fallback_sky.outdoor_ambient.is_finite() && fallback_sky.point_light_scale.is_finite());
    }
}

#[test]
fn adding_the_plugin_preserves_a_preconfigured_sky() {
    let initial_sky = Lighting {
        outdoor_ambient: vec3(2.0, 0.25, 0.0),
        enabled: false,
        ..Lighting::at_time(0.0, &default())
    };
    let mut app = App::new();
    app.insert_resource(initial_sky).add_plugins(LumenPlugin);
    app.update();

    let sky = app.world().resource::<Lighting>();
    assert_eq!(sky.outdoor_ambient, initial_sky.outdoor_ambient);
    assert!(!sky.enabled);
    assert!(sky.directional_light.elevation < 0.0);
}

#[test]
fn very_short_days_and_nights_still_reach_their_profile_extremes() {
    let mut settings = LightingSettings::default();
    settings.day_cycle.sunrise = 0.0;
    settings.day_cycle.twilight = 0.5;
    settings.day_cycle.daylight_fade = 0.5;
    settings.ambient_light.day_outdoor = vec3(2.0, 1.0, 0.0);
    settings.point_light.night_scale = 3.0;

    for sunset in [1.0 / 64.0, 63.0 / 64.0] {
        settings.day_cycle.sunset = sunset;
        assert!(settings.is_valid());
        let noon = Lighting::at_time(sunset * 0.5, &settings);
        let midnight = Lighting::at_time(f32::midpoint(sunset, 1.0), &settings);
        assert!(noon.outdoor_ambient.abs_diff_eq(settings.ambient_light.day_outdoor, 1e-5));
        assert!(
            midnight
                .outdoor_ambient
                .abs_diff_eq(settings.ambient_light.night_outdoor, 1e-5)
        );
        assert_close(noon.point_light_scale, settings.point_light.day_scale);
        assert_close(midnight.point_light_scale, settings.point_light.night_scale);
    }
}

#[test]
fn profiles_accept_boundary_angles_and_hdr_but_reject_invalid_channels_and_times() {
    let mut settings = LightingSettings::default();
    settings.directional_light.azimuth_sweep = -TAU;
    settings.directional_light.max_elevation = FRAC_PI_2;
    settings.directional_light.peak_radiance = Vec3::splat(4.0);
    settings.ambient_light.night_indoor = Vec3::ZERO;
    settings.point_light.night_scale = 0.0;
    assert!(settings.is_valid());

    let sky = Lighting::at_time(0.5, &settings);
    assert!(sky.grid_sun_ray(3.0).length() < 1e-4);
    assert_eq!(sky.directional_light.radiance, Vec3::splat(4.0));

    let mut invalid_profiles = [settings; 10];
    invalid_profiles[0].day_cycle.sunrise = 1.0;
    invalid_profiles[1].day_cycle.sunset = -0.001;
    invalid_profiles[2].day_cycle.daylight_fade = 0.51;
    invalid_profiles[3].directional_light.azimuth_sweep = TAU + 0.01;
    invalid_profiles[4].directional_light.azimuth_curve = -0.01;
    invalid_profiles[5].directional_light.max_elevation = FRAC_PI_2 + 0.001;
    invalid_profiles[6].directional_light.peak_color_at = 0.0;
    invalid_profiles[7].directional_light.horizon_radiance.z = -0.01;
    invalid_profiles[8].ambient_light.night_indoor.x = -0.01;
    invalid_profiles[9].point_light.night_scale = -0.01;

    for profile in invalid_profiles {
        assert!(!profile.is_valid(), "{profile:?}");
    }
}

#[test]
fn grid_ray_points_towards_the_sun_and_ignores_visual_quality_switches() {
    let mut sky = Lighting {
        enabled: false,
        static_shadows: false,
        dynamic_shadows: false,
        max_shadow_length: 3.0,
        ..default()
    };
    sky.directional_light.azimuth = FRAC_PI_2;
    sky.directional_light.elevation = 0.01;
    assert!(sky.grid_sun_ray(20.0).abs_diff_eq(Vec2::Y * 3.0, 1e-5));

    sky.max_shadow_length = f32::INFINITY;
    assert_close(sky.grid_sun_ray(20.0).length(), Lighting::MAX_SHADOW_LENGTH);

    for height in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        assert_eq!(sky.grid_sun_ray(height), Vec2::ZERO);
    }

    sky.max_shadow_length = f32::NAN;
    assert_eq!(sky.grid_sun_ray(20.0), Vec2::ZERO);

    sky.max_shadow_length = 5.0;
    sky.directional_light.azimuth = f32::NAN;
    assert_eq!(sky.grid_sun_ray(20.0), Vec2::ZERO);
}
