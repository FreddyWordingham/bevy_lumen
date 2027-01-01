use bevy::prelude::*;

use crate::{
    components::{PointLight, ShadowCaster},
    types::{Cached, DirectionalLight, Layer, ShadowFootprint, ShadowMobility},
};

/// The plugin refreshes these world-space caster footprints after transform propagation.
#[derive(Resource, Default)]
pub struct ShadowIndex {
    fixed_casters: Layer<ShadowFootprint>,
    dynamic_casters: Layer<ShadowFootprint>,
    pub(crate) rebuilt: usize,
}

impl ShadowIndex {
    /// Return the number of indexed caster footprints.
    #[must_use]
    pub fn len(&self) -> usize {
        self.fixed_casters.len() + self.dynamic_casters.len()
    }

    /// Check whether the index contains no footprints.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Return the number of footprints rebuilt during the most recent synchronisation.
    #[must_use]
    pub const fn rebuilt(&self) -> usize {
        self.rebuilt
    }

    pub(crate) fn sync(&mut self, entity: Entity, current_caster: Option<(&ShadowCaster, &GlobalTransform)>) {
        if let Some((caster, transform)) = current_caster
            && caster.opacity.is_finite()
            && caster.opacity > 0.0
            && let Some(footprint) = caster.footprint(transform)
        {
            let (target_layer, other_layer) = if caster.mobility == ShadowMobility::Dynamic {
                (&mut self.dynamic_casters, &mut self.fixed_casters)
            } else {
                (&mut self.fixed_casters, &mut self.dynamic_casters)
            };

            // A mobility change can leave an old footprint in the other layer.
            other_layer.remove(entity);
            let footprint_bounds = bounds(footprint.vertices());
            target_layer.insert(entity, footprint, footprint_bounds);
            self.rebuilt += 1;
        } else {
            self.fixed_casters.remove(entity);
            self.dynamic_casters.remove(entity);
        }
    }

    fn visit(&self, area: Rect, include_dynamic: bool, mut visit: impl FnMut(Entity, &Cached<ShadowFootprint>)) {
        self.fixed_casters.visit(area, &mut visit);
        if include_dynamic {
            self.dynamic_casters.visit(area, visit);
        }
    }

    /// Visit each caster whose world bounds touch the supplied rectangle once.
    pub fn visit_rect(&self, area: Rect, mut visit: impl FnMut(Entity, &ShadowFootprint)) {
        self.visit(area, true, |entity, entry| {
            visit(entity, &entry.geometry);
        });
    }

    /// Visit potential blockers of a point light.
    ///
    /// Set `include_dynamic` to false to exclude dynamic casters.
    pub fn visit_point(
        &self,
        light: &PointLight,
        light_position: Vec2,
        include_dynamic: bool,
        mut visit: impl FnMut(Entity, &ShadowFootprint),
    ) {
        let radius = light.radius;
        if !light.shadows
            || !light_position.is_finite()
            || !light.height.is_finite()
            || !radius.is_finite()
            || radius <= 0.0
            || radius > PointLight::MAX_RADIUS
        {
            return;
        }

        let light_bounds = Rect::from_center_half_size(light_position, Vec2::splat(radius));
        self.visit(light_bounds, include_dynamic, |entity, entry| {
            let nearest_point = light_position.clamp(entry.bounds.min, entry.bounds.max);
            if light.height > entry.geometry.base_height && nearest_point.distance_squared(light_position) <= radius * radius {
                visit(entity, &entry.geometry);
            }
        });
    }

    /// Visit potential directional shadow casters.
    ///
    /// Include offscreen casters whose shadows can reach the visible area.
    pub fn visit_directional(
        &self,
        sun: &DirectionalLight,
        view: Rect,
        max_shadow_length: f32,
        include_dynamic: bool,
        mut visit: impl FnMut(Entity, &ShadowFootprint),
    ) {
        if !sun.azimuth.is_finite()
            || !sun.elevation.is_finite()
            || sun.elevation <= 0.0
            || !max_shadow_length.is_finite()
            || max_shadow_length <= 0.0
        {
            return;
        }

        let towards_sun = Vec2::from_angle(sun.azimuth) * max_shadow_length;
        let caster_bounds = Rect {
            min: view.min + towards_sun.min(Vec2::ZERO),
            max: view.max + towards_sun.max(Vec2::ZERO),
        };

        self.visit(caster_bounds, include_dynamic, |entity, entry| {
            visit(entity, &entry.geometry);
        });
    }
}

fn bounds(points: &[Vec2]) -> Rect {
    points.iter().fold(Rect::EMPTY, |bounds, &point| bounds.union_point(point))
}
