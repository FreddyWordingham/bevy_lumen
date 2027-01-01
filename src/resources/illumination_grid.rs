use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    mem,
};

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

/// Scratch storage for one predicted or requested sun direction.
#[derive(Default)]
struct SkyBuild {
    ray: IVec2,
    // The length is the cursor. Only the scanned prefix contains valid cells.
    cells: Vec<Exposure>,
    repairs: BTreeSet<u32>,
    // None for speculative work.
    // A requested ray can finish while the clock advances.
    requested: Option<Sky>,
}

impl SkyBuild {
    fn clear(&mut self) {
        self.cells.clear();
        self.repairs.clear();
        self.requested = None;
    }

    fn mark(&mut self, i: u32) {
        if (i as usize) < self.cells.len() {
            self.repairs.insert(i);
        }
    }
}

fn quantize(ray: Vec2) -> Result<IVec2, LightGridError> {
    if !ray.is_finite() || ray.abs().max_element() > MAX_REACH {
        return Err(LightGridError::InvalidSky);
    }
    Ok(ray.round().as_ivec2())
}

/// Walk backwards from a changed blocker, including both sides of a corner.
fn behind(p: IVec2, ray: IVec2, mut visit: impl FnMut(IVec2)) {
    grid_ray::traverse(-ray, |step, corner| {
        let mut mark = |offset| {
            if let Some(cell) = p.checked_add(offset) {
                visit(cell);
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

fn exposure_at(
    min: IVec2,
    width: u32,
    i: u32,
    ray: IVec2,
    solid: &impl Fn(IVec2) -> bool,
    roof: &impl Fn(IVec2) -> bool,
) -> Exposure {
    let p = min + uvec2(i % width, i / width).as_ivec2();

    if roof(p) {
        Exposure::Roofed
    } else if grid_ray::is_visible(p, ray, solid) {
        Exposure::Open
    } else {
        Exposure::Shaded
    }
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
    build: SkyBuild,

    full_sky: bool,
    dirty_sky: BTreeSet<u32>,

    lights: BTreeMap<u32, Cache>,
    dirty_lights: BTreeSet<u32>,
    // IDs owned by ECS synchronisation for this grid only.
    pub(crate) synced: HashSet<u32>,
}

impl IlluminationGrid {
    /// Construct a grid starting at its south-west cell.
    /// Use [`Self::try_new`] for dimensions loaded from a map.
    ///
    /// # Panics
    ///
    /// Panics if [`Self::try_new`] returns an error.
    #[must_use]
    pub fn new(origin: IVec2, size: UVec2) -> Self {
        Self::try_new(origin, size).expect("could not create illumination grid")
    }

    /// Create a grid with inclusive bounds from `origin` through `origin + size - 1`.
    ///
    /// # Errors
    ///
    /// [`LightGridError::InvalidBounds`] indicates an empty axis, an axis larger
    /// than `i32::MAX`, more than `u32::MAX` cells or unrepresentable coordinates.
    /// [`LightGridError::AllocationFailed`] indicates a failed initial reservation.
    pub fn try_new(origin: IVec2, size: UVec2) -> Result<Self, LightGridError> {
        use LightGridError::{AllocationFailed, InvalidBounds};

        if size.min_element() == 0 || i32::try_from(size.max_element()).is_err() {
            return Err(InvalidBounds);
        }
        let count = size.x.checked_mul(size.y).ok_or(InvalidBounds)? as usize;
        let max = origin.checked_add(size.as_ivec2() - IVec2::ONE).ok_or(InvalidBounds)?;

        let mut exposure = Vec::new();
        let mut totals = Vec::new();
        exposure.try_reserve_exact(count).map_err(|_| AllocationFailed)?;
        totals.try_reserve_exact(count).map_err(|_| AllocationFailed)?;
        exposure.resize(count, Exposure::Open);
        totals.resize(count, 0);

        Ok(Self {
            min: origin,
            max,
            size,
            exposure,
            totals,
            sky: default(),
            next_sky: default(),
            build: default(),
            full_sky: true,
            dirty_sky: default(),
            lights: default(),
            dirty_lights: default(),
            synced: default(),
        })
    }

    /// Convert world cell coordinates to a linear index.
    fn index(&self, p: IVec2) -> Option<u32> {
        if p.cmplt(self.min).any() || p.cmpgt(self.max).any() {
            return None;
        }

        let q = (p - self.min).as_uvec2();

        Some(q.y * self.size.x + q.x)
    }

    /// Read the last committed illumination, or `None` outside the grid.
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

    /// Read committed total illumination, or `None` outside the grid.
    #[must_use]
    pub fn get(&self, p: IVec2) -> Option<f32> {
        self.sample(p).map(CellLight::total)
    }

    /// Stage explicit natural light levels.
    ///
    /// The ray points towards the light source. Components are rounded to whole cells.
    ///
    /// # Errors
    ///
    /// Rejects negative or non-finite levels and ray components outside `-4096..=4096` or non-finite.
    pub fn set_daylight(&mut self, open: f32, shade: f32, indoor: f32, ray: Vec2) -> Result<(), LightGridError> {
        if ![open, shade, indoor].into_iter().all(|v| v.is_finite() && v >= 0.0) {
            return Err(LightGridError::InvalidSky);
        }

        self.next_sky = Sky {
            open,
            shade,
            indoor,
            ray: quantize(ray)?,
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
    /// Power must be in `0..=65535`.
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
        if let Some(i) = self.index(p) {
            if !self.full_sky {
                self.dirty_sky.insert(i);
            }

            self.build.mark(i);
        }
    }

    /// Queue a change to a wall, door or other obstruction.
    pub fn mark_cell_dirty(&mut self, p: IVec2) {
        self.mark_roof_dirty(p);

        // Update cells affected by the current sun.
        if !self.full_sky {
            behind(p, self.sky.ray, |cell| {
                if let Some(i) = self.index(cell) {
                    self.dirty_sky.insert(i);
                }
            });
        }

        // Repair already calculated cells affected by
        // the upcoming sun direction.
        if !self.build.cells.is_empty() {
            behind(p, self.build.ray, |cell| {
                if let Some(i) = self.index(cell) {
                    self.build.mark(i);
                }
            });
        }

        // Invalidate affected artificial lights.
        for (&id, cache) in &mut self.lights {
            // Visibility weights describe the last committed source.
            // A new or moved light will retrace during the flush.
            if let Some(s) = cache.current {
                let delta = (p.as_i64vec2() - s.pos.as_i64vec2()).as_vec2();

                if delta.length_squared() <= s.radius * s.radius {
                    cache.blocked_changed = true;
                    self.dirty_lights.insert(id);
                }
            }
        }
    }

    /// Discard prepared sky work and request a full visibility rebuild.
    ///
    /// Useful after large map edits.
    pub fn invalidate_all(&mut self) {
        self.full_sky = true;

        self.dirty_sky.clear();
        self.build.clear();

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

    /// Whether the requested sky still requires a full exposure update.
    ///
    /// Local edits, colour-only changes and speculative work do not count.
    #[must_use]
    pub fn sky_pending(&self) -> bool {
        self.full_sky || self.next_sky.ray != self.sky.ray
    }

    /// The direction used by the current gameplay samples.
    #[must_use]
    pub const fn committed_sun_ray(&self) -> IVec2 {
        self.sky.ray
    }

    /// Precompute a future ray without changing any gameplay samples.
    ///
    /// Call after committing the current tick.
    /// Returns cells evaluated, including repairs.
    ///
    /// An outstanding requested rebuild takes priority.
    /// A different prediction replaces the previous one.
    ///
    /// Report map edits with the dirty methods.
    ///
    /// # Errors
    ///
    /// Rejects invalid ray components as in [`Self::set_daylight`].
    pub fn prepare_sky(
        &mut self,
        ray: Vec2,
        budget: usize,
        solid: impl Fn(IVec2) -> bool,
        roof: impl Fn(IVec2) -> bool,
    ) -> Result<usize, LightGridError> {
        let ray = quantize(ray)?;

        if self.sky_pending() || ray == self.sky.ray || budget == 0 {
            return Ok(0);
        }

        Ok(self.advance_sky(ray, budget, &solid, &roof))
    }

    fn advance_sky(
        &mut self,
        ray: IVec2,
        budget: usize,
        solid: &impl Fn(IVec2) -> bool,
        roof: &impl Fn(IVec2) -> bool,
    ) -> usize {
        let build = &mut self.build;

        // Start over if the requested direction differs from the direction currently being prepared.
        if build.ray != ray {
            build.clear();
            build.ray = ray;
        }

        let sample = |i| exposure_at(self.min, self.size.x, i, ray, solid, roof);

        let mut work = 0;

        // Repair previously calculated cells first.
        while work < budget
            && let Some(i) = build.repairs.pop_first()
        {
            build.cells[i as usize] = sample(i);
            work += 1;
        }

        // Continue calculating the unprocessed cells.
        let start = build.cells.len();

        let count = self.exposure.len();

        let end = start.saturating_add(budget - work).min(count);

        if end > start {
            // Reserve once without cloning or filling the entire exposure map.
            build.cells.reserve_exact(count - start);

            let range = u32::try_from(start).unwrap()..u32::try_from(end).unwrap();

            build.cells.extend(range.map(sample));
        }

        work + (end - start)
    }

    fn update_sky(&mut self, budget: usize, solid: &impl Fn(IVec2) -> bool, roof: &impl Fn(IVec2) -> bool) -> usize {
        let count = self.exposure.len();

        let mut work = 0;

        if self.sky_pending() {
            let mut target = self.next_sky;

            // Allow an outstanding requested scan to finish when the clock advances rapidly.
            if let Some(job) = self.build.requested
                && budget < count
                && target.ray != self.sky.ray
                && target.ray != job.ray
            {
                target = job;
            }

            let matching = self.build.ray == target.ray && !self.build.cells.is_empty();

            let ready = if budget >= count && !matching {
                // Synchronous users can rebuild directly into the existing exposure buffer.
                for i in 0..self.size.x * self.size.y {
                    self.exposure[i as usize] = exposure_at(self.min, self.size.x, i, target.ray, solid, roof);
                }

                work = count;

                true
            } else if budget > 0 || matching {
                // Continue an incremental or predicted scan.
                work = self.advance_sky(target.ray, budget, solid, roof);

                self.build.requested = Some(target);

                if self.build.cells.len() == count && self.build.repairs.is_empty() {
                    mem::swap(&mut self.exposure, &mut self.build.cells);

                    true
                } else {
                    false
                }
            } else {
                false
            };

            // Publish exposure and its matching lighting conditions together.
            if ready {
                self.build.clear();

                self.sky = target;
                self.full_sky = false;

                self.dirty_sky.clear();
            }
        } else {
            // Returning to the currently committed direction cancels an outstanding request.
            if self.build.requested.is_some() {
                self.build.clear();
            }

            // Brightness changes require no new visibility calculations.
            self.sky = self.next_sky;
        }

        // Local map edits remain responsive while the next exposure map is being calculated.
        for &i in &self.dirty_sky {
            self.exposure[i as usize] = exposure_at(self.min, self.size.x, i, self.sky.ray, solid, roof);

            work += 1;
        }

        self.dirty_sky.clear();

        work
    }

    /// Commit all staged changes immediately.
    /// Reuse any matching prepared sky.
    ///
    /// The solid callback may receive coordinates outside the grid.
    /// Return false for empty space.
    ///
    /// Roof queries are always in bounds.
    pub fn flush(&mut self, solid: impl Fn(IVec2) -> bool, roof: impl Fn(IVec2) -> bool) -> LightGridStats {
        self.flush_budgeted(usize::MAX, solid, roof)
    }

    /// Spend at most `budget` cell evaluations on a full
    /// sky rebuild, including repairs.
    ///
    /// Live local edits and point lights commit separately
    /// each tick and are additional work.
    ///
    /// During initialisation and after [`Self::invalidate_all`],
    /// all exposure edits wait for the new map.
    ///
    /// A zero budget permits publication of a prepared map
    /// but does no rebuild work.
    ///
    /// The old sky and its levels remain visible until the
    /// replacement is complete.
    ///
    /// Finish a requested direction before catching up to
    /// the latest one. Returning to the live direction
    /// cancels the request.
    ///
    /// A whole-grid budget forces the latest target
    /// immediately.
    ///
    /// Callbacks follow [`Self::flush`].
    pub fn flush_budgeted(
        &mut self,
        budget: usize,
        solid: impl Fn(IVec2) -> bool,
        roof: impl Fn(IVec2) -> bool,
    ) -> LightGridStats {
        let mut stats = LightGridStats {
            sky_cells: self.update_sky(budget, &solid, &roof),
            ..default()
        };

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
