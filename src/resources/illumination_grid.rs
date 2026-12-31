use std::collections::{BTreeMap, BTreeSet};

use bevy::prelude::*;

use crate::{
    errors::LightGridError,
    resources::Lighting,
    types::{CellLight, LightGridStats},
    utils::{grid_ray, luminance},
};

const MAX_REACH: f32 = 4096.0;
const SCALE: f32 = 65536.0;

/// Current natural lighting levels.
#[derive(Clone, Copy, Default)]
struct Sky {
    open: f32,
    shade: f32,
    indoor: f32,
    ray: IVec2,
}

/// Geometric exposure of a single cell.
#[derive(Clone, Copy)]
enum Exposure {
    Open,
    Shaded,
    Roofed,
}

/// A point light in gameplay coordinates.
#[derive(Clone, Copy, PartialEq)]
struct Source {
    pos: IVec2,
    radius: f32,
    power: f32,
}

/// Cached visibility and staged changes for one light.
#[derive(Default)]
struct Cache {
    current: Option<Source>,
    pending: Option<Source>,
    blocked_changed: bool,
    weights: Vec<(u32, f32)>,
}

/// Camera-independent gameplay illumination.
#[derive(Resource)]
pub struct IlluminationGrid {
    min: IVec2,
    max: IVec2,
    size: UVec2,

    exposure: Vec<Exposure>,
    totals: Vec<u64>,

    sky: Sky,
    next_sky: Sky,

    full_sky: bool,
    dirty_sky: BTreeSet<u32>,

    lights: BTreeMap<u32, Cache>,
    dirty_lights: BTreeSet<u32>,
}

impl IlluminationGrid {
    /// Construct a grid starting at its south-west cell.
    ///
    /// # Panics
    ///
    /// Panics for zero dimensions, overflowing bounds, or a map too large to allocate.
    #[must_use]
    pub fn new(origin: IVec2, size: UVec2) -> Self {
        assert!(size.min_element() > 0 && i32::try_from(size.max_element()).is_ok());

        let count = size.x.checked_mul(size.y).expect("too many cells") as usize;

        let max = origin.checked_add(size.as_ivec2() - IVec2::ONE).expect("bad bounds");

        Self {
            min: origin,
            max,
            size,

            exposure: vec![Exposure::Open; count],
            totals: vec![0; count],

            sky: default(),
            next_sky: default(),

            full_sky: true,
            dirty_sky: default(),

            lights: default(),
            dirty_lights: default(),
        }
    }

    /// Convert world cell coordinates to a linear index.
    fn index(&self, p: IVec2) -> Option<u32> {
        if p.cmplt(self.min).any() || p.cmpgt(self.max).any() {
            return None;
        }

        let q = (p - self.min).as_uvec2();

        Some(q.y * self.size.x + q.x)
    }

    /// Read the last committed illumination of a cell.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn sample(&self, p: IVec2) -> Option<CellLight> {
        let i = self.index(p)? as usize;

        let exposure = self.exposure[i];

