use bevy::prelude::*;

use crate::components::PointLight;

/// One visible lamp awaiting atlas placement.
pub(crate) struct Candidate {
    pub(crate) light_entity: Entity,

    /// Ignore casters belonging to this owner during shadow projection.
    pub(crate) excluded_owner: Option<Entity>,

    pub(crate) priority: i16,
    pub(crate) light: PointLight,
    pub(crate) world_position: Vec2,
    pub(crate) instance: [f32; 12],

    /// The Morton-order offset counts texels from the start of the atlas.
    pub(crate) tile_offset: Option<u32>,
    pub(crate) requested_size: u16,
    pub(crate) tile_size: u16,
}
