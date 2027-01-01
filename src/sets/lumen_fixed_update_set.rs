use bevy::prelude::*;

/// Scheduling points for gameplay lighting in [`FixedUpdate`].
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LumenFixedUpdateSet {
    /// Synchronise tagged point lights with the illumination grid.
    ///
    /// Systems responsible for movement, power and lighting configuration should run before this set.
    Sync,

    /// Commit staged illumination changes.
    ///
    /// Supply the map visibility callbacks in a system in this set.
    /// Call [`crate::IlluminationGrid::flush`] or [`crate::IlluminationGrid::flush_budgeted`] once per tick.
    ///
    /// Systems querying illumination should run after this set.
    Commit,
}
