use std::ops::Range;

use bevy::prelude::*;

use crate::components::PointLight;

/// One visible lamp, with a range into the frame's shadow vertex buffer.
pub(crate) struct Candidate {
    pub(crate) id: Entity,
    pub(crate) priority: i16,
    pub(crate) light: PointLight,
    pub(crate) pos: Vec2,
    pub(crate) instance: [f32; 12],
    pub(crate) vertices: Range<usize>,
    pub(crate) desired: u16,
    pub(crate) side: u16,
}
