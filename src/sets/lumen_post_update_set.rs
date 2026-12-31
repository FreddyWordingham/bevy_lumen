use bevy::prelude::*;

/// Scheduling points for visual lighting in `PostUpdate`.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LumenPostUpdateSet {
    /// Synchronise shadow casters and roofs with their spatial indices.
    ///
    /// Both indices are ready for readers after this set.
    SyncCasters,
}
