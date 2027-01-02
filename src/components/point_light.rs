use bevy::prelude::*;

/// A radial light centred at the entity's world XY position.
///
/// Height is measured from the ground, independently of sprite sorting on Z.
/// Add [`crate::GridLight`] to opt into gameplay illumination.
/// Add [`crate::LightFlicker`] to vary the rendered intensity over time.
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

    /// Allow this light's own casters to block it during rendering.
    /// Defaults to `true`.
    /// Set to `false` to ignore casters on this entity or sharing its [`crate::ShadowOwner`].
    /// This setting has no effect when `shadows` is `false`.
    pub self_occlusion: bool,
}

impl Default for PointLight {
    fn default() -> Self {
        Self {
            color: LinearRgba::rgb(1.0, 1.0, 1.0),
            radius: 5.0,
            height: 2.5,
            intensity: 2.0,
            shadows: true,
            self_occlusion: true,
        }
    }
}

impl PointLight {
    /// Maximum rendered radius in metres.
    pub const MAX_RADIUS: f32 = 2048.0;
}
