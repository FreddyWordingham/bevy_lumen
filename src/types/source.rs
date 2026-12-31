use bevy::prelude::*;

#[derive(Clone, Copy)]
pub(crate) struct Source {
    pub(crate) xyz: Vec3,
    pub(crate) radius: f32,
    pub(crate) rgb: Vec3,
    pub(crate) shadows: bool,
}
