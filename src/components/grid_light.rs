use bevy::prelude::*;

/// Opt a point light into gameplay illumination.
#[derive(Component, Clone, Copy, Debug)]
pub struct GridLight {
    /// Stable simulation identifier.
    pub id: u32,

    /// Explicit gameplay power.
    ///
    /// None follows the PointLight intensity.
    pub power: Option<f32>,
}

impl GridLight {
    /// Use an independent gameplay intensity.
    #[must_use]
    pub const fn new(id: u32, power: f32) -> Self {
        Self { id, power: Some(power) }
    }

    /// Follow the visual point light's intensity.
    #[must_use]
    pub const fn follow_intensity(id: u32) -> Self {
        Self { id, power: None }
    }
}
