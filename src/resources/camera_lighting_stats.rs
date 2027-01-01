/// Work encoded for one camera, including the CPU preparation behind it.
///
/// Counts describe a single frame.
/// They are independent of GPU execution time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct CameraLightingStats {
    // Point lights.
    /// Ground lights passing culling, including those dropped by the atlas.
    pub visible_lights: usize,
    /// Additional offscreen candidates for anchored samples only.
    pub anchor_only_lights: usize,
    /// Ground lights allocated an atlas tile.
    pub shadowed_lights: usize,
    /// Ground lights rejected for lack of a required shadow tile.
    pub dropped_lights: usize,
    /// Lights that needed a tile but were rendered without shadows on overflow.
    pub fallback_lights: usize,

    // Shadow atlas.
    /// Effective side after device limits, even before lazy texture creation.
    pub atlas_size: u16,
    /// Maximum number of minimum-sized tiles for this camera.
    pub atlas_capacity: usize,
    /// Point light and caster projections evaluated, including overflow checks.
    pub shadow_projections: usize,
    /// Tiles refreshed by this pass.
    pub atlas_tiles_redrawn: usize,
    /// Tiles retained unchanged.
    pub atlas_tiles_reused: usize,
    /// Tile counts by side length in texels, ordered 64, 128, 256, 512, 1024, 2048.
    pub atlas_tiles_by_size: [usize; 6],
    /// Point shadow triangles, excluding partial-clear quads.
    pub atlas_triangles: usize,

    // Shadow receivers.
    /// Prepared correction quads, including emissive sprites.
    pub visible_receivers: usize,
    /// Correction instances actually drawn.
    pub drawn_receivers: usize,
    /// Correction draw calls, counting repeated image runs separately.
    pub receiver_batches: usize,
    /// Image bind groups created for those draws.
    pub receiver_bind_groups: usize,

    // Environmental lighting.
    /// Roof polygons that produced at least one triangle.
    pub visible_roofs: usize,
    /// Roof coverage triangles.
    pub roof_triangles: usize,
    /// Sun shadow triangles.
    pub directional_triangles: usize,
}

impl CameraLightingStats {
    /// Fraction of the effective atlas area reserved by admitted lights.
    #[must_use]
    pub fn atlas_utilisation(&self) -> f32 {
        if self.atlas_size == 0 {
            return 0.0;
        }

        let mut tile_width_fraction = 64.0 / f32::from(self.atlas_size);
        let mut used_fraction = 0.0;

        for tile_count in self.atlas_tiles_by_size {
            // At most 4096 tiles fit in the largest atlas.
            let tiles_of_size = f32::from(u16::try_from(tile_count).unwrap_or(u16::MAX));
            used_fraction = tiles_of_size.mul_add(tile_width_fraction * tile_width_fraction, used_fraction);
            tile_width_fraction *= 2.0;
        }

        used_fraction
    }

    /// Ground lights submitted, with or without a shadow tile.
    #[must_use]
    pub const fn rendered_lights(&self) -> usize {
        self.visible_lights.saturating_sub(self.dropped_lights)
    }
}
