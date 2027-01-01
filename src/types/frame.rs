use bevy::{
    prelude::*,
    render::render_resource::{BufferUsages, RawBufferVec, TextureView},
};

use crate::{
    resources::CameraLightingStats,
    types::{AtlasState, ReceiverBatch},
};

/// Reusable CPU and GPU resources for one camera.
pub(crate) struct Frame {
    /// Statistics accumulated for this frame.
    pub(crate) stats: CameraLightingStats,

    /// Whether the lighting pass completed encoding.
    pub(crate) encoded: bool,

    /// Owner-aware receiving surfaces for this camera.
    pub(crate) receivers: ReceiverBatch,

    /// Clip-space XY and coverage for each roof triangle vertex.
    pub(crate) roofs: RawBufferVec<[f32; 3]>,

    /// Directional shadow triangles.
    pub(crate) vertices: RawBufferVec<[f32; 3]>,

    /// Point shadow triangles in atlas clip space.
    pub(crate) atlas_vertices: RawBufferVec<[f32; 3]>,

    /// Ambient and directional lighting parameters.
    pub(crate) params: RawBufferVec<[f32; 4]>,

    /// Centre, two radius vectors, RGB, tile origin and tile width.
    pub(crate) points: RawBufferVec<[f32; 12]>,

    /// Optional signed colour correction for the current target size.
    pub(crate) correction: Option<TextureView>,

    /// Camera dimensions, sunlight mask and point light map.
    pub(crate) targets: Option<(UVec2, TextureView, TextureView)>,

    /// Previous requested resolutions and allocation statistics.
    pub(crate) atlas_state: AtlasState,

    /// Fixed resolution, independent of camera size.
    pub(crate) atlas: Option<TextureView>,
}

impl Default for Frame {
    fn default() -> Self {
        Self {
            stats: default(),
            encoded: false,
            receivers: ReceiverBatch::default(),
            roofs: RawBufferVec::new(BufferUsages::VERTEX),
            vertices: RawBufferVec::new(BufferUsages::VERTEX),
            atlas_vertices: RawBufferVec::new(BufferUsages::VERTEX),
            params: RawBufferVec::new(BufferUsages::UNIFORM),
            points: RawBufferVec::new(BufferUsages::VERTEX),
            correction: None,
            targets: None,
            atlas_state: AtlasState::default(),
            atlas: None,
        }
    }
}
