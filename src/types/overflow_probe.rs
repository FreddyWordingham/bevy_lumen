use bevy::prelude::*;

use crate::types::{Candidate, ShadowFootprint, ShadowMesh};

/// A single previously confirmed blocker for an overflow candidate.
/// Reuse requires an exact match among the current spatial query results.
#[derive(Default)]
pub(crate) struct OverflowProbe {
    source: Vec4,
    heights: Vec2,
    outline: Vec<Vec2>,
}

impl OverflowProbe {
    pub(crate) fn blocks(
        &mut self,
        lamp: &Candidate,
        fp: &ShadowFootprint,
        mesh: &mut ShadowMesh,
        projected: &mut usize,
    ) -> bool {
        let source = vec4(lamp.pos.x, lamp.pos.y, lamp.light.radius, lamp.light.height);
        let heights = vec2(fp.base, fp.top);
        if self.source == source && self.heights == heights && self.outline == fp.points {
            return true;
        }

        mesh.clear();
        mesh.point(fp, &lamp.light, lamp.pos);
        *projected += 1;
        if mesh.triangles.is_empty() {
            return false;
        }

        self.source = source;
        self.heights = heights;
        self.outline.clone_from(&fp.points);
        true
    }
}
