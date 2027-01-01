use bevy::prelude::*;

/// A convex world-space outline, always counterclockwise.
#[derive(Clone, Debug)]
pub struct ShadowFootprint {
    pub(crate) vertices: Vec<Vec2>,
    pub(crate) base_height: f32,
    pub(crate) top_height: f32,
}

impl ShadowFootprint {
    /// Bottom elevation in metres above the ground.
    #[must_use]
    pub const fn base_height(&self) -> f32 {
        self.base_height
    }

    /// Top elevation in metres above the ground.
    #[must_use]
    pub const fn top_height(&self) -> f32 {
        self.top_height
    }

    /// The counterclockwise vertices of the footprint.
    #[must_use]
    pub fn vertices(&self) -> &[Vec2] {
        &self.vertices
    }
}
