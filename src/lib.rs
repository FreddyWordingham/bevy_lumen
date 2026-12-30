//! Sample a configurable day/night cycle with [`Lighting::at_time`].
//! The game supplies time in fractional cycles and can resample with [`Lighting::set_time`].

mod components;
mod plugin;
mod resources;
mod settings;
mod types;
mod utils;

pub use components::PointLight;
pub use plugin::LumenPlugin;
pub use resources::{Lighting, LightingSettings};
pub use settings::{AmbientLightSettings, DayCycleSettings, DirectionalLightSettings, PointLightSettings};
pub use types::DirectionalLight;

/// Common imports for the lighting plugin and its settings.
pub mod prelude {
    pub use crate::{
        AmbientLightSettings, DayCycleSettings, DirectionalLight, DirectionalLightSettings, Lighting, LightingSettings,
        LumenPlugin, PointLight, PointLightSettings,
    };
}
