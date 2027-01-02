use bevy::prelude::*;

/// Draw a sprite at a base linear brightness, independent of scene lighting.
/// Add [`crate::LightFlicker`] to vary this brightness over time.
///
/// Use this on a separate sprite for a screen, flame or illuminated window.
/// The sprite supplies the texture, tint and coverage.
/// Add a separate [`crate::PointLight`] to illuminate nearby surfaces.
///
/// On the same entity this overrides [`crate::ShadowReceiver`].
/// Remove the component to resume ordinary lighting.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Emissive {
    /// A value of 1.0 retains the artwork's brightness.
    /// Zero draws black at the sprite's original coverage.
    /// Negative and non-finite values become zero.
    /// Finite values are capped at 65,504.
    /// Values above one may clip on a non-HDR camera.
    pub intensity: f32,
}

impl Default for Emissive {
    fn default() -> Self {
        Self { intensity: 1.0 }
    }
}

impl Emissive {
    pub(crate) fn strength(self, multiplier: f32) -> f32 {
        if self.intensity.is_finite() {
            (self.intensity * multiplier).clamp(0.0, 65504.0)
        } else {
            0.0
        }
    }
}
