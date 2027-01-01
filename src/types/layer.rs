use std::collections::HashMap;

use bevy::{ecs::entity::EntityHashMap, prelude::*};

use crate::types::{Cached, Span};

/// Index geometry by entity and by the cells its bounds overlap.
pub(crate) struct Layer<Geometry> {
    entries: EntityHashMap<Cached<Geometry>>,
    entities_by_cell: HashMap<IVec2, Vec<Entity>>,
    oversized_entities: Vec<Entity>,
}

impl<Geometry> Default for Layer<Geometry> {
    fn default() -> Self {
        Self {
            entries: default(),
            entities_by_cell: default(),
            oversized_entities: default(),
        }
    }
}

impl<Geometry> Layer<Geometry> {
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    /// Remove an entry and all its spatial references.
    pub(crate) fn remove(&mut self, entity: Entity) {
        let Some(previous_entry) = self.entries.remove(&entity) else {
            return;
        };

        if previous_entry.span.large() {
            self.oversized_entities.retain(|&candidate| candidate != entity);
            return;
        }

        for cell in previous_entry.span.cells() {
            if let Some(occupants) = self.entities_by_cell.get_mut(&cell) {
                occupants.retain(|&candidate| candidate != entity);
                if occupants.is_empty() {
                    self.entities_by_cell.remove(&cell);
                }
            }
        }
    }

    /// Insert or update cached geometry.
    pub(crate) fn insert(&mut self, entity: Entity, geometry: Geometry, bounds: Rect) {
        let span = Span::new(bounds);

        // Update cell membership only when the occupied range changes.
        if self.entries.get(&entity).is_none_or(|entry| entry.span != span) {
            self.remove(entity);

            if span.large() {
                self.oversized_entities.push(entity);
            } else {
                for cell in span.cells() {
                    self.entities_by_cell.entry(cell).or_default().push(entity);
                }
            }
        }

        self.entries.insert(entity, Cached { geometry, bounds, span });
    }

    /// Visit each intersecting entry exactly once.
    pub(crate) fn visit(&self, area: Rect, mut visit: impl FnMut(Entity, &Cached<Geometry>)) {
        if !area.min.is_finite() || !area.max.is_finite() || !area.min.cmple(area.max).all() {
            return;
        }

        let query_span = Span::new(area);
        let mut visit_if_overlapping = |entity, entry: &Cached<Geometry>| {
            let bounds = entry.bounds;
            if bounds.min.cmple(area.max).all() && area.min.cmple(bounds.max).all() {
                visit(entity, entry);
            }
        };

        // For a very large query, scanning the cached entries costs less than visiting each cell.
        if query_span.large() {
            for (&entity, entry) in &self.entries {
                visit_if_overlapping(entity, entry);
            }
            return;
        }

        for cell in query_span.cells() {
            let Some(occupants) = self.entities_by_cell.get(&cell) else {
                continue;
            };

            for &entity in occupants {
                let entry = &self.entries[&entity];

                // Visit only the lower-left cell shared by the two spans to avoid duplicate results.
                if cell == query_span.min_cell.max(entry.span.min_cell) {
                    visit_if_overlapping(entity, entry);
                }
            }
        }

        // Oversized entries have no per-cell references.
        for &entity in &self.oversized_entities {
            visit_if_overlapping(entity, &self.entries[&entity]);
        }
    }
}
