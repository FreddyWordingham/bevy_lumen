use bevy::ecs::entity::EntityHashMap;

use crate::types::CachedShadow;

#[derive(Default)]
pub(crate) struct AtlasState {
    /// Previous requested resolutions for hysteresis.
    pub(crate) previous: EntityHashMap<u16>,
    /// Persistent shadow geometry and tile ownership.
    pub(crate) lights: EntityHashMap<CachedShadow>,
    /// Number of shadow projections generated this frame.
    pub(crate) projected: usize,
    /// Number of atlas tiles requiring a redraw.
    pub(crate) redrawn: usize,
    /// Number of mask vertices before the optional clearing quads.
    pub(crate) split: usize,
    /// Extraction prepared new contents that draw has yet to encode.
    pub(crate) pending: bool,
    /// Previous diagnostic report.
    pub(crate) last: Option<([usize; 6], usize, usize, usize)>,
}
