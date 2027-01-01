use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::prelude::*;

use crate::{
    types::{CycleSample, DirectionalLight},
    utils::smooth,
};

/// Path and linear RGB radiance of the directional light.
/// Angles are in radians.
#[derive(Clone, Copy, Debug)]
pub struct DirectionalLightSettings {
    /// Direction towards the light halfway through daylight, counterclockwise from +X.
    pub noon_azimuth: f32,
    /// Signed rotation of up to one turn from sunrise to sunset.
    /// Negative reverses the path.
    /// Zero fixes the azimuth while the elevation still changes.
    pub azimuth_sweep: f32,
    /// Zero follows a cosine arc.
    /// Larger values concentrate rotation around noon.
    pub azimuth_curve: f32,
    /// Elevation at midday in [0, π/2].
    /// Zero disables direct light.
    pub max_elevation: f32,
    /// Colour near the horizon, before intensity fades out.
    pub horizon_radiance: Vec3,
    /// Colour at peak elevation.
    pub peak_radiance: Vec3,
    /// Fraction of peak elevation in (0, 1] at which the light reaches its peak colour.
    pub peak_color_at: f32,
    /// Fraction of peak elevation in (0, 1] at which the light reaches full intensity.
    pub full_intensity_at: f32,
}

impl Default for DirectionalLightSettings {
    fn default() -> Self {
        let azimuth_curve = 1.0_f32 / 0.65;
        Self {
            noon_azimuth: FRAC_PI_2,
            azimuth_sweep: 2.0 * azimuth_curve.atan(),
            azimuth_curve,
            max_elevation: 1.07,
            horizon_radiance: Vec3::new(1.05, 0.46, 0.15),
            peak_radiance: Vec3::new(0.79, 0.76, 0.64),
            peak_color_at: 0.68,
            full_intensity_at: 0.20,
        }
    }
}

impl DirectionalLightSettings {
    /// Check the path, non-negative radiance, and transition thresholds.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.noon_azimuth.is_finite()
            && (-TAU..=TAU).contains(&self.azimuth_sweep)
            && self.azimuth_curve.is_finite()
            && self.azimuth_curve >= 0.0
            && (0.0..=FRAC_PI_2).contains(&self.max_elevation)
            && self.horizon_radiance.is_finite()
            && self.horizon_radiance.min_element() >= 0.0
            && self.peak_radiance.is_finite()
            && self.peak_radiance.min_element() >= 0.0
            && self.peak_color_at > 0.0
            && self.peak_color_at <= 1.0
            && self.full_intensity_at > 0.0
            && self.full_intensity_at <= 1.0
    }

    pub(crate) fn sample(&self, cycle: &CycleSample) -> DirectionalLight {
        // Normalise the curve so changing its shape leaves both endpoints fixed.
        let azimuth_fraction = if self.azimuth_curve > 0.0 {
            (cycle.path_position * self.azimuth_curve).atan() / self.azimuth_curve.atan()
        } else {
            cycle.path_position
        };

        let elevation = cycle.normalised_height * self.max_elevation;
        let radiance = if elevation > 0.0 {
            let colour_blend = smooth(cycle.normalised_height / self.peak_color_at);
            let intensity_scale = smooth(cycle.normalised_height / self.full_intensity_at);
            self.horizon_radiance.lerp(self.peak_radiance, colour_blend) * intensity_scale
        } else {
            Vec3::ZERO
        };

        DirectionalLight {
            azimuth: (0.5 * self.azimuth_sweep).mul_add(azimuth_fraction, self.noon_azimuth),
            elevation,
            radiance,
        }
    }
}
