use bevy::prelude::*;

use crate::types::{OccluderShape, ShadowFootprint, ShadowMobility};

/// An object capable of casting shadows onto the ground.
#[derive(Component, Clone, Debug)]
#[require(Transform)]
pub struct ShadowCaster {
    /// Local-space footprint of the object.
    pub shape: OccluderShape,
    /// Base height, in metres.
    pub base_height: f32,
    /// Top above the ground, in metres.
    pub top_height: f32,
    /// Shadow opacity in the range 0.0 to 1.0.
    pub opacity: f32,
    /// Expected frequency of movement.
    pub mobility: ShadowMobility,
}

impl ShadowCaster {
    /// Create a shadow caster with both elevations measured from the ground.
    ///
    /// A valid footprint requires finite heights satisfying `0.0 <= base_height < top_height`.
    #[must_use]
    pub const fn new(shape: OccluderShape, top_height: f32, mobility: ShadowMobility) -> Self {
        Self {
            shape,
            base_height: 0.0,
            top_height,
            opacity: 1.0,
            mobility,
        }
    }

    /// Set the bottom elevation in metres without changing the top elevation.
    #[must_use]
    pub const fn with_base_height(mut self, base_height: f32) -> Self {
        self.base_height = base_height;
        self
    }

    /// Set opacity.
    ///
    /// Rendering clamps finite values to zero through one.
    #[must_use]
    pub const fn with_opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity;
        self
    }

    /// Project local XY into world XY.
    ///
    /// Returns `None` for invalid heights, non-finite coordinates and collapsed outlines.
    #[must_use]
    pub fn footprint(&self, transform: &GlobalTransform) -> Option<ShadowFootprint> {
        if !self.base_height.is_finite()
            || !self.top_height.is_finite()
            || self.base_height < 0.0
            || self.base_height >= self.top_height
        {
            return None;
        }

        Some(ShadowFootprint {
            vertices: self.shape.world_outline(transform)?,
            base_height: self.base_height,
            top_height: self.top_height,
        })
    }
}
