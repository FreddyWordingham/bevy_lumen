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

const MAX_REACH_CELLS: f32 = 4096.0;
const FIXED_POINT_SCALE: f32 = 65536.0;

/// Store the sun direction alongside the light levels for each type of exposure.
#[derive(Clone, Copy, Default)]
struct Sky {
    open_daylight: f32,
    shaded_daylight: f32,
    indoor_ambient: f32,
    sun_ray: IVec2,
}

/// Classify how much of the sky a cell can see.
#[derive(Clone, Copy)]
enum Exposure {
    Open,
    Shaded,
    Roofed,
}

/// Track progress on one predicted or requested sun direction.
#[derive(Default)]
struct SkyBuild {
    sun_ray: IVec2,
    // The length gives the index of the next cell to scan.
    scanned_cells: Vec<Exposure>,
    pending_repairs: BTreeSet<u32>,
    // Predictions leave this empty until the game requests the corresponding sky.
    requested_sky: Option<Sky>,
}

impl SkyBuild {
    fn clear(&mut self) {
        self.scanned_cells.clear();
        self.pending_repairs.clear();
        self.requested_sky = None;
    }

    fn mark_if_scanned(&mut self, cell_index: u32) {
        if (cell_index as usize) < self.scanned_cells.len() {
            self.pending_repairs.insert(cell_index);
        }
    }
}

fn quantize_sun_ray(sun_ray: Vec2) -> Result<IVec2, LightGridError> {
    if !sun_ray.is_finite() || sun_ray.abs().max_element() > MAX_REACH_CELLS {
        return Err(LightGridError::InvalidSky);
    }
    Ok(sun_ray.round().as_ivec2())
}

/// Walk backwards from a changed blocker, including both sides of a corner.
fn visit_cells_behind(blocker: IVec2, sun_ray: IVec2, mut visit: impl FnMut(IVec2)) {
    grid_ray::traverse(-sun_ray, |cell_offset, corner_neighbours| {
        let mut visit_offset = |offset| {
            if let Some(cell) = blocker.checked_add(offset) {
                visit(cell);
            }
        };

        visit_offset(cell_offset);
        if let Some((horizontal, vertical)) = corner_neighbours {
            visit_offset(horizontal);
            visit_offset(vertical);
        }

        true
    });
}

fn exposure_at(
    origin: IVec2,
    grid_width: u32,
    cell_index: u32,
    sun_ray: IVec2,
    is_solid: &impl Fn(IVec2) -> bool,
    is_roofed: &impl Fn(IVec2) -> bool,
) -> Exposure {
    let cell = origin + uvec2(cell_index % grid_width, cell_index / grid_width).as_ivec2();

    if is_roofed(cell) {
        Exposure::Roofed
    } else if grid_ray::is_visible(cell, sun_ray, is_solid) {
        Exposure::Open
    } else {
        Exposure::Shaded
    }
}

/// Describe a point light in gameplay coordinates.
#[derive(Clone, Copy, PartialEq)]
struct GridLightSource {
    position: IVec2,
    radius: f32,
    power: f32,
}

/// Cache visibility and stage changes for a single light.
#[derive(Default)]
struct LightCache {
    committed: Option<GridLightSource>,
    staged: Option<GridLightSource>,
    visibility_dirty: bool,
    cell_weights: Vec<(u32, f32)>,
}

/// Track gameplay illumination independently of the camera.
#[derive(Resource)]
pub struct IlluminationGrid {
    origin: IVec2,
    last_cell: IVec2,
    size: UVec2,

    exposure: Vec<Exposure>,
    artificial_totals: Vec<u64>,

    committed_sky: Sky,
    staged_sky: Sky,
    sky_build: SkyBuild,
    requires_full_rebuild: bool,
    dirty_sky_cells: BTreeSet<u32>,

    light_caches: BTreeMap<u32, LightCache>,
    dirty_light_ids: BTreeSet<u32>,
    // Keep ECS ownership local to this grid so a map change cannot remove lights from the new map.
    pub(crate) synced_light_ids: HashSet<u32>,
}

impl IlluminationGrid {
    /// Construct a grid starting at its south-west cell.
    /// Use [`Self::try_new`] for dimensions loaded from a map.
    ///
    /// # Panics
    ///
    /// This method panics if [`Self::try_new`] returns an error.
    #[must_use]
    pub fn new(origin: IVec2, size: UVec2) -> Self {
        Self::try_new(origin, size).expect("could not create illumination grid")
    }

