use bevy::prelude::*;

/// Opt a foreground sprite into owner-aware lighting.
///
/// Heights are world metres.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub enum ShadowReceiver {
    /// Evaluate each pixel on the ground plane.
    #[default]
    Surface,

    /// Use a single sample at the transform origin or the optional light anchor.
    Anchored,

    /// A two-sided surface.
    ///
    /// Lights above and below it can contribute.
    Elevated {
        /// Elevation in metres above the ground.
        height: f32,
    },

    /// A horizontal top face.
    ///
    /// Ignore lamps below the surface.
    Top {
        /// Elevation in metres above the ground.
        height: f32,
    },

    /// Receive light and falloff without any cast shadows.
    NoShadows,
}
