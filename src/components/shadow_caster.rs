use bevy::prelude::*;

use crate::types::{OccluderShape, ShadowFootprint, ShadowMobility};

/// An object capable of casting shadows onto the ground.
#[derive(Component, Clone, Debug)]
#[require(Transform)]
pub struct ShadowCaster {
    /// Local-space footprint of the object.
    pub shape: OccluderShape,
    /// Position and orientation of the footprint relative to the entity.
    pub local_transform: Isometry2d,
    /// Base height, in metres.
    pub base_height: f32,
    /// Top above the ground, in metres.
    pub top_height: f32,
    /// Shadow opacity in the range 0.0 to 1.0.
    pub opacity: f32,
    /// Expected frequency of movement.
    pub mobility: ShadowMobility,
}

impl Default for ShadowCaster {
    fn default() -> Self {
        Self {
            shape: OccluderShape::Rect(Vec2::ONE),
            local_transform: Isometry2d::IDENTITY,
            base_height: 0.0,
            top_height: 1.0,
            opacity: 1.0,
            mobility: ShadowMobility::Static,
        }
    }
}

impl ShadowCaster {
    /// Project the local footprint into world XY.
    ///
    /// Returns `None` for invalid heights, invalid transforms or collapsed outlines.
    #[must_use]
    pub fn footprint(&self, transform: &GlobalTransform) -> Option<ShadowFootprint> {
        let local = self.local_transform;

        if !local.translation.is_finite()
            || !local.rotation.is_normalized()
            || !self.base_height.is_finite()
            || !self.top_height.is_finite()
            || self.base_height < 0.0
            || self.base_height >= self.top_height
        {
            return None;
        }

        let footprint_transform = if local == Isometry2d::IDENTITY {
            *transform
        } else {
            let translation = local.translation.extend(0.0);
            let rotation = Quat::from_rotation_z(local.rotation.as_radians());

            transform.mul_transform(Transform::from_translation(translation).with_rotation(rotation))
        };

        Some(ShadowFootprint {
            vertices: self.shape.world_outline(&footprint_transform)?,
            base_height: self.base_height,
            top_height: self.top_height,
        })
    }
}
