use bevy::prelude::*;

use crate::OccluderShape;

/// Overhead cover in the local XY plane.
///
/// The transform's Z does not set a ceiling height.
///
/// A roof changes sky lighting for every camera.
/// It needs no sprite and blocks no lamps.
///
/// Overlapping roofs use the greatest coverage.
/// Remove the component to uncover an area.
#[derive(Component, Clone, Debug)]
#[require(Transform)]
pub struct Roof {
    /// Local outline in metres.
    ///
    /// Polygons use their convex hull.
    pub shape: OccluderShape,

    /// Sky occlusion.
    ///
    /// Zero is open and one is fully indoors.
    /// Finite values are clamped to this range.
    /// Non-finite values disable the roof.
    pub coverage: f32,
}

impl Roof {
    /// Create a roof with full coverage.
    #[must_use]
    pub const fn new(shape: OccluderShape) -> Self {
        Self { shape, coverage: 1.0 }
    }

    /// Set coverage, where zero is open and one is fully covered.
    #[must_use]
    pub const fn with_coverage(mut self, coverage: f32) -> Self {
        self.coverage = coverage;

        self
    }
}
