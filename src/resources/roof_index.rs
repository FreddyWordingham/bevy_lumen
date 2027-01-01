use bevy::prelude::*;

use crate::{components::Roof, types::Layer};

struct Patch {
    polygon: Vec<Vec2>,
    coverage: f32,
}

/// The plugin refreshes world-space roof outlines in [`crate::LumenPostUpdateSet::SyncCasters`].
#[derive(Resource, Default)]
pub struct RoofIndex {
    patches: Layer<Patch>,
}

impl RoofIndex {
    pub(crate) fn sync(&mut self, entity: Entity, current_roof: Option<(&Roof, &GlobalTransform)>) {
        if let Some((roof, transform)) = current_roof
            && roof.coverage.is_finite()
            && roof.coverage > 0.0
            && let Some(polygon) = roof.shape.world_outline(transform)
        {
            let roof_bounds = bounds(&polygon);
            let patch = Patch {
                polygon,
                coverage: roof.coverage.min(1.0),
            };
            self.patches.insert(entity, patch, roof_bounds);
        } else {
            self.patches.remove(entity);
        }
    }

    /// Visit roof outlines intersecting an area.
    pub(crate) fn visit(&self, area: Rect, mut visit: impl FnMut(&[Vec2], f32)) {
        self.patches.visit(area, |_, entry| {
            visit(&entry.geometry.polygon, entry.geometry.coverage);
        });
    }

    /// Return the greatest roof coverage at a world XY position, including boundary points.
    ///
    /// Invalid coordinates and positions outside all roofs return zero.
    #[must_use]
    pub fn coverage_at(&self, point: Vec2) -> f32 {
        let mut strongest_coverage = 0.0;
        self.visit(Rect { min: point, max: point }, |vertices, coverage| {
            // A point inside the convex outline lies on or to the left of each directed edge.
            if coverage > strongest_coverage
                && vertices
                    .iter()
                    .zip(vertices.iter().cycle().skip(1))
                    .all(|(&start, &end)| (end - start).perp_dot(point - start) >= 0.0)
            {
                strongest_coverage = coverage;
            }
        });

        strongest_coverage
    }
}

fn bounds(points: &[Vec2]) -> Rect {
    points.iter().fold(Rect::EMPTY, |bounds, &point| bounds.union_point(point))
}
