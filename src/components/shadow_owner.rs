use bevy::prelude::*;

/// Share one shadow identity across sprites, point lights and shadow casters.
///
/// An entity without this component owns itself.
/// Assign the same owner explicitly to related entities, including children.
/// Ownership follows one link and does not traverse the parent hierarchy.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShadowOwner(#[entities] pub Entity);
