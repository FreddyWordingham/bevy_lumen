use bevy::{ecs::entity::EntityHashMap, prelude::*};

use crate::types::{CachedShadow, OverflowProbe};

type AtlasReport = ([usize; 6], usize, usize, usize, usize);

#[derive(Default)]
pub(crate) struct AtlasState {
    /// Previous requested resolutions for hysteresis.
    pub(crate) requested_sizes: EntityHashMap<u16>,
    /// Persistent shadow geometry and tile ownership.
    pub(crate) shadow_cache: EntityHashMap<CachedShadow>,
    /// One reusable blocker test per overflow position in priority order.
    pub(crate) overflow_probes: Vec<OverflowProbe>,
    /// Number of shadow projections generated this frame.
    pub(crate) projection_count: usize,
    /// Number of atlas tiles requiring a redraw.
    pub(crate) redraw_count: usize,
    /// Number of mask vertices before the optional clearing quads.
    pub(crate) shadow_vertex_count: usize,
    /// The draw pass still needs to encode the prepared tiles.
    pub(crate) redraw_pending: bool,
    /// Previous diagnostic report.
    pub(crate) last_report: Option<AtlasReport>,
}