        Some(CellLight {
            daylight: match exposure {
                Exposure::Open => self.sky.open,
                Exposure::Shaded => self.sky.shade,
                Exposure::Roofed => self.sky.indoor,
            },
            artificial: self.totals[i] as f32 / SCALE,
            roofed: matches!(exposure, Exposure::Roofed),
            sky_visible: matches!(exposure, Exposure::Open),
        })
    }

    /// Read total illumination at a cell.
    #[must_use]
    pub fn get(&self, p: IVec2) -> Option<f32> {
        self.sample(p).map(CellLight::total)
    }

    /// Stage explicit natural light levels.
    ///
    /// The ray points towards the light source.
    ///
    /// # Errors
    ///
    /// Rejects negative or non-finite light levels
    /// and invalid ray components.
    pub fn set_daylight(&mut self, open: f32, shade: f32, indoor: f32, ray: Vec2) -> Result<(), LightGridError> {
        if ![open, shade, indoor].into_iter().all(|v| v.is_finite() && v >= 0.0)
            || !ray.is_finite()
            || ray.abs().max_element() > MAX_REACH
        {
            return Err(LightGridError::InvalidSky);
        }

        self.next_sky = Sky {
            open,
            shade,
            indoor,
            ray: ray.round().as_ivec2(),
        };

        Ok(())
    }

    /// Stage illumination using the current lighting resource.
    ///
    /// # Errors
    ///
    /// Returns the same errors as [`Self::set_daylight`].
    pub fn set_lighting(&mut self, sky: &Lighting, height: f32) -> Result<(), LightGridError> {
        let sun = sky.directional_light;

        let direct = if sun.elevation > 0.0 { sun.radiance } else { Vec3::ZERO };

        self.set_daylight(
            luminance(sky.outdoor_ambient + direct),
            luminance(sky.outdoor_ambient),
            luminance(sky.indoor_ambient),
            sky.grid_sun_ray(height),
        )
    }

    /// Stage a new light or update an existing one.
    ///
    /// # Errors
    ///
    /// Radius must be in (0, 4096].
    /// Power must be in [0, 65535].
    pub fn set_light(&mut self, id: u32, pos: IVec2, radius: f32, power: f32) -> Result<(), LightGridError> {
        if !(radius > 0.0 && radius <= MAX_REACH && (0.0..=65_535.0).contains(&power)) {
            return Err(LightGridError::InvalidLight);
        }

        let cache = self.lights.entry(id).or_default();

        let next = Some(Source { pos, radius, power });

        if cache.pending != next {
            cache.pending = next;
            self.dirty_lights.insert(id);
        }

        Ok(())
    }

    /// Stage removal of a light.
    pub fn remove_light(&mut self, id: u32) {
        if let Some(cache) = self.lights.get_mut(&id) {
            cache.pending = None;
            self.dirty_lights.insert(id);
        }
    }

    /// Used internally by the ECS integration.
    pub(crate) fn has_light(&self, id: u32) -> bool {
        self.lights.get(&id).is_some_and(|c| c.pending.is_some())
    }

    /// Queue a roof-only change.
    pub fn mark_roof_dirty(&mut self, p: IVec2) {
        if !self.full_sky
            && let Some(i) = self.index(p)
        {
            self.dirty_sky.insert(i);
        }
    }

    /// Queue a change to a wall, door or other obstruction.
    pub fn mark_cell_dirty(&mut self, p: IVec2) {
        self.mark_roof_dirty(p);

        if !self.full_sky {
            grid_ray::traverse(-self.sky.ray, |step, corner| {
                let mut mark = |offset| {
                    if let Some(cell) = p.checked_add(offset) {
                        self.mark_roof_dirty(cell);
                    }
                };

                mark(step);

                if let Some((a, b)) = corner {
                    mark(a);
                    mark(b);
                }

                true
            });
        }

        for (&id, cache) in &mut self.lights {
            if let Some(s) = cache.pending {
                let delta = (p.as_i64vec2() - s.pos.as_i64vec2()).as_vec2();

                if delta.length_squared() <= s.radius * s.radius {
                    cache.blocked_changed = true;
                    self.dirty_lights.insert(id);
                }
            }
        }
    }

    /// Recalculate all visibility on the next flush.
    ///
    /// Useful after large map edits.
    pub fn invalidate_all(&mut self) {
        self.full_sky = true;

        for (&id, cache) in &mut self.lights {
            cache.blocked_changed = true;
            self.dirty_lights.insert(id);
        }
    }

    /// Rebuild the visibility cache for one light.
    fn trace(&self, source: Source, cache: &mut Cache, solid: &impl Fn(IVec2) -> bool, stats: &mut LightGridStats) {
        stats.lights_retraced += 1;

        cache.weights.clear();

        let d = Vec2::splat(source.radius.ceil()).as_ivec2();
        let lo = source.pos.saturating_sub(d).max(self.min);
        let hi = source.pos.saturating_add(d).min(self.max);

        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                let p = IVec2::new(x, y);
                let delta = p - source.pos;

                let f = 1.0 - delta.as_vec2().length() / source.radius;
                if f > 0.0 {
                    stats.light_rays += 1;

                    if grid_ray::is_visible(source.pos, delta, solid) {
                        cache.weights.push((self.index(p).unwrap(), f * f));
                    }
                }
            }
        }
    }

    /// Add or remove cached light contributions.
    fn apply(&mut self, cache: &Cache, power: f32, add: bool) {
        if power == 0.0 {
            return;
        }

        for &(index, weight) in &cache.weights {
            let i = index as usize;

            // Inputs are bounded and non-negative.
            // Quantise each contribution before accumulation.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let amount = (f64::from(weight) * f64::from(power) * f64::from(SCALE)).round() as u64;

            if add {
                self.totals[i] += amount;
            } else {
                self.totals[i] -= amount;
            }
        }
    }

    /// Commit staged changes using the current map state.
    ///
    /// The solid callback may receive coordinates outside
    /// the grid. Return false for empty space.
    ///
    /// The roof callback receives in-bounds coordinates.
    pub fn flush(&mut self, solid: impl Fn(IVec2) -> bool, roof: impl Fn(IVec2) -> bool) -> LightGridStats {
        let mut stats = LightGridStats::default();

        let ray = self.next_sky.ray;

        let count = self.size.x * self.size.y;

        let mut refresh = |i: u32| {
            let p = self.min + UVec2::new(i % self.size.x, i / self.size.x).as_ivec2();

            self.exposure[i as usize] = if roof(p) {
                Exposure::Roofed
            } else if grid_ray::is_visible(p, ray, &solid) {
                Exposure::Open
            } else {
                Exposure::Shaded
            };

            stats.sky_cells += 1;
        };

        // Refresh sky visibility.
        if self.full_sky || ray != self.sky.ray {
            (0..count).for_each(refresh);
        } else {
            for &i in &self.dirty_sky {
                refresh(i);
            }
        }

        self.sky = self.next_sky;
        self.full_sky = false;
        self.dirty_sky.clear();

        // Refresh artificial illumination.
        while let Some(id) = self.dirty_lights.pop_first() {
            let Some(mut cache) = self.lights.remove(&id) else {
                continue;
            };

            let old = cache.current;
            let new = cache.pending;

            if cache.blocked_changed || old != new {
                stats.lights_updated += 1;

                // Remove the old contribution.
                if let Some(s) = old {
                    self.apply(&cache, s.power, false);
                }

                if let Some(s) = new {
                    let moved = old.map(|o| (o.pos, o.radius)) != Some((s.pos, s.radius));

                    // Only retrace when geometry changed.
                    if moved || cache.blocked_changed {
                        self.trace(s, &mut cache, &solid, &mut stats);
                    }

                    // Apply the new contribution.
                    self.apply(&cache, s.power, true);
                }
            }

            // Removed lights are dropped here.
            if new.is_some() {
                cache.current = new;
                cache.blocked_changed = false;

                self.lights.insert(id, cache);
            }
        }

        stats
    }
}
