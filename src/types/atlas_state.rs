use bevy::ecs::entity::EntityHashMap;

#[derive(Default)]
pub(crate) struct AtlasState {
    pub(crate) previous: EntityHashMap<u16>,
    pub(crate) last: Option<([usize; 6], usize)>,
}
