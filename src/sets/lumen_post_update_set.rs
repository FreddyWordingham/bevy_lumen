use bevy::prelude::*;

/// Scheduling points for visual lighting in `PostUpdate`.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LumenPostUpdateSet {
    /// Synchronise shadow casters with the spatial index.
    ///
    /// The shadow index is ready for readers after this set.
    SyncCasters,
}
