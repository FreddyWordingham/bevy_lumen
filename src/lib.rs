mod components;
mod plugin;
mod resources;
mod types;

pub use components::PointLight;
pub use plugin::LumenPlugin;
pub use resources::{Lighting, LightingSettings};
pub use types::DirectionalLight;

pub mod prelude {
    pub use crate::{DirectionalLight, Lighting, LightingSettings, LumenPlugin, PointLight};
}