    /// Create a grid with inclusive bounds from `origin` through `origin + size - 1`.
    ///
    /// # Errors
    ///
    /// [`LightGridError::InvalidBounds`] indicates invalid dimensions or unrepresentable coordinates.
    /// Each axis must contain between one and `i32::MAX` cells.
    /// The grid can contain at most `u32::MAX` cells in total.
    /// [`LightGridError::AllocationFailed`] indicates a failed initial reservation.
    pub fn try_new(origin: IVec2, size: UVec2) -> Result<Self, LightGridError> {
        use LightGridError::{AllocationFailed, InvalidBounds};

        if size.min_element() == 0 || i32::try_from(size.max_element()).is_err() {
            return Err(InvalidBounds);
        }

        let cell_count = size.x.checked_mul(size.y).ok_or(InvalidBounds)? as usize;
        let last_cell = origin.checked_add(size.as_ivec2() - IVec2::ONE).ok_or(InvalidBounds)?;

        let mut exposure = Vec::new();
        let mut artificial_totals = Vec::new();
        exposure.try_reserve_exact(cell_count).map_err(|_| AllocationFailed)?;
        artificial_totals
            .try_reserve_exact(cell_count)
            .map_err(|_| AllocationFailed)?;
        exposure.resize(cell_count, Exposure::Open);
        artificial_totals.resize(cell_count, 0);

        Ok(Self {
            origin,
            last_cell,
            size,
            exposure,
            artificial_totals,
            committed_sky: default(),
            staged_sky: default(),
            sky_build: default(),
            requires_full_rebuild: true,
            dirty_sky_cells: default(),
            light_caches: default(),
            dirty_light_ids: default(),
            synced_light_ids: default(),
        })
    }

    /// Convert world cell coordinates to a linear index.
    fn cell_index(&self, cell: IVec2) -> Option<u32> {
        if cell.cmplt(self.origin).any() || cell.cmpgt(self.last_cell).any() {
            return None;
        }

        let relative_cell = (cell - self.origin).as_uvec2();
        Some(relative_cell.y * self.size.x + relative_cell.x)
    }

    /// Read the last committed illumination, or `None` outside the grid.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn sample(&self, cell: IVec2) -> Option<CellLight> {
        let cell_index = self.cell_index(cell)? as usize;
        let exposure = self.exposure[cell_index];

