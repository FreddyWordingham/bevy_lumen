use bevy::prelude::*;

/// A convex world-space outline, always counterclockwise.
#[derive(Clone, Debug)]
pub struct ShadowFootprint {
    pub(crate) points: Vec<Vec2>,
    pub(crate) base: f32,
    pub(crate) top: f32,
}

impl ShadowFootprint {
    /// Bottom elevation in metres above the ground.
    #[must_use]
    pub const fn base_height(&self) -> f32 {
        self.base
    }

    /// Top elevation in metres above the ground.
    #[must_use]
    pub const fn top_height(&self) -> f32 {
        self.top
    }

    /// The counterclockwise vertices of the footprint.
    #[must_use]
    pub fn vertices(&self) -> &[Vec2] {
        &self.points
    }
}
