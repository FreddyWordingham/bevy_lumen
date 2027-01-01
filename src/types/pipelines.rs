use bevy::{
    prelude::*,
    render::{
        render_resource::{
            BindGroupLayout, BlendComponent, BlendFactor, BlendOperation, BlendState, ColorTargetState, ColorWrites,
            FilterMode, RawFragmentState, RawRenderPipelineDescriptor, RawVertexBufferLayout, RawVertexState, RenderPipeline,
            Sampler, SamplerDescriptor, ShaderModuleDescriptor, ShaderSource, TextureFormat, VertexAttribute, VertexFormat,
            VertexStepMode,
        },
        renderer::RenderDevice,
    },
};

use crate::constants::{MASK, POINT_MAP};

const LIGHTING_SHADER: &str = include_str!("../shaders/lighting.wgsl");

const LIGHTING_WITH_RECEIVERS: &str = concat!(
    include_str!("../shaders/lighting.wgsl"),
    "\n",
    include_str!("../shaders/receivers.wgsl"),
);

const fn vertex_attribute(shader_location: u32, offset: u64, format: VertexFormat) -> VertexAttribute {
    VertexAttribute {
        format,
        offset,
        shader_location,
    }
}

// Roof coverage and shadow opacity share the same position and scalar vertex format.
const MASK_VERTEX_LAYOUT: RawVertexBufferLayout<'static> = RawVertexBufferLayout {
    array_stride: 12,
    step_mode: VertexStepMode::Vertex,
    attributes: &[vertex_attribute(0, 0, VertexFormat::Float32x3)],
};

// Each point light stores its centre, two axes, radiance and shadow atlas tile.
const LIGHT_INSTANCE_LAYOUT: RawVertexBufferLayout<'static> = RawVertexBufferLayout {
    array_stride: 48,
    step_mode: VertexStepMode::Instance,
    attributes: &[
        vertex_attribute(0, 0, VertexFormat::Float32x2),
        vertex_attribute(1, 8, VertexFormat::Float32x2),
        vertex_attribute(2, 16, VertexFormat::Float32x2),
        vertex_attribute(3, 24, VertexFormat::Float32x3),
        vertex_attribute(4, 36, VertexFormat::Float32x3),
    ],
};

// The byte offsets match the fields of receiver_vertex in receivers.wgsl.
const SPRITE_INSTANCE_LAYOUT: RawVertexBufferLayout<'static> = RawVertexBufferLayout {
    array_stride: 104,
    step_mode: VertexStepMode::Instance,
    attributes: &[
        vertex_attribute(0, 0, VertexFormat::Float32x4),
        vertex_attribute(1, 16, VertexFormat::Float32x4),
        vertex_attribute(2, 32, VertexFormat::Float32x4),
        vertex_attribute(3, 48, VertexFormat::Float32x4),
        vertex_attribute(4, 64, VertexFormat::Float32x4),
        vertex_attribute(5, 80, VertexFormat::Float32x2),
        vertex_attribute(6, 88, VertexFormat::Float32x4),
    ],
};

const fn blend_state(operation: BlendOperation) -> BlendState {
    let component = BlendComponent {
        src_factor: BlendFactor::One,
        dst_factor: BlendFactor::One,
        operation,
    };

    BlendState {
        color: component,
        alpha: component,
    }
}

/// Cameras with the same main texture format share these GPU pipelines.
pub(crate) struct Pipelines {
    pub(crate) clear_tiles: RenderPipeline,
    pub(crate) shadow_mask: RenderPipeline,
    pub(crate) point_lights: RenderPipeline,
    pub(crate) roof_coverage: RenderPipeline,

    pub(crate) sprite_correction: Option<(RenderPipeline, BindGroupLayout)>,
    pub(crate) corrected_composite: RenderPipeline,
    pub(crate) corrected_composite_layout: BindGroupLayout,
    pub(crate) composite: RenderPipeline,
    pub(crate) composite_layout: BindGroupLayout,

    pub(crate) point_light_layout: BindGroupLayout,
    pub(crate) atlas_sampler: Sampler,
}

impl Pipelines {
    pub(crate) fn new(device: &RenderDevice, scene_format: TextureFormat) -> Self {
        let supports_sprite_corrections = device.limits().max_storage_buffers_per_shader_stage >= 2;
        let shader_source = if supports_sprite_corrections {
            LIGHTING_WITH_RECEIVERS
        } else {
            LIGHTING_SHADER
        };
        let shader = device.create_and_validate_shader_module(ShaderModuleDescriptor {
            label: Some("lumen lighting"),
            source: ShaderSource::Wgsl(shader_source.into()),
        });

        let build_pipeline =
            |vertex_entry, fragment_entry, target_format, buffers: &[Option<RawVertexBufferLayout<'_>>], blend| {
                device.create_render_pipeline(&RawRenderPipelineDescriptor {
                    label: Some(fragment_entry),
                    layout: None,
                    vertex: RawVertexState {
                        module: &shader,
                        entry_point: Some(vertex_entry),
                        compilation_options: default(),
                        buffers,
                    },
                    primitive: default(),
                    depth_stencil: None,
                    multisample: default(),
                    fragment: Some(RawFragmentState {
                        module: &shader,
                        entry_point: Some(fragment_entry),
                        compilation_options: default(),
                        targets: &[Some(ColorTargetState {
                            format: target_format,
                            blend,
                            write_mask: ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                    cache: None,
                })
            };

        // Updating a tile first clears its old opacity and then keeps the greatest new opacity.
        let mask_vertices = [Some(MASK_VERTEX_LAYOUT)];
        let clear_tiles = build_pipeline("mask_vertex", "mask_fragment", MASK, &mask_vertices, None);
        let shadow_mask = build_pipeline(
            "mask_vertex",
            "mask_fragment",
            MASK,
            &mask_vertices,
            Some(blend_state(BlendOperation::Max)),
        );

        // Accumulate light in RGB and store the greatest roof coverage in alpha.
        let light_instances = [Some(LIGHT_INSTANCE_LAYOUT)];
        let additive_blend = Some(blend_state(BlendOperation::Add));
        let point_lights = build_pipeline("point_vertex", "point_fragment", POINT_MAP, &light_instances, additive_blend);
        let roof_coverage = build_pipeline(
            "mask_vertex",
            "roof_fragment",
            POINT_MAP,
            &mask_vertices,
            Some(blend_state(BlendOperation::Max)),
        );

        let sprite_correction = supports_sprite_corrections.then(|| {
            let alpha_blend = Some(BlendState::ALPHA_BLENDING);
            let pipeline = build_pipeline(
                "receiver_vertex",
                "mixed_fragment",
                POINT_MAP,
                &[Some(SPRITE_INSTANCE_LAYOUT)],
                alpha_blend,
            );
            let correction_layout = pipeline.get_bind_group_layout(0).into();
            (pipeline, correction_layout)
        });

        let corrected_composite = build_pipeline("fullscreen", "corrected", scene_format, &[], None);
        let corrected_composite_layout = corrected_composite.get_bind_group_layout(0).into();
        let composite = build_pipeline("fullscreen", "composite", scene_format, &[], None);
        let composite_layout = composite.get_bind_group_layout(0).into();

        let point_light_layout = point_lights.get_bind_group_layout(0).into();
        let atlas_sampler = device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..default()
        });

        Self {
            clear_tiles,
            shadow_mask,
            point_lights,
            roof_coverage,
            sprite_correction,
            corrected_composite,
            corrected_composite_layout,
            composite,
            composite_layout,
            point_light_layout,
            atlas_sampler,
        }
    }
}
