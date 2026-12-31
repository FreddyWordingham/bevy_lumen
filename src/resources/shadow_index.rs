use std::collections::HashMap;

use bevy::{ecs::entity::EntityHashMap, prelude::*};

use crate::{DirectionalLight, PointLight, ShadowCaster, ShadowFootprint, ShadowMobility};

/// Width and height of a spatial cell, in metres.
const CELL: f32 = 8.0;

/// Inclusive rectangular range of spatial cells.
#[derive(Clone, Copy, PartialEq)]
struct Span {
    lo: IVec2,
    hi: IVec2,
}

impl Span {
    fn new(area: Rect) -> Self {
        Self {
            lo: (area.min / CELL).floor().as_ivec2(),
            hi: (area.max / CELL).floor().as_ivec2(),
        }
    }

    /// Bound enumeration even for very large transforms.
    fn large(self) -> bool {
        let width = i64::from(self.hi.x) - i64::from(self.lo.x) + 1;

        let height = i64::from(self.hi.y) - i64::from(self.lo.y) + 1;

        width > 4096 / height
    }

    /// Iterate over every cell in this span.
    fn cells(self) -> impl Iterator<Item = IVec2> {
        (self.lo.y..=self.hi.y).flat_map(move |y| (self.lo.x..=self.hi.x).map(move |x| ivec2(x, y)))
    }
}

/// Prepared world-space geometry for a single caster.
struct Cached {
    fp: ShadowFootprint,
    bounds: Rect,
    span: Span,
}

/// A collection of spatially indexed casters.
#[derive(Default)]
struct Layer {
    entries: EntityHashMap<Cached>,
    cells: HashMap<IVec2, Vec<Entity>>,
    oversized: Vec<Entity>,
}

impl Layer {
    /// Remove a caster and all its spatial references.
    fn remove(&mut self, id: Entity) {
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

    /// Insert or update a caster's cached geometry.
    fn insert(&mut self, id: Entity, fp: ShadowFootprint) {
        let bounds = fp.vertices().iter().fold(Rect::EMPTY, |r, &p| r.union_point(p));

        let span = Span::new(bounds);

        // Only update cell membership when the occupied range of cells changes.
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

    /// Visit every cached caster whose bounds intersect the supplied rectangle.
    fn visit(&self, area: Rect, mut visit: impl FnMut(Entity, &Cached)) {
        let span = Span::new(area);

        let mut emit = |id, entry: &Cached| {
            let b = entry.bounds;

            if b.min.cmple(area.max).all() && area.min.cmple(b.max).all() {
                visit(id, entry);
            }
        };

        // A very large query is cheaper and safer to resolve by scanning the cached entries.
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

                // Only the lower-left shared cell is permitted to emit this caster.
                if cell == span.lo.max(entry.span.lo) {
                    emit(id, entry);
                }
            }
        }

        // Oversized casters are stored separately.
        for &id in &self.oversized {
            emit(id, &self.entries[&id]);
        }
    }
}

/// World-space caster footprints maintained by the plugin.
///
/// Refreshed after transform propagation.
#[derive(Resource, Default)]
pub struct ShadowIndex {
    fixed: Layer,
    moving: Layer,

    pub(crate) rebuilt: usize,
}

impl ShadowIndex {
    /// Number of valid cached shadow casters.
    #[must_use]
    pub fn len(&self) -> usize {
        self.fixed.entries.len() + self.moving.entries.len()
    }

    /// Whether the index contains no casters.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Successful footprint builds in the most recent sync.
    #[must_use]
    pub const fn rebuilt(&self) -> usize {
        self.rebuilt
    }

    /// Synchronise one entity with its current ECS state.
    pub(crate) fn sync(&mut self, id: Entity, current: Option<(&ShadowCaster, &GlobalTransform)>) {
        if let Some((caster, transform)) = current
            && caster.opacity.is_finite()
            && caster.opacity > 0.0
            && let Some(fp) = caster.footprint(transform)
        {
            let (target, other) = if caster.mobility == ShadowMobility::Dynamic {
                (&mut self.moving, &mut self.fixed)
            } else {
                (&mut self.fixed, &mut self.moving)
            };

            // A caster may have changed mobility.
            other.remove(id);

            target.insert(id, fp);

            self.rebuilt += 1;
        } else {
            // The entity was removed, disabled or no longer contains valid geometry.
            self.fixed.remove(id);
            self.moving.remove(id);
        }
    }

    /// Visit cached entries in the requested layers.
    fn visit(&self, area: Rect, dynamic: bool, mut f: impl FnMut(Entity, &Cached)) {
        if !area.min.is_finite() || !area.max.is_finite() || !area.min.cmple(area.max).all() {
            return;
        }

        self.fixed.visit(area, &mut f);

        if dynamic {
            self.moving.visit(area, f);
        }
    }

    /// Visit each caster whose world bounds touch the supplied rectangle once.
    pub fn visit_rect(&self, area: Rect, mut f: impl FnMut(Entity, &ShadowFootprint)) {
        self.visit(area, true, |id, entry| {
            f(id, &entry.fp);
        });
    }

    /// Visit potential blockers of a point light.
    ///
    /// Dynamic casters can optionally be excluded.
    pub fn visit_point(
        &self,
        light: &PointLight,
        pos: Vec2,
        include_dynamic: bool,
        mut f: impl FnMut(Entity, &ShadowFootprint),
    ) {
        let r = light.radius;

        if !light.shadows
            || !pos.is_finite()
            || !light.height.is_finite()
            || !r.is_finite()
            || r <= 0.0
            || r > PointLight::MAX_RADIUS
        {
            return;
        }

        let area = Rect::from_center_half_size(pos, Vec2::splat(r));

        self.visit(area, include_dynamic, |id, entry| {
            let nearest = pos.clamp(entry.bounds.min, entry.bounds.max);

            if light.height > entry.fp.base && nearest.distance_squared(pos) <= r * r {
                f(id, &entry.fp);
            }
        });
    }

    /// Visit potential directional shadow casters.
    ///
    /// Includes offscreen casters whose shadows can reach the visible area.
    pub fn visit_directional(
        &self,
        sun: &DirectionalLight,
        view: Rect,
        cap: f32,
        include_dynamic: bool,
        mut f: impl FnMut(Entity, &ShadowFootprint),
    ) {
        if !sun.azimuth.is_finite() || !sun.elevation.is_finite() || sun.elevation <= 0.0 || !cap.is_finite() || cap <= 0.0 {
            return;
        }

        let toward = Vec2::from_angle(sun.azimuth) * cap;

        let area = Rect {
            min: view.min + toward.min(Vec2::ZERO),
            max: view.max + toward.max(Vec2::ZERO),
        };

        self.visit(area, include_dynamic, |id, entry| {
            f(id, &entry.fp);
        });
    }
}
