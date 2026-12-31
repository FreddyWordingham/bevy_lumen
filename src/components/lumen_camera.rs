use bevy::prelude::*;

/// Opt a full-target orthographic 2D camera into Lumen lighting.
#[derive(Component, Default)]
pub struct LumenCamera {
    /// Display directional shadow opacity instead of the lit scene.
    pub show_mask: bool,
}
