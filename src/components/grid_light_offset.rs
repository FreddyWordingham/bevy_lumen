use bevy::prelude::*;

/// Offset the gameplay emission cell in world coordinates.
///
/// Applied after flooring the point light's world position.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct GridLightOffset(pub IVec2);
