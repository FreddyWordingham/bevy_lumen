use bevy::{ecs::entity::EntityHashMap, prelude::*};

use crate::types::{CachedShadow, OverflowProbe};

type AtlasReport = ([usize; 6], usize, usize, usize, usize);

#[derive(Default)]
pub(crate) struct AtlasState {
    /// Previous requested resolutions for hysteresis.
    pub(crate) previous: EntityHashMap<u16>,
    /// Persistent shadow geometry and tile ownership.
    pub(crate) lights: EntityHashMap<CachedShadow>,
    /// One reusable blocker test per overflow position in priority order.
    pub(crate) probes: Vec<OverflowProbe>,
    /// Number of shadow projections generated this frame.
    pub(crate) projected: usize,
    /// Number of atlas tiles requiring a redraw.
    pub(crate) redrawn: usize,
    /// Number of mask vertices before the optional clearing quads.
    pub(crate) split: usize,
    /// Extraction prepared new contents that draw has yet to encode.
    pub(crate) pending: bool,
    /// Previous diagnostic report.
    pub(crate) last: Option<AtlasReport>,
}
