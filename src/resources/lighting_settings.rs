use std::f32::consts::{FRAC_PI_2, PI};

use bevy::prelude::*;

#[derive(Resource, Clone, Copy, Debug)]
pub struct LightingSettings {
    /// Fraction of the cycle at which daylight begins.
    pub sunrise: f32,
    /// Fraction of the cycle at which daylight ends.
    pub sunset: f32,

    /// Maximum elevation of the directional light, in radians.
    pub max_elevation: f32,

    /// Outdoor ambient light during daylight.
    pub day_outdoor_ambient: Vec3,
    /// Outdoor ambient light during darkness.
    pub night_outdoor_ambient: Vec3,

    /// Indoor ambient light during daylight.
    pub day_indoor_ambient: Vec3,
    /// Indoor ambient light during darkness.
    pub night_indoor_ambient: Vec3,

    /// Directional light colour near the horizon.
    pub horizon_radiance: Vec3,
    /// Directional light colour at peak elevation.
    pub peak_radiance: Vec3,

    /// Point light intensity multiplier during daylight.
    pub day_point_light_scale: f32,
    /// Point light intensity multiplier during darkness.
    pub night_point_light_scale: f32,
}

impl Default for LightingSettings {
    fn default() -> Self {
        Self {
            sunrise: 0.25,
            sunset: 0.75,

            max_elevation: 1.07,

            day_outdoor_ambient: Vec3::new(0.40, 0.48, 0.59),
            night_outdoor_ambient: Vec3::new(0.065, 0.104, 0.215),

            day_indoor_ambient: Vec3::new(0.30, 0.30, 0.34),
            night_indoor_ambient: Vec3::new(0.058, 0.066, 0.105),

            horizon_radiance: Vec3::new(1.05, 0.46, 0.15),
            peak_radiance: Vec3::new(0.79, 0.76, 0.64),

            day_point_light_scale: 0.43,
            night_point_light_scale: 1.0,
        }
    }
}

impl LightingSettings {
    pub fn is_valid(&self) -> bool {
        (self.sunrise >= 0.0 && self.sunrise < self.sunset && self.sunset <= 1.0)
            && (self.max_elevation >= 0.0 && self.max_elevation <= PI)
            && (self.day_outdoor_ambient.is_finite() && self.night_outdoor_ambient.is_finite())
            && (self.day_indoor_ambient.is_finite() && self.night_indoor_ambient.is_finite())
            && (self.horizon_radiance.is_finite() && self.peak_radiance.is_finite())
            && (self.day_point_light_scale >= 0.0 && self.night_point_light_scale >= 0.0)
    }

    /// Returns the fraction of the cycle spent in daylight.
    pub fn daylight_fraction(&self) -> f32 {
        self.sunset - self.sunrise
    }

    pub(super) fn cycle_angle(&self, time: f32) -> f32 {
        let time = if time.is_finite() { time.rem_euclid(1.0) } else { 0.5 };

        let sunrise = if self.sunrise.is_finite() {
            self.sunrise.rem_euclid(1.0)
        } else {
            0.25
        };

        let elapsed = (time - sunrise).rem_euclid(1.0);

        let daylight = self.daylight_fraction();
        if elapsed < daylight {
            PI * (elapsed / daylight)
        } else {
            PI + PI * ((elapsed - daylight) / (1.0 - daylight))
        }
    }
}
