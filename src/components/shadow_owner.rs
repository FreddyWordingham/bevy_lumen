use bevy::prelude::*;

/// Use the same identity for separate visual and
/// caster entities.
///
/// Without an owner, an entity owns itself.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShadowOwner(#[entities] pub Entity);
