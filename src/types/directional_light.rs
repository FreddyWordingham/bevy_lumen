use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;

/// The sun direction and linear radiance sampled by [`crate::Lighting`].
#[derive(Clone, Copy, Debug)]
pub struct DirectionalLight {
    /// Radians, counterclockwise from +X towards the light source.
    pub azimuth: f32,
    /// Radians above the horizon.
    /// Non-positive values disable direct lighting.
    pub elevation: f32,
    /// Linear RGB, including strength.
    pub radiance: Vec3,
}

impl DirectionalLight {
    // Keep the projection and the shader's visibility segment on the same side of the tangent's singularity at the zenith.
    pub(crate) fn slope(self) -> f32 {
        self.elevation.min(FRAC_PI_2 - 1.0e-6).tan()
    }

    /// Ground displacement of a shadow tip for a blocker of the given height.
    /// A sun at or below the horizon has zero displacement.
    #[must_use]
    pub fn shadow_offset(self, blocker_height: f32, max_shadow_length: f32) -> Vec2 {
        if self.elevation <= 0.0 {
            return Vec2::ZERO;
        }

        -Vec2::from_angle(self.azimuth) * (blocker_height / self.slope()).clamp(0.0, max_shadow_length.max(0.0))
    }
}
