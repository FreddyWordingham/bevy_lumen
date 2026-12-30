use bevy::prelude::*;
use bevy_lumen::prelude::*;

fn main() {
    let mut sky = Lighting {
        max_shadow_length: 8.0,
        ..default()
    };
    let point_light = PointLight::new(5.0, LinearRgba::WHITE);
    assert!(point_light.shadows && point_light.height > 0.0);
    println!("hour  sun ray for a 2.8 m wall      outdoor green / lamp scale");
    for h in [0.0, 6.0, 8.0, 12.0, 16.0, 18.0, 22.0] {
        sky.set_hour(h);
        let ray = sky.grid_sun_ray(2.8);
        let light = sky.outdoor_ambient.y + sky.directional_light.radiance.y;
        let bar = "#".repeat((light * 20.0).round() as usize);
        println!(
            "{h:>4}  ({:>5.2}, {:>5.2})   {bar:<26} {:.2} / {:.2}",
            ray.x, ray.y, light, sky.point_light_scale
        );
        assert!(ray.length() <= 8.001);
        assert_eq!(sky.max_shadow_length, 8.0);
        if h == 0.0 || h == 22.0 {
            assert_eq!(ray, Vec2::ZERO);
        }
        if h == 12.0 {
            assert!(ray.y > 0.0 && sky.point_light_scale < 0.5);
        }
    }
}