        Some(CellLight {
            daylight: match exposure {
                Exposure::Open => self.committed_sky.open_daylight,
                Exposure::Shaded => self.committed_sky.shaded_daylight,
                Exposure::Roofed => self.committed_sky.indoor_ambient,
            },
            artificial: self.artificial_totals[cell_index] as f32 / FIXED_POINT_SCALE,
            roofed: matches!(exposure, Exposure::Roofed),
            sky_visible: matches!(exposure, Exposure::Open),
        })
    }

    /// Read committed total illumination, or `None` outside the grid.
    #[must_use]
    pub fn get(&self, cell: IVec2) -> Option<f32> {
        self.sample(cell).map(CellLight::total)
    }

    /// Stage explicit natural light levels.
    ///
    /// The ray points towards the light source.
    /// The grid rounds each component to a whole number of cells.
    ///
    /// # Errors
    ///
    /// Levels must be finite and non-negative.
    /// Each ray component must be finite and within `-4096..=4096`.
    pub fn set_daylight(
        &mut self,
        open_daylight: f32,
        shaded_daylight: f32,
        indoor_ambient: f32,
        sun_ray: Vec2,
    ) -> Result<(), LightGridError> {
        if ![open_daylight, shaded_daylight, indoor_ambient]
            .into_iter()
            .all(|level| level.is_finite() && level >= 0.0)
        {
            return Err(LightGridError::InvalidSky);
        }

        self.staged_sky = Sky {
            open_daylight,
            shaded_daylight,
            indoor_ambient,
            sun_ray: quantize_sun_ray(sun_ray)?,
        };

        Ok(())
    }

    /// Stage illumination using the current lighting resource.
    ///
    /// # Errors
    ///
    /// This method returns the same errors as [`Self::set_daylight`].
    pub fn set_lighting(&mut self, lighting: &Lighting, blocker_height: f32) -> Result<(), LightGridError> {
        let sun = lighting.directional_light;
        let direct_radiance = if sun.elevation > 0.0 { sun.radiance } else { Vec3::ZERO };

        self.set_daylight(
            luminance(lighting.outdoor_ambient + direct_radiance),
            luminance(lighting.outdoor_ambient),
            luminance(lighting.indoor_ambient),
            lighting.grid_sun_ray(blocker_height),
        )
    }

    /// Stage a new light or update an existing one.
    ///
    /// # Errors
    ///
    /// The radius must be positive and at most 4096 cells.
    /// Power must be in `0..=65535`.
    pub fn set_light(&mut self, light_id: u32, position: IVec2, radius: f32, power: f32) -> Result<(), LightGridError> {
        if !(radius > 0.0 && radius <= MAX_REACH_CELLS && (0.0..=65_535.0).contains(&power)) {
            return Err(LightGridError::InvalidLight);
        }

        let cache = self.light_caches.entry(light_id).or_default();
        let staged_light = Some(GridLightSource { position, radius, power });
        if cache.staged != staged_light {
            cache.staged = staged_light;
            self.dirty_light_ids.insert(light_id);
        }

        Ok(())
    }

    /// Stage removal of a light.
    pub fn remove_light(&mut self, light_id: u32) {
        if let Some(cache) = self.light_caches.get_mut(&light_id) {
            cache.staged = None;
            self.dirty_light_ids.insert(light_id);
        }
    }

    /// Check ownership against staged changes before synchronising ECS lights.
    pub(crate) fn has_light(&self, light_id: u32) -> bool {
        self.light_caches.get(&light_id).is_some_and(|cache| cache.staged.is_some())
    }

    /// Queue a roof-only change.
    pub fn mark_roof_dirty(&mut self, cell: IVec2) {
        if let Some(cell_index) = self.cell_index(cell) {
            if !self.requires_full_rebuild {
                self.dirty_sky_cells.insert(cell_index);
            }

            self.sky_build.mark_if_scanned(cell_index);
        }
    }

    /// Queue a change to a wall, door or other obstruction.
    pub fn mark_cell_dirty(&mut self, changed_cell: IVec2) {
        self.mark_roof_dirty(changed_cell);

        // Update cells affected by the current sun.
        if !self.requires_full_rebuild {
            visit_cells_behind(changed_cell, self.committed_sky.sun_ray, |cell| {
                if let Some(cell_index) = self.cell_index(cell) {
                    self.dirty_sky_cells.insert(cell_index);
                }
            });
        }

        // Repair any cells already scanned for the upcoming sun direction.
        if !self.sky_build.scanned_cells.is_empty() {
            visit_cells_behind(changed_cell, self.sky_build.sun_ray, |cell| {
                if let Some(cell_index) = self.cell_index(cell) {
                    self.sky_build.mark_if_scanned(cell_index);
                }
            });
        }

        // Visibility weights describe the last committed source.
        // The next flush retraces new or moved lights separately.
        for (&light_id, cache) in &mut self.light_caches {
            if let Some(light) = cache.committed {
                let displacement = (changed_cell.as_i64vec2() - light.position.as_i64vec2()).as_vec2();
                if displacement.length_squared() <= light.radius * light.radius {
                    cache.visibility_dirty = true;
                    self.dirty_light_ids.insert(light_id);
                }
            }
        }
    }

    /// Discard prepared sky work and request a full visibility rebuild.
    ///
    /// Use this after large map edits.
    pub fn invalidate_all(&mut self) {
        self.requires_full_rebuild = true;
        self.dirty_sky_cells.clear();
        self.sky_build.clear();

        for (&light_id, cache) in &mut self.light_caches {
            cache.visibility_dirty = true;
            self.dirty_light_ids.insert(light_id);
        }
    }

    /// Rebuild the visibility cache for one light.
    fn trace(
        &self,
        source: GridLightSource,
        cache: &mut LightCache,
        is_solid: &impl Fn(IVec2) -> bool,
        stats: &mut LightGridStats,
    ) {
        stats.lights_retraced += 1;
        cache.cell_weights.clear();

        let radius_extent = Vec2::splat(source.radius.ceil()).as_ivec2();
        let first_cell = source.position.saturating_sub(radius_extent).max(self.origin);
        let last_cell = source.position.saturating_add(radius_extent).min(self.last_cell);

        for row in first_cell.y..=last_cell.y {
            for column in first_cell.x..=last_cell.x {
                let cell = IVec2::new(column, row);
                let displacement = cell - source.position;
                let falloff = 1.0 - displacement.as_vec2().length() / source.radius;

                if falloff > 0.0 {
                    stats.light_rays += 1;
                    if grid_ray::is_visible(source.position, displacement, is_solid) {
                        cache.cell_weights.push((self.cell_index(cell).unwrap(), falloff * falloff));
                    }
                }
            }
        }
    }

    /// Add or remove cached light contributions.
    fn apply(&mut self, cache: &LightCache, power: f32, adding: bool) {
        if power == 0.0 {
            return;
        }

        for &(stored_index, weight) in &cache.cell_weights {
            let cell_index = stored_index as usize;

            // Quantise each contribution before accumulation so removing the light reverses the exact addition.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let contribution = (f64::from(weight) * f64::from(power) * f64::from(FIXED_POINT_SCALE)).round() as u64;

            if adding {
                self.artificial_totals[cell_index] += contribution;
            } else {
                self.artificial_totals[cell_index] -= contribution;
            }
        }
    }

    /// Check whether the requested sky still requires a full exposure update.
    ///
    /// Local edits, colour-only changes and speculative work do not count.
    #[must_use]
    pub fn sky_pending(&self) -> bool {
        self.requires_full_rebuild || self.staged_sky.sun_ray != self.committed_sky.sun_ray
    }

    /// Return the sun direction used by the current gameplay samples.
    #[must_use]
    pub const fn committed_sun_ray(&self) -> IVec2 {
        self.committed_sky.sun_ray
    }

    /// Precompute a future ray without changing any gameplay samples.
    ///
    /// Call after committing the current tick.
    /// The result counts cell evaluations, including repairs.
    ///
    /// An outstanding requested rebuild takes priority.
    /// A different prediction replaces the previous one.
    ///
    /// Report map edits with [`Self::mark_cell_dirty`] or [`Self::mark_roof_dirty`].
    ///
    /// # Errors
    ///
    /// Ray components must satisfy the same limits as [`Self::set_daylight`].
    pub fn prepare_sky(
        &mut self,
        sun_ray: Vec2,
        budget: usize,
        is_solid: impl Fn(IVec2) -> bool,
        is_roofed: impl Fn(IVec2) -> bool,
    ) -> Result<usize, LightGridError> {
        let sun_ray = quantize_sun_ray(sun_ray)?;
        if self.sky_pending() || sun_ray == self.committed_sky.sun_ray || budget == 0 {
            return Ok(0);
        }

        Ok(self.advance_sky(sun_ray, budget, &is_solid, &is_roofed))
    }

    fn advance_sky(
        &mut self,
        sun_ray: IVec2,
        budget: usize,
        is_solid: &impl Fn(IVec2) -> bool,
        is_roofed: &impl Fn(IVec2) -> bool,
    ) -> usize {
        let sky_build = &mut self.sky_build;
        if sky_build.sun_ray != sun_ray {
            sky_build.clear();
            sky_build.sun_ray = sun_ray;
        }

        let sample_exposure = |cell_index| exposure_at(self.origin, self.size.x, cell_index, sun_ray, is_solid, is_roofed);
        let mut evaluated_cells = 0;

        // Repair previously calculated cells first.
        while evaluated_cells < budget
            && let Some(cell_index) = sky_build.pending_repairs.pop_first()
        {
            sky_build.scanned_cells[cell_index as usize] = sample_exposure(cell_index);
            evaluated_cells += 1;
        }

        // Spend the remaining budget on unprocessed cells.
        let scan_start = sky_build.scanned_cells.len();
        let cell_count = self.exposure.len();
        let scan_end = scan_start.saturating_add(budget - evaluated_cells).min(cell_count);
        if scan_end > scan_start {
            // Reserve once without cloning or filling the entire exposure map.
            sky_build.scanned_cells.reserve_exact(cell_count - scan_start);
            let scan_range = u32::try_from(scan_start).unwrap()..u32::try_from(scan_end).unwrap();
            sky_build.scanned_cells.extend(scan_range.map(sample_exposure));
        }

        evaluated_cells + (scan_end - scan_start)
    }

    fn update_sky(&mut self, budget: usize, is_solid: &impl Fn(IVec2) -> bool, is_roofed: &impl Fn(IVec2) -> bool) -> usize {
        let cell_count = self.exposure.len();
        let mut evaluated_cells = 0;

        if self.sky_pending() {
            let mut target_sky = self.staged_sky;

            // Allow an outstanding requested scan to finish when the clock advances rapidly.
            if let Some(active_request) = self.sky_build.requested_sky
                && budget < cell_count
                && target_sky.sun_ray != self.committed_sky.sun_ray
                && target_sky.sun_ray != active_request.sun_ray
            {
                target_sky = active_request;
            }

            let scan_matches_target = self.sky_build.sun_ray == target_sky.sun_ray && !self.sky_build.scanned_cells.is_empty();
            let sky_ready = if budget >= cell_count && !scan_matches_target {
                // Synchronous users can rebuild directly into the existing exposure buffer.
                for cell_index in 0..self.size.x * self.size.y {
                    self.exposure[cell_index as usize] =
                        exposure_at(self.origin, self.size.x, cell_index, target_sky.sun_ray, is_solid, is_roofed);
                }

                evaluated_cells = cell_count;
                true
            } else if budget > 0 || scan_matches_target {
                // Continue an incremental or predicted scan.
                evaluated_cells = self.advance_sky(target_sky.sun_ray, budget, is_solid, is_roofed);
                self.sky_build.requested_sky = Some(target_sky);

                if self.sky_build.scanned_cells.len() == cell_count && self.sky_build.pending_repairs.is_empty() {
                    mem::swap(&mut self.exposure, &mut self.sky_build.scanned_cells);
                    true
                } else {
                    false
                }
            } else {
                false
            };

            // Publish exposure and its matching lighting conditions together.
            if sky_ready {
                self.sky_build.clear();
                self.committed_sky = target_sky;
                self.requires_full_rebuild = false;
                self.dirty_sky_cells.clear();
            }
        } else {
            // Returning to the currently committed direction cancels an outstanding request.
            if self.sky_build.requested_sky.is_some() {
                self.sky_build.clear();
            }

            // Brightness changes require no new visibility calculations.
            self.committed_sky = self.staged_sky;
        }

        // Local map edits remain responsive while the next exposure map is being calculated.
        for &cell_index in &self.dirty_sky_cells {
            self.exposure[cell_index as usize] = exposure_at(
                self.origin,
                self.size.x,
                cell_index,
                self.committed_sky.sun_ray,
                is_solid,
                is_roofed,
            );
            evaluated_cells += 1;
        }
        self.dirty_sky_cells.clear();

        evaluated_cells
    }

    /// Commit all staged changes immediately.
    /// Reuse any matching prepared sky.
    ///
    /// The `is_solid` callback may receive coordinates outside the grid.
    /// Return false for empty space.
    /// The `is_roofed` callback only receives coordinates inside the grid.
    pub fn flush(&mut self, is_solid: impl Fn(IVec2) -> bool, is_roofed: impl Fn(IVec2) -> bool) -> LightGridStats {
        self.flush_budgeted(usize::MAX, is_solid, is_roofed)
    }

    /// Spend at most `budget` cell evaluations on a full sky rebuild, including repairs.
    ///
    /// Local edits and point lights commit separately each tick and may require additional work.
    /// During initialisation and after [`Self::invalidate_all`], all exposure edits wait for the new map.
    /// A zero budget allows a prepared map to take effect without further rebuild work.
    ///
    /// The previous sky and its light levels stay visible until the replacement is complete.
    /// The grid finishes a requested direction before catching up to the latest one.
    /// Returning to the current direction cancels the request.
    /// A budget covering the entire grid forces the latest target immediately.
    ///
    /// The callbacks follow the same rules as [`Self::flush`].
    pub fn flush_budgeted(
        &mut self,
        budget: usize,
        is_solid: impl Fn(IVec2) -> bool,
        is_roofed: impl Fn(IVec2) -> bool,
    ) -> LightGridStats {
        let mut stats = LightGridStats {
            sky_cells: self.update_sky(budget, &is_solid, &is_roofed),
            ..default()
        };

        // Refresh artificial illumination.
        while let Some(light_id) = self.dirty_light_ids.pop_first() {
            let Some(mut cache) = self.light_caches.remove(&light_id) else {
                continue;
            };

            let previous_light = cache.committed;
            let staged_light = cache.staged;
            if cache.visibility_dirty || previous_light != staged_light {
                stats.lights_updated += 1;

                // Remove the old contribution before replacing any visibility weights.
                if let Some(light) = previous_light {
                    self.apply(&cache, light.power, false);
                }

                if let Some(light) = staged_light {
                    let geometry_changed = previous_light.map(|previous| (previous.position, previous.radius))
                        != Some((light.position, light.radius));

                    // A power change alone can reuse the cached visibility weights.
                    if geometry_changed || cache.visibility_dirty {
                        self.trace(light, &mut cache, &is_solid, &mut stats);
                    }
                    self.apply(&cache, light.power, true);
                }
            }

            // Only lights that remain on the grid need a cache for the next tick.
            if staged_light.is_some() {
                cache.committed = staged_light;
                cache.visibility_dirty = false;
                self.light_caches.insert(light_id, cache);
            }
        }

        stats
    }
}
