use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::prelude::*;
use bevy_lumen::prelude::*;

fn close(actual: f32, expected: f32) {
    assert!((actual - expected).abs() < 1.0e-5, "expected {expected}, got {actual}");
}

#[test]
fn defaults_preserve_the_original_sky_and_sun_path() {
    let settings = LightingSettings::default();
    let smooth = |value: f32| {
        let x = value.clamp(0.0, 1.0);
        x * x * x.mul_add(-2.0, 3.0)
    };
    for time in [0.0, 0.225, 0.25, 0.265, 0.3125, 0.5, 0.6875, 0.75, 0.775] {
        let (height, east) = ((time - 0.25_f32) * TAU).sin_cos();
        let sky = smooth((height + 0.26) / 0.80);
        let tint = vec3(1.05, 0.46, 0.15).lerp(vec3(0.79, 0.76, 0.64), smooth(height / 0.68));
        let lighting = Lighting::at_time(time, &settings);
        let sun = lighting.directional_light;

        close(sun.elevation, height * 1.07);
        close(sun.azimuth, (-east).atan2(0.65) + FRAC_PI_2);
        assert!(sun.radiance.abs_diff_eq(tint * smooth(height / 0.20), 1.0e-5));
        close(lighting.outdoor_ambient.y, sky.mul_add(0.48 - 0.104, 0.104));
        close(lighting.indoor_ambient.y, sky.mul_add(0.30 - 0.066, 0.066));
        close(lighting.point_light_scale, sky.mul_add(-0.57, 1.0));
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
        close(lighting.directional_light.azimuth, expected.directional_light.azimuth);
        close(lighting.directional_light.elevation, expected.directional_light.elevation);
        close(lighting.max_shadow_length, 2.0);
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
    let light = app.world().resource::<Lighting>();
    close(app.world().resource::<LightingSettings>().daylight_fraction(), 0.75);
    assert!(light.outdoor_ambient.abs_diff_eq(settings.ambient_light.day_outdoor, 1.0e-5));
    assert!(light.indoor_ambient.abs_diff_eq(settings.ambient_light.day_indoor, 1.0e-5));
    assert!(
        light
            .directional_light
            .radiance
            .abs_diff_eq(settings.directional_light.peak_radiance, 1.0e-5)
    );
    close(light.point_light_scale, settings.point_light.day_scale);
}

#[test]
fn rotating_and_reversing_the_path_moves_the_shadows() {
    let mut settings = LightingSettings::default();
    settings.directional_light.noon_azimuth = 0.0;
    settings.directional_light.azimuth_sweep = FRAC_PI_2;
    settings.directional_light.max_elevation = 0.8;

    let noon = Lighting::at_time(0.5, &settings);
    close(noon.directional_light.elevation, 0.8);
    close(noon.directional_light.azimuth, 0.0);
    let shadow =
        |time, settings: &LightingSettings| Lighting::at_time(time, settings).directional_light.shadow_offset(2.0, 10.0);
    let morning = shadow(0.375, &settings);
    assert!(morning.x < 0.0 && morning.y > 0.0);
    settings.directional_light.azimuth_sweep = -FRAC_PI_2;
    assert!(settings.is_valid());
    assert!(shadow(0.375, &settings).y < 0.0);
    assert!(shadow(0.625, &settings).abs_diff_eq(morning, 1.0e-5));
}

#[test]
fn twilight_changes_ambient_light_and_lamps_without_casting_shadows() {
    let mut settings = LightingSettings::default();
    settings.day_cycle.twilight = 0.125;
    let sample = |t| Lighting::at_time(t, &settings);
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
    close(dawn.point_light_scale, dusk.point_light_scale);
    assert!(dusk.outdoor_ambient.abs_diff_eq(dawn.outdoor_ambient, 1.0e-5));
    for time in [0.1875, 0.25, 0.75, 0.8125] {
        assert_eq!(sample(time).directional_light.radiance, Vec3::ZERO);
        assert_eq!(sample(time).grid_sun_ray(2.8), Vec2::ZERO);
    }

    settings.day_cycle.twilight = 0.0;
    settings.day_cycle.daylight_fade = 0.0;
    for time in [0.1875, 0.75] {
        close(
            Lighting::at_time(time, &settings).point_light_scale,
            settings.point_light.night_scale,
        );
    }
    close(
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
    close(settings.daylight_fraction(), 0.25);
    close(
        Lighting::at_time(0.0, &settings).directional_light.elevation,
        settings.directional_light.max_elevation,
    );
    assert!(Lighting::at_time(0.5, &settings).directional_light.elevation < 0.0);

    for (end, expected_scale) in [(0.0, settings.point_light.night_scale), (1.0, settings.point_light.day_scale)] {
        settings.day_cycle.sunrise = 0.0;
        settings.day_cycle.sunset = end;
        assert!(settings.is_valid());
        for step in 0_u16..=100 {
            let sky = Lighting::at_time(f32::from(step) / 100.0, &settings);
            close(sky.point_light_scale, expected_scale);
            close(sky.directional_light.azimuth, settings.directional_light.noon_azimuth);
            assert!(sky.directional_light.elevation.is_finite());
        }
    }
}

#[test]
fn sweep_endpoints_are_independent_of_curve_and_tint() {
    let mut settings = LightingSettings::default();
    let path = &mut settings.directional_light;
    path.noon_azimuth = 0.0;
    path.azimuth_sweep = 2.0;
    path.azimuth_curve = 0.0;
    path.peak_color_at = 1.0;
    path.full_intensity_at = 1.0;
    path.horizon_radiance = Vec3::ZERO;
    path.peak_radiance = Vec3::ONE;

    // At 1/12 of a cycle after sunrise, normalised height is 0.5.
    // Both the colour and intensity ramps are at their midpoint.
    let sun = Lighting::at_time(1.0 / 3.0, &settings).directional_light;
    close(sun.radiance.x, 0.25);
    close(sun.azimuth, -0.75_f32.sqrt());
    settings.directional_light.azimuth_curve = 3.0;
    assert!(Lighting::at_time(1.0 / 3.0, &settings).directional_light.azimuth < sun.azimuth);
    close(Lighting::at_time(0.25, &settings).directional_light.azimuth, -1.0);
    close(Lighting::at_time(0.75, &settings).directional_light.azimuth, 1.0);
    settings.directional_light.azimuth_sweep = 0.0;
    close(Lighting::at_time(0.375, &settings).directional_light.azimuth, 0.0);
}

#[test]
fn invalid_values_do_not_poison_the_lighting_sample() {
    let mut settings = LightingSettings::default();
    settings.directional_light.max_elevation = 0.6;
    for t in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        close(Lighting::at_time(t, &settings).directional_light.elevation, 0.6);
    }

    let mut invalid = [settings; 5];
    invalid[0].day_cycle.twilight = -0.01;
    invalid[1].directional_light.noon_azimuth = f32::NAN;
    invalid[2].directional_light.full_intensity_at = 0.0;
    invalid[3].ambient_light.day_outdoor.x = f32::INFINITY;
    invalid[4].point_light.day_scale = f32::INFINITY;
    for profile in invalid {
        assert!(!profile.is_valid());
        let sample = Lighting::at_time(0.5, &profile);
        close(
            sample.directional_light.elevation,
            Lighting::default().directional_light.elevation,
        );
        assert!(sample.outdoor_ambient.is_finite() && sample.point_light_scale.is_finite());
    }
}
