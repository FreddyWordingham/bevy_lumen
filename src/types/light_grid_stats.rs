use bevy::prelude::Resource;

/// Work performed by one gameplay grid flush.
#[non_exhaustive]
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LightGridStats {
    /// Sky evaluations in this flush, including
    /// live edits and rebuild repairs.
    ///
    /// Separate calls to
    /// [`crate::IlluminationGrid::prepare_sky`]
    /// report their own work.
    pub sky_cells: usize,

    /// Lights whose contributions were updated.
    pub lights_updated: usize,

    /// Lights requiring new visibility calculations.
    pub lights_retraced: usize,

    /// Candidate cells tested across point light radii.
    pub light_rays: usize,
}
