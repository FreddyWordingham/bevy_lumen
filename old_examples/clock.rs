//! Compare daylight, solar paths and point light multipliers over one cycle.

use std::f32::consts::PI;

use bevy::prelude::*;
use bevy_lumen::prelude::*;

fn main() {
    let earth = LightingSettings::default();

    let mut summer = earth;
    summer.day_cycle.sunrise = 0.1;
    summer.day_cycle.sunset = 0.9;
    summer.day_cycle.twilight = 0.075;

    let mut winter = earth;
    winter.day_cycle.sunrise = 0.375;
    winter.day_cycle.sunset = 0.625;
    winter.day_cycle.twilight = 0.02;
    winter.directional_light.max_elevation = 0.6;

    let mut alien = earth;
    alien.day_cycle = DayCycleSettings {
        sunrise: 0.15,
        sunset: 0.75,
        twilight: 0.10,
        daylight_fade: 0.05,
    };

    // Reverse the solar path and centre it on the west.
    // Keep the lamps at full intensity throughout the day.
    alien.directional_light = DirectionalLightSettings {
        noon_azimuth: PI,
        azimuth_sweep: -PI,
        azimuth_curve: 0.0,
        horizon_radiance: vec3(1.2, 0.1, 0.3),
        peak_radiance: vec3(0.9, 0.25, 0.12),
        ..default()
    };
    alien.ambient_light.night_outdoor = vec3(0.15, 0.02, 0.25);
    alien.ambient_light.day_outdoor = vec3(0.65, 0.25, 0.15);
    alien.point_light.day_scale = 1.0;

    let mut darkness = earth;
    darkness.day_cycle.sunset = darkness.day_cycle.sunrise;

    display("Earth", &earth);
    display("Summer", &summer);
    display("Winter", &winter);
    display("Alien", &alien);
    display("Permanent darkness", &darkness);
}

fn display(profile_name: &str, settings: &LightingSettings) {
    assert!(settings.is_valid());

    let mut lighting = Lighting {
        max_shadow_length: 8.0,
        ..default()
    };

    println!("\n{profile_name}");
    println!("Time    Outdoor light                   RGB                 Azimuth    Elev.    Lamps");

    for step in 0_u16..=20 {
        let day_fraction = f32::from(step) / 20.0;
        lighting.set_time(day_fraction, settings);

        let sun = lighting.directional_light;
        let outdoor_color = lighting.outdoor_ambient + sun.radiance;
        let brightness = outdoor_color.dot(vec3(0.2126, 0.7152, 0.0722));

        let requested_columns = (brightness * 24.0).round();
        let bar_width = (0_u16..32)
            .take_while(|&column| f32::from(column) < requested_columns)
            .count();
        let brightness_bar = "#".repeat(bar_width);
        println!(
            "{day_fraction:.2}    {brightness_bar:<32}({:.2}, {:.2}, {:.2})  {:>6.1}°  {:>6.1}°    {:.2}",
            outdoor_color.x,
            outdoor_color.y,
            outdoor_color.z,
            sun.azimuth.to_degrees(),
            sun.elevation.to_degrees(),
            lighting.point_light_scale
        );

        assert!(lighting.grid_sun_ray(2.8).length() <= 8.001);
    }
}
