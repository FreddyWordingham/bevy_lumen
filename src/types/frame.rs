use bevy::{
    prelude::*,
    render::render_resource::{BufferUsages, RawBufferVec, TextureView},
};

use crate::{
    constants::TEXELS_PER_ATLAS_AXIS,
    resources::{CameraLightingStats, Lighting},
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
    pub(crate) roof_vertices: RawBufferVec<[f32; 3]>,
    /// Directional shadow triangles.
    pub(crate) sun_shadow_vertices: RawBufferVec<[f32; 3]>,
    /// Point shadow triangles in atlas clip space.
    pub(crate) atlas_vertices: RawBufferVec<[f32; 3]>,
    /// Ambient and directional lighting parameters.
    pub(crate) lighting_uniforms: RawBufferVec<[f32; 4]>,
    /// Centre, two radius vectors, RGB, tile origin and tile width.
    pub(crate) light_instances: RawBufferVec<[f32; 12]>,

    /// Optional signed colour correction for the current target size.
    pub(crate) sprite_corrections: Option<TextureView>,
    /// Camera dimensions, sunlight mask and point light map.
    pub(crate) screen_textures: Option<(UVec2, TextureView, TextureView)>,

    /// Previous requested resolutions and allocation statistics.
    pub(crate) atlas_state: AtlasState,
    /// Effective side of the per-camera point shadow texture.
    pub(crate) atlas_size: u16,
    /// Allocated only when a light needs a tile.
    pub(crate) atlas_texture: Option<TextureView>,
}

impl Default for Frame {
    fn default() -> Self {
        Self {
            stats: default(),
            encoded: false,
            receivers: ReceiverBatch::default(),
            roof_vertices: RawBufferVec::new(BufferUsages::VERTEX),
            sun_shadow_vertices: RawBufferVec::new(BufferUsages::VERTEX),
            atlas_vertices: RawBufferVec::new(BufferUsages::VERTEX),
            lighting_uniforms: RawBufferVec::new(BufferUsages::UNIFORM),
            light_instances: RawBufferVec::new(BufferUsages::VERTEX),
            sprite_corrections: None,
            screen_textures: None,
            atlas_state: AtlasState::default(),
            atlas_size: TEXELS_PER_ATLAS_AXIS,
            atlas_texture: None,
        }
    }
}

impl Frame {
    /// Reset per-view work before extraction.
    /// Keep reusable geometry on resize.
    pub(crate) fn begin(&mut self, lighting: &Lighting, atlas_size: u16, show_mask: bool, has_receiver_sprites: bool) {
        self.stats = default();
        self.encoded = false;
        self.roof_vertices.clear();
        self.sun_shadow_vertices.clear();
        self.atlas_vertices.clear();
        self.lighting_uniforms.clear();
        self.light_instances.clear();
        self.receivers.reset(!show_mask && has_receiver_sprites);

        // Match the three rows of the Sun uniform in lighting.wgsl.
        let sun = &lighting.directional_light;
        let direct_radiance = if sun.elevation > 0.0 { sun.radiance } else { Vec3::ZERO };
        let ambient_and_mask_flag = lighting.outdoor_ambient.extend(f32::from(show_mask));
        self.lighting_uniforms.push(ambient_and_mask_flag.to_array());
        self.lighting_uniforms.push(direct_radiance.extend(0.0).to_array());
        self.lighting_uniforms.push(lighting.indoor_ambient.extend(0.0).to_array());

        // Old coordinates and texture contents belong to a different atlas.
        if self.atlas_size == atlas_size {
            return;
        }

        self.atlas_size = atlas_size;
        self.atlas_texture = None;

        let atlas_state = &mut self.atlas_state;
        atlas_state.requested_sizes.clear();
        atlas_state.last_report = None;
        for cached_shadow in atlas_state.shadow_cache.values_mut() {
            cached_shadow.slot = None;
        }
    }
}
