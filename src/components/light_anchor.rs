use bevy::prelude::*;

/// Optional local XY offset from the transform origin
/// for anchored lighting.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct LightAnchor(pub Vec2);
