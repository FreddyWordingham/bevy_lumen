use std::{collections::HashSet, mem};

use bevy::prelude::*;

use crate::{GridLight, GridLightOffset, IlluminationGrid, PointLight};

type LightIds = HashSet<u32>;

/// Synchronise tagged point lights with the gameplay grid.
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn sync_grid_lights(
    transforms: TransformHelper,
    mut illumination_grid: ResMut<IlluminationGrid>,
    light_q: Query<(Entity, &GridLight, &PointLight, Option<&GridLightOffset>)>,
    mut seen: Local<LightIds>,
) {
    let previous = mem::take(&mut illumination_grid.synced);

    seen.clear();

    for (entity, tag, light, offset) in &light_q {
        let id = tag.id;

        // A duplicate ID is ambiguous.
        // Suppress its contribution.
        if seen.contains(&id) {
            illumination_grid.remove_light(id);
            continue;
        }

        // Preserve pre-existing manually managed lights.
        if !previous.contains(&id) && illumination_grid.has_light(id) {
            continue;
        }

        seen.insert(id);

        let cell = transforms.compute_global_transform(entity).ok().and_then(|t| {
            let xy = t.translation().xy().floor();

            if !xy.is_finite() || xy.min_element() < -2_147_483_648.0 || xy.max_element() >= 2_147_483_648.0 {
                return None;
            }

            xy.as_ivec2().checked_add(offset.copied().unwrap_or_default().0)
        });

        let power = tag.power.unwrap_or(light.intensity);

        if cell.is_none_or(|p| illumination_grid.set_light(id, p, light.radius, power).is_err()) {
            illumination_grid.remove_light(id);
        }
    }

    // Previously synchronised lights that were not seen this tick have been removed or disabled.
    for &id in previous.difference(&seen) {
        illumination_grid.remove_light(id);
    }

    illumination_grid.synced = mem::replace(&mut *seen, previous);
}
