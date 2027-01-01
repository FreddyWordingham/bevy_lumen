use bevy::prelude::*;

use crate::{
    components::{PointLight, ShadowCaster},
    types::{Cached, DirectionalLight, Layer, ShadowFootprint, ShadowMobility},
};

/// World-space caster footprints maintained by the plugin.
///
/// Refreshed after transform propagation.
#[derive(Resource, Default)]
pub struct ShadowIndex {
    fixed: Layer<ShadowFootprint>,
    moving: Layer<ShadowFootprint>,

    pub(crate) rebuilt: usize,
}

impl ShadowIndex {
    /// Number of currently indexed caster footprints.
    #[must_use]
    pub fn len(&self) -> usize {
        self.fixed.len() + self.moving.len()
    }

    /// Whether the index contains no footprints.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Number of footprints rebuilt during the most recent synchronisation.
    #[must_use]
    pub const fn rebuilt(&self) -> usize {
        self.rebuilt
    }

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

            other.remove(id);

            let area = bounds(fp.vertices());

            target.insert(id, fp, area);

            self.rebuilt += 1;
        } else {
            self.fixed.remove(id);
            self.moving.remove(id);
        }
    }

    fn visit(&self, area: Rect, dynamic: bool, mut f: impl FnMut(Entity, &Cached<ShadowFootprint>)) {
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

fn bounds(points: &[Vec2]) -> Rect {
    points.iter().fold(Rect::EMPTY, |r, &p| r.union_point(p))
}
