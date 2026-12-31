use bevy::prelude::*;

/// Higher values win admission and upgrades within each resolution tier.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct ShadowPriority(pub i16);
