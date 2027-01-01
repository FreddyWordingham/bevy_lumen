use bevy::prelude::*;

/// A radial light centred at the entity's world XY position.
///
/// Height is measured from the ground, independently of sprite sorting on Z.
/// Add [`crate::GridLight`] to opt into gameplay illumination.
#[derive(Component, Clone, Copy, Debug)]
#[require(Transform)]
pub struct PointLight {
    /// Light colour in linear RGB.
    /// The renderer ignores alpha.
    pub color: LinearRgba,
    /// Cutoff distance in metres, in (0, 2048].
    pub radius: f32,
    /// Emitter elevation in metres.
    /// Only lights above the ground cast shadows.
    pub height: f32,
    /// Linear energy multiplier.
    /// Set to zero to turn off the emitter.
    pub intensity: f32,
    /// Set this to `false` to let light pass through all occluders.
    pub shadows: bool,
}

impl PointLight {
    /// Maximum rendered radius in metres.
    pub const MAX_RADIUS: f32 = 2048.0;

    /// Create a shadowed lamp with a given radius in metres and linear colour.
    #[must_use]
    pub fn new(radius: f32, color: LinearRgba) -> Self {
        Self {
            color,
            radius,
            ..Self::default()
        }
    }
}

impl Default for PointLight {
    fn default() -> Self {
        Self {
            color: LinearRgba::rgb(1.0, 1.0, 1.0),
            radius: 5.0,
            height: 2.5,
            intensity: 2.0,
            shadows: true,
        }
    }
}
