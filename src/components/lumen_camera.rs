use bevy::prelude::*;

/// Opt an orthographic, full-target 2D camera into directional lighting.
#[derive(Component, Default)]
pub struct LumenCamera {
    /// Display shadow opacity as greyscale instead of the lit scene.
    pub show_mask: bool,
}
