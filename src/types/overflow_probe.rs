use bevy::prelude::*;

use crate::types::{Candidate, ShadowFootprint, ShadowMesh};

/// A single previously confirmed blocker for an overflow candidate.
/// Reuse requires an exact match among the current spatial query results.
#[derive(Default)]
pub(crate) struct OverflowProbe {
    light_geometry: Vec4,
    caster_heights: Vec2,
    outline: Vec<Vec2>,
}

impl OverflowProbe {
    pub(crate) fn blocks(
        &mut self,
        lamp: &Candidate,
        footprint: &ShadowFootprint,
        shadow_mesh: &mut ShadowMesh,
        projection_count: &mut usize,
    ) -> bool {
        let light_geometry = vec4(
            lamp.world_position.x,
            lamp.world_position.y,
            lamp.light.radius,
            lamp.light.height,
        );
        let caster_heights = vec2(footprint.base_height, footprint.top_height);

        if self.light_geometry == light_geometry && self.caster_heights == caster_heights && self.outline == footprint.vertices
        {
            return true;
        }

        shadow_mesh.clear();
        shadow_mesh.point(footprint, &lamp.light, lamp.world_position);
        *projection_count += 1;

        if shadow_mesh.triangles.is_empty() {
            return false;
        }

        self.light_geometry = light_geometry;
        self.caster_heights = caster_heights;
        self.outline.clone_from(&footprint.vertices);

        true
    }
}
