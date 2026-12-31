use bevy::{
    ecs::{entity::EntityHashSet, entity_disabling::Disabled, query::Allow},
    prelude::*,
};

use crate::{components::ShadowCaster, resources::ShadowIndex};

type Dirty = (
    With<ShadowCaster>,
    Allow<Disabled>,
    Or<(Changed<ShadowCaster>, Changed<GlobalTransform>, Added<Disabled>)>,
);

/// Synchronise changed shadow casters with the spatial index.
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn sync_shadow_casters(
    mut index: ResMut<ShadowIndex>,
    changed: Query<Entity, Dirty>,
    current: Query<(&ShadowCaster, &GlobalTransform)>,
    mut removed: RemovedComponents<ShadowCaster>,
    mut unplaced: RemovedComponents<GlobalTransform>,
    mut enabled: RemovedComponents<Disabled>,
    mut dirty: Local<EntityHashSet>,
) {
    dirty.extend(changed.iter());

    dirty.extend(removed.read());
    dirty.extend(unplaced.read());
    dirty.extend(enabled.read());

    // Reset diagnostic information without marking the entire resource changed on an idle frame.
    index.bypass_change_detection().rebuilt = 0;

    for id in dirty.drain() {
        index.sync(id, current.get(id).ok());
    }
}
