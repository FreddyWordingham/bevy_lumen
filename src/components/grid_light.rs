use bevy::prelude::*;

/// Opt a point light into gameplay illumination.
///
/// IDs must be unique within a grid, including manually managed lights.
///
/// Duplicate ECS IDs are suppressed.
/// A manual light already using an ID retains it when a tagged lamp first appears.
#[derive(Component, Clone, Copy, Debug)]
pub struct GridLight {
    /// Stable simulation identifier.
    pub id: u32,

    /// Explicit gameplay power.
    ///
    /// `None` follows raw [`crate::PointLight::intensity`], independent of colour and sky multipliers.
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
