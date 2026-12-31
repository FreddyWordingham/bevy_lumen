use bevy::prelude::Resource;

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LightGridStats {
    /// Cells whose sky or roof exposure was recalculated.
    pub sky_cells: usize,
    /// Lights whose contributions were updated.
    pub lights_updated: usize,
    /// Lights requiring new visibility calculations.
    pub lights_retraced: usize,
    /// Candidate cells tested across point light radii.
    pub light_rays: usize,
}
