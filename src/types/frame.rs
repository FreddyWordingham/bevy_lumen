use bevy::{
    prelude::*,
    render::render_resource::{BufferUsages, RawBufferVec, TextureView},
};

/// Reusable CPU and GPU resources for one camera.
pub(crate) struct Frame {
    pub(crate) vertices: RawBufferVec<[f32; 3]>,
    pub(crate) params: RawBufferVec<[f32; 4]>,
    pub(crate) mask: Option<(UVec2, TextureView)>,
}

impl Default for Frame {
    fn default() -> Self {
        Self {
            vertices: RawBufferVec::new(BufferUsages::VERTEX),
            params: RawBufferVec::new(BufferUsages::UNIFORM),
            mask: None,
        }
    }
}
