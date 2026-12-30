mod components;
mod plugin;

pub use components::PointLight;
pub use plugin::LumenPlugin;

pub mod prelude {
    pub use crate::{LumenPlugin, PointLight};
}
