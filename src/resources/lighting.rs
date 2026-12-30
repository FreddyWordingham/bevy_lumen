use std::f32::consts::{FRAC_PI_2, PI};

use bevy::prelude::*;

use crate::types::DirectionalLight;

/// Global lighting settings. Default is noon. Linear RGB values include strength.
#[derive(Resource, Clone, Copy, Debug)]
pub struct Lighting {
    /// The single directional light.
    pub directional_light: DirectionalLight,
    /// Outdoor fill, also present in complete shade.
    pub outdoor_ambient: Vec3,
    /// Fill under a roof.
    pub indoor_ambient: Vec3,
    /// Global intensity multiplier for point lights.
    pub point_light_scale: f32,
    /// Upper bound in metres for low-angle projections.
    pub max_shadow_length: f32,
    /// Enable both directional and lamp shadows.
    pub static_shadows: bool,
    /// Include optional moving shadows.
    pub dynamic_shadows: bool,
    /// Switch off the entire render pass.
    pub enabled: bool,
}

impl Default for Lighting {
    fn default() -> Self {
        Self::at_hour(12.0)
    }
}

impl Lighting {
    /// Maximum horizontal run of a rendered sun shadow, in metres.
    pub const MAX_SHADOW_LENGTH: f32 = 1024.0;

    fn shadow_limit(&self) -> f32 {
        if self.max_shadow_length.is_nan() {
            return 0.0;
        }
        self.max_shadow_length.clamp(0.0, Self::MAX_SHADOW_LENGTH)
    }

    /// Displacement toward the sun for `simulation::IlluminationGrid::set_daylight`.
    ///
    /// Choose a representative blocker height in metres.
    /// One tile equals one metre.
    /// Uses the same maximum run as the renderer, independent of visual quality switches.
    /// Set gameplay brightness separately.
    /// Returns zero at night or for invalid sun or height inputs.
    pub fn grid_sun_ray(&self, height: f32) -> Vec2 {
        if !height.is_finite() || !self.directional_light.azimuth.is_finite() || !self.directional_light.elevation.is_finite() {
            return Vec2::ZERO;
        }
        -self.directional_light.shadow_offset(height, self.shadow_limit())
    }

    /// Advance the day without resetting quality flags or the shadow length cap.
    pub fn set_hour(&mut self, hour: f32) {
        let day = Self::at_hour(hour);
        self.directional_light = day.directional_light;
        self.outdoor_ambient = day.outdoor_ambient;
        self.indoor_ambient = day.indoor_ambient;
        self.point_light_scale = day.point_light_scale;
    }

    /// A continuous art-directed day.
    /// Sunrise is at 06:00 and sunset at 18:00.
    /// Finite hours wrap every 24 hours.
    /// Non-finite inputs fall back to noon.
    pub fn at_hour(hour: f32) -> Self {
        let hour = if hour.is_finite() { hour.rem_euclid(24.0) } else { 12.0 };
        let theta = (hour - 6.0) * PI / 12.0;
        let above = theta.sin();
        let smooth = |v: f32| {
            let x = v.clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        let sky = smooth((above + 0.26) / 0.80);
        let noon = smooth(above / 0.68);
        let direct = smooth(above / 0.20);
        let directional_light = DirectionalLight {
            azimuth: (-theta.cos()).atan2(0.65) + FRAC_PI_2,
            elevation: above * 1.07,
            radiance: Vec3::new(1.05, 0.46, 0.15).lerp(Vec3::new(0.79, 0.76, 0.64), noon) * direct,
        };
        Self {
            directional_light,
            outdoor_ambient: Vec3::new(0.065, 0.104, 0.215).lerp(Vec3::new(0.40, 0.48, 0.59), sky),
            indoor_ambient: Vec3::new(0.058, 0.066, 0.105).lerp(Vec3::new(0.30, 0.30, 0.34), sky),
            point_light_scale: 1.0 - 0.57 * sky,
            max_shadow_length: 14.0,
            static_shadows: true,
            dynamic_shadows: true,
            enabled: true,
        }
    }
}
