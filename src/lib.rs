mod components;
mod plugin;
mod types;

pub use components::PointLight;
pub use plugin::LumenPlugin;
pub use types::DirectionalLight;

pub mod prelude {
    pub use crate::{DirectionalLight, LumenPlugin, PointLight};
}
