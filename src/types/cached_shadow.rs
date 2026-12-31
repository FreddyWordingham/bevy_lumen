use std::mem;

use bevy::{ecs::entity::EntityHashMap, prelude::*};

use crate::types::{Candidate, ShadowFootprint, ShadowMesh};

/// One caster as seen by one light.
///
/// Only the outline and heights affect projection.
#[derive(Default)]
struct Part {
    outline: Vec<Vec2>,
    heights: Vec2,
    opacity: f32,
    vertices: Vec<Vec2>,
    seen: bool,
}

#[derive(Default)]
pub(crate) struct CachedShadow {
    source: Vec4,
    parts: EntityHashMap<Part>,
    pub(crate) slot: Option<(u32, u16)>,
    pub(crate) dirty: bool,
}

impl CachedShadow {
    /// Moving the emitter invalidates all its projections.
    pub(crate) fn begin(&mut self, lamp: &Candidate) {
        let source = vec4(lamp.pos.x, lamp.pos.y, lamp.light.radius, lamp.light.height);

        if self.source != source {
            self.source = source;

            for part in self.parts.values_mut() {
                part.outline.clear();
            }

            self.dirty = true;
        }
    }

    /// Return true if we had to project the caster.
    pub(crate) fn visit(
        &mut self,
        lamp: &Candidate,
        id: Entity,
        fp: &ShadowFootprint,
        opacity: f32,
        mesh: &mut ShadowMesh,
    ) -> bool {
        let part = self.parts.entry(id).or_default();

        part.seen = true;

        // Opacity changes require a redraw, but the
        // existing silhouette is still valid.
        if part.opacity.to_bits() != opacity.to_bits() {
            part.opacity = opacity;

            self.dirty = true;
        }

        let heights = vec2(fp.base, fp.top);

        // Reuse the existing projection when the
        // geometrical inputs are unchanged.
        if part.heights == heights && part.outline == fp.points {
            return false;
        }

        part.heights = heights;

        part.outline.clone_from(&fp.points);

        mesh.clear();

        mesh.point(fp, &lamp.light, lamp.pos);

        part.vertices.clear();

        part.vertices
            .extend(mesh.triangles.iter().flatten().map(|&p| (p - lamp.pos) / lamp.light.radius));

        self.dirty = true;

        true
    }

    /// Removing a caster or moving it out of range
    /// erases its old shadow.
    pub(crate) fn finish(&mut self) -> bool {
        let before = self.parts.len();

        self.parts.retain(|_, part| mem::take(&mut part.seen));

        self.dirty |= before != self.parts.len();

        self.parts.values().any(|part| !part.vertices.is_empty())
    }

    pub(crate) fn vertices(&self) -> impl Iterator<Item = (Vec2, f32)> + '_ {
        self.parts
            .values()
            .flat_map(|part| part.vertices.iter().map(|&p| (p, part.opacity)))
    }
}
