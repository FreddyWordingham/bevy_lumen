use std::mem;

use bevy::{ecs::entity::EntityHashMap, prelude::*};

use crate::types::{Candidate, ShadowFootprint, ShadowMesh};

/// One caster as seen by one light.
///
/// Only the outline and heights affect projection.
#[derive(Default)]
struct CachedCaster {
    outline: Vec<Vec2>,
    caster_heights: Vec2,
    opacity: f32,
    vertices: Vec<Vec2>,
    seen_this_frame: bool,
}

#[derive(Default)]
pub(crate) struct CachedShadow {
    light_geometry: Vec4,
    casters: EntityHashMap<CachedCaster>,
    pub(crate) slot: Option<(u32, u16)>,
    pub(crate) dirty: bool,
}

impl CachedShadow {
    /// Moving the emitter invalidates all its projections.
    pub(crate) fn begin(&mut self, lamp: &Candidate) {
        let light_geometry = vec4(
            lamp.world_position.x,
            lamp.world_position.y,
            lamp.light.radius,
            lamp.light.height,
        );

        if self.light_geometry != light_geometry {
            self.light_geometry = light_geometry;

            for cached_caster in self.casters.values_mut() {
                cached_caster.outline.clear();
            }

            self.dirty = true;
        }
    }

    /// Return true if we had to project the caster.
    pub(crate) fn visit(
        &mut self,
        lamp: &Candidate,
        caster_entity: Entity,
        footprint: &ShadowFootprint,
        opacity: f32,
        shadow_mesh: &mut ShadowMesh,
    ) -> bool {
        let cached_caster = self.casters.entry(caster_entity).or_default();
        cached_caster.seen_this_frame = true;

        // Changing opacity requires a redraw but preserves the projected silhouette.
        if cached_caster.opacity.to_bits() != opacity.to_bits() {
            cached_caster.opacity = opacity;
            self.dirty = true;
        }

        let caster_heights = vec2(footprint.base_height, footprint.top_height);

        // Reuse the projection while the caster geometry stays the same.
        if cached_caster.caster_heights == caster_heights && cached_caster.outline == footprint.vertices {
            return false;
        }

        cached_caster.caster_heights = caster_heights;
        cached_caster.outline.clone_from(&footprint.vertices);

        shadow_mesh.clear();
        shadow_mesh.point(footprint, &lamp.light, lamp.world_position);

        cached_caster.vertices.clear();
        cached_caster.vertices.extend(
            shadow_mesh
                .triangles
                .iter()
                .flatten()
                .map(|&vertex| (vertex - lamp.world_position) / lamp.light.radius),
        );

        self.dirty = true;
        true
    }

    /// Removing a caster or moving it out of range erases its old shadow.
    pub(crate) fn finish(&mut self) -> bool {
        let previous_caster_count = self.casters.len();
        self.casters
            .retain(|_, cached_caster| mem::take(&mut cached_caster.seen_this_frame));
        self.dirty |= previous_caster_count != self.casters.len();
        self.casters.values().any(|cached_caster| !cached_caster.vertices.is_empty())
    }

    pub(crate) fn vertices(&self) -> impl Iterator<Item = (Vec2, f32)> + '_ {
        self.casters
            .values()
            .flat_map(|cached_caster| cached_caster.vertices.iter().map(|&vertex| (vertex, cached_caster.opacity)))
    }
}
