use bevy::prelude::*;
use bevy_lumen::prelude::*;

fn main() {
    let earth = LightingSettings::default();

    let summer = LightingSettings {
        sunrise: 0.1,
        sunset: 0.9,
        ..earth
    };

    let winter = LightingSettings {
        sunrise: 0.375,
        sunset: 0.625,
        max_elevation: 0.6,
        ..earth
    };

    let alien = LightingSettings {
        sunrise: 0.15,
        sunset: 0.75,

        night_outdoor_ambient: vec3(0.15, 0.02, 0.25),
        day_outdoor_ambient: vec3(0.65, 0.25, 0.15),

        horizon_radiance: vec3(1.2, 0.1, 0.3),
        peak_radiance: vec3(0.9, 0.25, 0.12),

        ..earth
    };

    let darkness = LightingSettings { sunset: 0.0, ..earth };

    display("Earth", &earth);
    display("Summer", &summer);
    display("Winter", &winter);
    display("Alien", &alien);
    display("Permanent darkness", &darkness);
}

fn display(name: &str, settings: &LightingSettings) {
    let mut lighting = Lighting {
        max_shadow_length: 8.0,
        ..default()
    };

    println!("\n{name}");
    println!("Time    Outdoor light                   RGB");

    for step in 0_u16..=20 {
        let time = f32::from(step) / 20.0;

        lighting.set_time(time, settings);

        let color = lighting.outdoor_ambient + lighting.directional_light.radiance;

        let brightness = color.dot(vec3(0.2126, 0.7152, 0.0722));

        let bar = "#".repeat((brightness * 24.0).round() as usize);

        println!("{time:.2}    {bar:<32} ({:.2}, {:.2}, {:.2})", color.x, color.y, color.z,);

        assert!(lighting.grid_sun_ray(2.8).length() <= 8.001);
    }
}
