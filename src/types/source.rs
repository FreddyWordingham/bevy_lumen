use bevy::prelude::*;

use crate::components::PointLight;

#[derive(Clone, Copy)]
pub(crate) struct Source {
    pub(crate) xyz: Vec3,
    pub(crate) radius: f32,
    pub(crate) rgb: Vec3,
    pub(crate) shadows: bool,
}

impl Source {
    /// Use the same height and shadow rules on both sides of the camera edge.
    pub(crate) fn point(light: &PointLight, pos: Vec2, rgb: Vec3) -> Self {
        let h = light.height;

        Self {
            xyz: pos.extend(if h.is_finite() { h } else { 0.0 }),
            radius: light.radius,
            rgb,
            shadows: light.shadows && h.is_finite() && h > 0.0,
        }
    }
}
