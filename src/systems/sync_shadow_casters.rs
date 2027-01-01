use bevy::{
    ecs::{entity::EntityHashSet, entity_disabling::Disabled, query::Allow},
    prelude::*,
};

use crate::{components::ShadowCaster, resources::ShadowIndex};

type ChangedShadowCaster = (
    With<ShadowCaster>,
    Allow<Disabled>,
    Or<(Changed<ShadowCaster>, Changed<GlobalTransform>, Added<Disabled>)>,
);

/// Synchronise changed shadow casters with the spatial index.
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn sync_shadow_casters(
    mut shadow_index: ResMut<ShadowIndex>,
    changed_casters: Query<Entity, ChangedShadowCaster>,
    casters: Query<(&ShadowCaster, &GlobalTransform)>,
    mut removed_casters: RemovedComponents<ShadowCaster>,
    mut removed_transforms: RemovedComponents<GlobalTransform>,
    mut reenabled_entities: RemovedComponents<Disabled>,
    mut dirty_entities: Local<EntityHashSet>,
) {
    dirty_entities.extend(changed_casters.iter());
    dirty_entities.extend(removed_casters.read());
    dirty_entities.extend(removed_transforms.read());
    dirty_entities.extend(reenabled_entities.read());

    // Reset diagnostic information without marking the entire resource changed on an idle frame.
    shadow_index.bypass_change_detection().rebuilt = 0;

    for entity in dirty_entities.drain() {
        shadow_index.sync(entity, casters.get(entity).ok());
    }
}
