use bevy::{
    ecs::{entity::EntityHashSet, entity_disabling::Disabled, query::Allow},
    prelude::*,
};

use crate::{components::Roof, resources::RoofIndex};

type Dirty = (
    With<Roof>,
    Allow<Disabled>,
    Or<(Changed<Roof>, Changed<GlobalTransform>, Added<Disabled>)>,
);

/// Synchronise changed roofs with the spatial index.
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn sync_roofs(
    mut roof_index: ResMut<RoofIndex>,
    changed_q: Query<Entity, Dirty>,
    current_q: Query<(&Roof, &GlobalTransform)>,
    mut removed: RemovedComponents<Roof>,
    mut unplaced: RemovedComponents<GlobalTransform>,
    mut enabled: RemovedComponents<Disabled>,
    mut dirty: Local<EntityHashSet>,
) {
    dirty.extend(changed_q.iter());

    dirty.extend(removed.read());
    dirty.extend(unplaced.read());
    dirty.extend(enabled.read());

    for id in dirty.drain() {
        roof_index.sync(id, current_q.get(id).ok());
    }
}
