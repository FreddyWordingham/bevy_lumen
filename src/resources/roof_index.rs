use bevy::prelude::*;

use crate::{components::Roof, types::Layer};

struct Patch {
    polygon: Vec<Vec2>,
    coverage: f32,
}

/// Cached world-space roof outlines.
///
/// Updated after transform propagation in
/// [`crate::LumenPostUpdateSet::SyncCasters`].
#[derive(Resource, Default)]
pub struct RoofIndex {
    patches: Layer<Patch>,
}

impl RoofIndex {
    pub(crate) fn sync(&mut self, id: Entity, current: Option<(&Roof, &GlobalTransform)>) {
        if let Some((roof, transform)) = current
            && roof.coverage.is_finite()
            && roof.coverage > 0.0
            && let Some(polygon) = roof.shape.world_outline(transform)
        {
            let area = bounds(&polygon);

            let patch = Patch {
                polygon,
                coverage: roof.coverage.min(1.0),
            };

            self.patches.insert(id, patch, area);
        } else {
            self.patches.remove(id);
        }
    }

    /// Visit roof outlines intersecting an area.
    pub(crate) fn visit(&self, area: Rect, mut visit: impl FnMut(&[Vec2], f32)) {
        self.patches.visit(area, |_, entry| {
            visit(&entry.fp.polygon, entry.fp.coverage);
        });
    }

    /// Greatest roof coverage at a world XY position,
    /// including boundary points.
    ///
    /// A position outside all roofs or with invalid
    /// coordinates returns zero.
    #[must_use]
    pub fn coverage_at(&self, point: Vec2) -> f32 {
        let mut result = 0.0;

        self.visit(Rect { min: point, max: point }, |v, coverage| {
            if coverage > result
                && v.iter()
                    .zip(v.iter().cycle().skip(1))
                    .all(|(&a, &b)| (b - a).perp_dot(point - a) >= 0.0)
            {
                result = coverage;
            }
        });

        result
    }
}

fn bounds(points: &[Vec2]) -> Rect {
    points.iter().fold(Rect::EMPTY, |r, &p| r.union_point(p))
}
