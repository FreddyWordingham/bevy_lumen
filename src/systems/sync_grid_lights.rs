use std::{collections::HashSet, mem};

use bevy::prelude::*;

use crate::{GridLight, GridLightOffset, IlluminationGrid, PointLight};

type LightIds = HashSet<u32>;

/// Synchronise tagged point lights with the gameplay grid.
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn sync_grid_lights(
    transforms: TransformHelper,
    mut illumination_grid: ResMut<IlluminationGrid>,
    tagged_lights: Query<(Entity, &GridLight, &PointLight, Option<&GridLightOffset>)>,
    mut seen_light_ids: Local<LightIds>,
) {
    let previous_light_ids = mem::take(&mut illumination_grid.synced_light_ids);
    seen_light_ids.clear();

    for (entity, grid_light, point_light, offset) in &tagged_lights {
        let light_id = grid_light.id;

        // Suppress contributions from all entities sharing a duplicate ID.
        if seen_light_ids.contains(&light_id) {
            illumination_grid.remove_light(light_id);
            continue;
        }

        // Preserve pre-existing manually managed lights.
        if !previous_light_ids.contains(&light_id) && illumination_grid.has_light(light_id) {
            continue;
        }
        seen_light_ids.insert(light_id);

        // Sample the current hierarchy before Bevy propagates transforms in PostUpdate.
        let emission_cell = transforms.compute_global_transform(entity).ok().and_then(|transform| {
            let position = transform.translation().xy().floor();
            if !position.is_finite() || position.min_element() < -2_147_483_648.0 || position.max_element() >= 2_147_483_648.0 {
                return None;
            }

            position.as_ivec2().checked_add(offset.copied().unwrap_or_default().0)
        });

        let power = grid_light.power.unwrap_or(point_light.intensity);
        if emission_cell.is_none_or(|cell| {
            illumination_grid
                .set_light(light_id, cell, point_light.radius, power)
                .is_err()
        }) {
            illumination_grid.remove_light(light_id);
        }
    }

    // Remove lights that disappeared or became disabled since the last tick.
    for &light_id in previous_light_ids.difference(&seen_light_ids) {
        illumination_grid.remove_light(light_id);
    }

    // Keep ownership on the grid and reuse the previous set as scratch space next tick.
    illumination_grid.synced_light_ids = mem::replace(&mut *seen_light_ids, previous_light_ids);
}
