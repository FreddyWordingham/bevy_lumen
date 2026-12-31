use bevy::prelude::*;

/// A convex world-space outline, always counterclockwise.
#[derive(Clone, Debug)]
pub struct ShadowFootprint {
    pub(crate) points: Vec<Vec2>,
    pub(crate) base: f32,
    pub(crate) top: f32,
}

impl ShadowFootprint {
    /// The counterclockwise vertices of the footprint.
    #[must_use]
    pub fn vertices(&self) -> &[Vec2] {
        &self.points
    }
}
