/// Work encoded for one camera, including the CPU preparation behind it.
///
/// Counts describe a single frame.
/// They are independent of GPU execution time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct CameraLightingStats {
    // Point lights.
    /// Ground lights passing culling, including
    /// those dropped by the atlas.
    pub visible_lights: usize,

    /// Additional offscreen candidates for
    /// anchored samples only.
    pub anchor_only_lights: usize,

    /// Ground lights allocated an atlas tile.
    pub shadowed_lights: usize,

    /// Ground lights rejected for lack of
    /// a required shadow tile.
    pub dropped_lights: usize,

    // Shadow atlas.
    /// Point light and caster projections evaluated,
    /// including overflow checks.
    pub shadow_projections: usize,

    /// Tiles refreshed by this pass.
    pub atlas_tiles_redrawn: usize,

    /// Tiles retained unchanged.
    pub atlas_tiles_reused: usize,

    /// Tile counts by side length in texels,
    /// ordered 64, 128, 256, 512, 1024, 2048.
    pub atlas_tiles_by_size: [usize; 6],

    /// Point shadow triangles, excluding
    /// partial-clear quads.
    pub atlas_triangles: usize,

    // Shadow receivers.
    /// Prepared correction quads, including
    /// emissive sprites.
    pub visible_receivers: usize,

    /// Correction instances actually drawn.
    pub drawn_receivers: usize,

    /// Correction draw calls, counting repeated
    /// image runs separately.
    pub receiver_batches: usize,

    /// Image bind groups created for those draws.
    pub receiver_bind_groups: usize,

    // Environmental lighting.
    /// Roof polygons that produced at least
    /// one triangle.
    pub visible_roofs: usize,

    /// Roof coverage triangles.
    pub roof_triangles: usize,

    /// Sun shadow triangles.
    pub directional_triangles: usize,
}

impl CameraLightingStats {
    /// Ground lights submitted, with or without
    /// a shadow tile.
    #[must_use]
    pub const fn rendered_lights(&self) -> usize {
        self.visible_lights.saturating_sub(self.dropped_lights)
    }
}
