use bevy::prelude::*;

#[derive(Component, Clone, Copy, Debug)]
#[require(Transform)]
pub struct PointLight {
    /// Linear RGB, alpha ignored.
    pub color: LinearRgba,
    /// Cutoff distance in metres, in (0, 2048].
    pub radius: f32,
    /// Emitter elevation in metres. Must be positive to cast shadows.
    pub height: f32,
    /// Linear energy multiplier. Set to zero to turn off the emitter.
    pub intensity: f32,
    /// False explicitly allows this light to pass through all occluders.
    pub shadows: bool,
}

impl PointLight {
    /// Maximum rendered radius in metres.
    pub const MAX_RADIUS: f32 = 2048.0;

    /// Create a shadowed lamp with a given radius in metres and linear colour.
    pub fn new(radius: f32, color: LinearRgba) -> Self {
        Self {
            radius,
            color,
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
