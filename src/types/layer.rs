use std::collections::HashMap;

use bevy::{ecs::entity::EntityHashMap, prelude::*};

use crate::types::{Cached, Span};

pub(crate) struct Layer<T> {
    entries: EntityHashMap<Cached<T>>,
    cells: HashMap<IVec2, Vec<Entity>>,
    oversized: Vec<Entity>,
}

impl<T> Default for Layer<T> {
    fn default() -> Self {
        Self {
            entries: default(),
            cells: default(),
            oversized: default(),
        }
    }
}

impl<T> Layer<T> {
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    /// Remove an entry and all its spatial references.
    pub(crate) fn remove(&mut self, id: Entity) {
        let Some(old) = self.entries.remove(&id) else {
            return;
        };

        if old.span.large() {
            self.oversized.retain(|&e| e != id);
            return;
        }

        for cell in old.span.cells() {
            if let Some(ids) = self.cells.get_mut(&cell) {
                ids.retain(|&e| e != id);

                if ids.is_empty() {
                    self.cells.remove(&cell);
                }
            }
        }
    }

    /// Insert or update cached geometry.
    pub(crate) fn insert(&mut self, id: Entity, fp: T, bounds: Rect) {
        let span = Span::new(bounds);

        // Only update cell membership when the occupied
        // range of cells changes.
        if self.entries.get(&id).is_none_or(|old| old.span != span) {
            self.remove(id);

            if span.large() {
                self.oversized.push(id);
            } else {
                for cell in span.cells() {
                    self.cells.entry(cell).or_default().push(id);
                }
            }
        }

        self.entries.insert(id, Cached { fp, bounds, span });
    }

    /// Visit each intersecting entry exactly once.
    pub(crate) fn visit(&self, area: Rect, mut visit: impl FnMut(Entity, &Cached<T>)) {
        if !area.min.is_finite() || !area.max.is_finite() || !area.min.cmple(area.max).all() {
            return;
        }

        let span = Span::new(area);

        let mut emit = |id, entry: &Cached<T>| {
            let b = entry.bounds;

            if b.min.cmple(area.max).all() && area.min.cmple(b.max).all() {
                visit(id, entry);
            }
        };

        // Very large queries are cheaper to resolve
        // by scanning the cached entries.
        if span.large() {
            for (&id, entry) in &self.entries {
                emit(id, entry);
            }

            return;
        }

        for cell in span.cells() {
            let Some(ids) = self.cells.get(&cell) else {
                continue;
            };

            for &id in ids {
                let entry = &self.entries[&id];

                // Only the lower-left shared cell
                // may emit this entry.
                if cell == span.lo.max(entry.span.lo) {
                    emit(id, entry);
                }
            }
        }

        // Oversized entries are stored separately.
        for &id in &self.oversized {
            emit(id, &self.entries[&id]);
        }
    }
}
