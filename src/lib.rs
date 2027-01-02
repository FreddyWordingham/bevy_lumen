//! Sample a configurable day/night cycle with [`Lighting::at_time`].
//! The game supplies time in fractional cycles and can resample with [`Lighting::set_time`].

mod components;
mod constants;
mod errors;
mod plugin;
mod resources;
mod sets;
mod settings;
mod systems;
mod types;
mod utils;

pub use components::{
    Emissive, GridLight, GridLightOffset, LightAnchor, LightFlicker, LumenCamera, PointLight, Roof, ShadowAtlasSettings,
    ShadowCaster, ShadowOwner, ShadowPriority, ShadowReceiver,
};
pub use errors::LightGridError;
pub use plugin::LumenPlugin;
#[cfg(feature = "gizmos")]
pub use resources::LumenGizmos;
pub use resources::{CameraLightingStats, IlluminationGrid, Lighting, LightingSettings, LightingStats, RoofIndex, ShadowIndex};
pub use sets::{LumenFixedUpdateSet, LumenPostUpdateSet};
pub use settings::{AmbientLightSettings, DayCycleSettings, DirectionalLightSettings, PointLightSettings};
pub use types::{
    CellLight, DirectionalLight, LightGridStats, OccluderShape, ShadowAtlasOverflow, ShadowFootprint, ShadowMesh,
    ShadowMobility,
};

/// Common imports for the lighting plugin and its settings.
pub mod prelude {
    #[cfg(feature = "gizmos")]
    pub use crate::LumenGizmos;
    pub use crate::{
        AmbientLightSettings, CameraLightingStats, CellLight, DayCycleSettings, DirectionalLight, DirectionalLightSettings,
        Emissive, GridLight, GridLightOffset, IlluminationGrid, LightAnchor, LightFlicker, LightGridError, LightGridStats,
        Lighting, LightingSettings, LightingStats, LumenCamera, LumenFixedUpdateSet, LumenPlugin, LumenPostUpdateSet,
        OccluderShape, PointLight, PointLightSettings, Roof, RoofIndex, ShadowAtlasOverflow, ShadowAtlasSettings, ShadowCaster,
        ShadowFootprint, ShadowIndex, ShadowMesh, ShadowMobility, ShadowOwner, ShadowPriority, ShadowReceiver,
    };
}
