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

pub use components::{GridLight, GridLightOffset, PointLight, ShadowCaster};
#[cfg(feature = "render")]
pub use components::{LightAnchor, LumenCamera, ShadowAtlasSettings, ShadowOwner, ShadowPriority, ShadowReceiver};
pub use errors::LightGridError;
pub use plugin::LumenPlugin;
pub use resources::{IlluminationGrid, Lighting, LightingSettings, ShadowIndex};
pub use sets::{LumenFixedUpdateSet, LumenPostUpdateSet};
pub use settings::{AmbientLightSettings, DayCycleSettings, DirectionalLightSettings, PointLightSettings};
pub use types::{CellLight, DirectionalLight, LightGridStats, OccluderShape, ShadowFootprint, ShadowMesh, ShadowMobility};

/// Common imports for the lighting plugin and its settings.
pub mod prelude {
    pub use crate::{
        AmbientLightSettings, CellLight, DayCycleSettings, DirectionalLight, DirectionalLightSettings, GridLight,
        GridLightOffset, IlluminationGrid, LightGridError, LightGridStats, Lighting, LightingSettings, LumenFixedUpdateSet,
        LumenPlugin, LumenPostUpdateSet, OccluderShape, PointLight, PointLightSettings, ShadowCaster, ShadowFootprint,
        ShadowIndex, ShadowMesh, ShadowMobility,
    };
    #[cfg(feature = "render")]
    pub use crate::{LightAnchor, LumenCamera, ShadowAtlasSettings, ShadowOwner, ShadowPriority, ShadowReceiver};
}
