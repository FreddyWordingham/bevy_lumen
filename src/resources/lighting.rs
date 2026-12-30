use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;

use crate::{resources::LightingSettings, types::DirectionalLight};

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
        Self::at_time(0.5, &LightingSettings::default())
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
    pub fn set_time(&mut self, time: f32, settings: &LightingSettings) {
        let lighting = Self::at_time(time, settings);

        self.directional_light = lighting.directional_light;
        self.outdoor_ambient = lighting.outdoor_ambient;
        self.indoor_ambient = lighting.indoor_ambient;
        self.point_light_scale = lighting.point_light_scale;
    }

    pub fn at_time(time: f32, settings: &LightingSettings) -> Self {
        let theta = settings.cycle_angle(time);
        let above = theta.sin();

        let smooth = |v: f32| {
            let x = v.clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };

        let sky = smooth((above + 0.26) / 0.80); // Ambient lighting and point light multiplier
        let noon = smooth(above / 0.68); // Directional light colour
        let direct = smooth(above / 0.20); // Directional light intensity

        let directional_light = DirectionalLight {
            azimuth: (-theta.cos()).atan2(0.65) + FRAC_PI_2,
            elevation: above * settings.max_elevation,
            radiance: settings.horizon_radiance.lerp(settings.peak_radiance, noon) * direct,
        };

        let outdoor_ambient = settings.night_outdoor_ambient.lerp(settings.day_outdoor_ambient, sky);
        let indoor_ambient = settings.night_indoor_ambient.lerp(settings.day_indoor_ambient, sky);
        let point_light_scale =
            settings.night_point_light_scale + (settings.day_point_light_scale - settings.night_point_light_scale) * sky;

        Self {
            directional_light,
            outdoor_ambient,
            indoor_ambient,
            point_light_scale,
            max_shadow_length: 14.0,
            static_shadows: true,
            dynamic_shadows: true,
            enabled: true,
        }
    }
}
