use bevy::{
    prelude::*,
    render::render_resource::{BufferUsages, RawBufferVec, TextureView},
};

/// Reusable CPU and GPU resources for one camera.
pub(crate) struct Frame {
    pub(crate) vertices: RawBufferVec<[f32; 3]>,
    pub(crate) params: RawBufferVec<[f32; 4]>,
    /// Clip-space centre, X and Y radius vectors, linear RGB.
    pub(crate) points: RawBufferVec<[f32; 9]>,
    /// Target size, directional shadow mask and point-light map.
    pub(crate) targets: Option<(UVec2, TextureView, TextureView)>,
}

impl Default for Frame {
    fn default() -> Self {
        Self {
            vertices: RawBufferVec::new(BufferUsages::VERTEX),
            params: RawBufferVec::new(BufferUsages::UNIFORM),
            points: RawBufferVec::new(BufferUsages::VERTEX),
            targets: None,
        }
    }
}
