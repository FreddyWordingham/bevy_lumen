use bevy::{
    ecs::{entity::EntityHashSet, entity_disabling::Disabled, query::Allow},
    prelude::*,
};

use crate::{components::Roof, resources::RoofIndex};

type ChangedRoof = (
    With<Roof>,
    Allow<Disabled>,
    Or<(Changed<Roof>, Changed<GlobalTransform>, Added<Disabled>)>,
);

/// Synchronise changed roofs with the spatial index.
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn sync_roofs(
    mut roof_index: ResMut<RoofIndex>,
    changed_roofs: Query<Entity, ChangedRoof>,
    roofs: Query<(&Roof, &GlobalTransform)>,
    mut removed_roofs: RemovedComponents<Roof>,
    mut removed_transforms: RemovedComponents<GlobalTransform>,
    mut reenabled_entities: RemovedComponents<Disabled>,
    mut dirty_entities: Local<EntityHashSet>,
) {
    dirty_entities.extend(changed_roofs.iter());
    dirty_entities.extend(removed_roofs.read());
    dirty_entities.extend(removed_transforms.read());
    dirty_entities.extend(reenabled_entities.read());

    for entity in dirty_entities.drain() {
        roof_index.sync(entity, roofs.get(entity).ok());
    }
}
