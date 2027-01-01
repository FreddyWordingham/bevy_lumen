use bevy::prelude::*;

use crate::{resources::LightingSettings, types::DirectionalLight};

/// Current lighting and render controls.
/// Defaults to the midpoint of the cycle.
/// Linear RGB values include strength.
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
    /// Enable the lighting pass for all cameras that opt in.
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

    pub(crate) const fn shadow_limit(&self) -> f32 {
        if self.max_shadow_length.is_nan() {
            return 0.0;
        }

        self.max_shadow_length.clamp(0.0, Self::MAX_SHADOW_LENGTH)
    }

    /// Displacement toward the sun for [`crate::IlluminationGrid::set_daylight`].
    ///
    /// Choose a representative blocker height in metres.
    /// One tile equals one metre.
    /// Uses the same maximum run as the renderer, independent of visual quality switches.
    /// Set gameplay brightness separately.
    /// Returns zero at night or for invalid sun or height inputs.
    #[must_use]
    pub fn grid_sun_ray(&self, blocker_height: f32) -> Vec2 {
        if !blocker_height.is_finite()
            || !self.directional_light.azimuth.is_finite()
            || !self.directional_light.elevation.is_finite()
        {
            return Vec2::ZERO;
        }

        -self.directional_light.shadow_offset(blocker_height, self.shadow_limit())
    }

    /// Resample at a fractional time without resetting quality flags or the shadow length cap.
    /// Time wraps as in [`Self::at_time`].
    pub fn set_time(&mut self, time: f32, settings: &LightingSettings) {
        let lighting = Self::at_time(time, settings);

        self.directional_light = lighting.directional_light;
        self.outdoor_ambient = lighting.outdoor_ambient;
        self.indoor_ambient = lighting.indoor_ambient;
        self.point_light_scale = lighting.point_light_scale;
    }

    /// Evaluate a fractional cycle.
    /// Finite times wrap modulo one, including negative times.
    /// Non-finite times use 0.5.
    /// Invalid settings fall back to the default profile.
    ///
    /// ```
    /// use bevy_lumen::prelude::*;
    ///
    /// let mut settings = LightingSettings::default();
    /// settings.day_cycle.sunrise = 0.2;
    /// settings.day_cycle.sunset = 0.8;
    /// settings.day_cycle.twilight = 0.05;
    /// settings.directional_light.noon_azimuth = 0.0;
    /// let mut sky = Lighting::at_time(0.5, &settings);
    /// assert!(sky.grid_sun_ray(2.8).x > 0.0);
    /// sky.set_time(1.0, &settings);
    /// assert!(sky.directional_light.elevation < 0.0);
    /// ```
    #[must_use]
    pub fn at_time(time: f32, settings: &LightingSettings) -> Self {
        let settings = if settings.is_valid() {
            settings
        } else {
            &LightingSettings::default()
        };

        let cycle = settings.day_cycle.sample(time);
        let ambient_settings = &settings.ambient_light;
        let point_light_settings = &settings.point_light;

        Self {
            directional_light: settings.directional_light.sample(&cycle),
            outdoor_ambient: ambient_settings
                .night_outdoor
                .lerp(ambient_settings.day_outdoor, cycle.daylight_blend),
            indoor_ambient: ambient_settings
                .night_indoor
                .lerp(ambient_settings.day_indoor, cycle.daylight_blend),
            point_light_scale: (point_light_settings.day_scale - point_light_settings.night_scale)
                .mul_add(cycle.daylight_blend, point_light_settings.night_scale),
            max_shadow_length: 14.0,
            static_shadows: true,
            dynamic_shadows: true,
            enabled: true,
        }
    }
}
