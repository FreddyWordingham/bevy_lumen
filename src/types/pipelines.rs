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

const BASE: &str = include_str!("../shaders/lighting.wgsl");

const WITH_RECEIVERS: &str = concat!(
    include_str!("../shaders/lighting.wgsl"),
    "\n",
    include_str!("../shaders/receivers.wgsl"),
);

const fn attr(shader_location: u32, offset: u64, format: VertexFormat) -> VertexAttribute {
    VertexAttribute {
        format,
        offset,
        shader_location,
    }
}

const QUAD: RawVertexBufferLayout<'static> = RawVertexBufferLayout {
    array_stride: 104,
    step_mode: VertexStepMode::Instance,
    attributes: &[
        attr(0, 0, VertexFormat::Float32x4),
        attr(1, 16, VertexFormat::Float32x4),
        attr(2, 32, VertexFormat::Float32x4),
        attr(3, 48, VertexFormat::Float32x4),
        attr(4, 64, VertexFormat::Float32x4),
        attr(5, 80, VertexFormat::Float32x2),
        attr(6, 88, VertexFormat::Float32x4),
    ],
};

/// GPU pipelines shared by cameras using the same main texture format.
pub(crate) struct Pipelines {
    pub(crate) clear: RenderPipeline,
    pub(crate) mask: RenderPipeline,
    pub(crate) points: RenderPipeline,
    pub(crate) receiver: Option<(RenderPipeline, BindGroupLayout)>,
    pub(crate) mixed: Option<(RenderPipeline, BindGroupLayout)>,
    pub(crate) corrected: RenderPipeline,
    pub(crate) corrected_layout: BindGroupLayout,
    pub(crate) composite: RenderPipeline,
    pub(crate) point_layout: BindGroupLayout,
    pub(crate) layout: BindGroupLayout,
    pub(crate) sampler: Sampler,
}

impl Pipelines {
    pub(crate) fn new(device: &RenderDevice, format: TextureFormat) -> Self {
        let supported = device.limits().max_storage_buffers_per_shader_stage >= 2;

        let shader = device.create_and_validate_shader_module(ShaderModuleDescriptor {
            label: Some("lumen lighting"),

            source: ShaderSource::Wgsl(if supported { WITH_RECEIVERS } else { BASE }.into()),
        });

        // Shared directional and point shadow vertices.
        let vertices = [Some(RawVertexBufferLayout {
            array_stride: 12,

            step_mode: VertexStepMode::Vertex,

            attributes: &[attr(0, 0, VertexFormat::Float32x3)],
        })];

        // Twelve f32 values per point light.
        let instances = [Some(RawVertexBufferLayout {
            array_stride: 48,

            step_mode: VertexStepMode::Instance,

            attributes: &[
                attr(0, 0, VertexFormat::Float32x2),
                attr(1, 8, VertexFormat::Float32x2),
                attr(2, 16, VertexFormat::Float32x2),
                attr(3, 24, VertexFormat::Float32x3),
                attr(4, 36, VertexFormat::Float32x3),
            ],
        })];

        let blend = |operation| {
            let component = BlendComponent {
                src_factor: BlendFactor::One,
                dst_factor: BlendFactor::One,
                operation,
            };

            Some(BlendState {
                color: component,
                alpha: component,
            })
        };

        let build = |vs, fs, output, buffers: &[Option<RawVertexBufferLayout<'_>>], blend| {
            device.create_render_pipeline(&RawRenderPipelineDescriptor {
                label: Some(fs),

                layout: None,

                vertex: RawVertexState {
                    module: &shader,
                    entry_point: Some(vs),
                    compilation_options: default(),
                    buffers,
                },

                primitive: default(),

                depth_stencil: None,

                multisample: default(),

                fragment: Some(RawFragmentState {
                    module: &shader,

                    entry_point: Some(fs),

                    compilation_options: default(),

                    targets: &[Some(ColorTargetState {
                        format: output,
                        blend,
                        write_mask: ColorWrites::ALL,
                    })],
                }),

                multiview_mask: None,

                cache: None,
            })
        };

        let clear = build("mask_vertex", "mask_fragment", MASK, &vertices, None);

        let mask = build("mask_vertex", "mask_fragment", MASK, &vertices, blend(BlendOperation::Max));

        let additive = blend(BlendOperation::Add);

        let points = build("point_vertex", "point_fragment", POINT_MAP, &instances, additive);

        let surface = |fragment| {
            supported.then(|| {
                let alpha = Some(BlendState::ALPHA_BLENDING);

                let pipeline = build("receiver_vertex", fragment, POINT_MAP, &[Some(QUAD)], alpha);

                let layout = pipeline.get_bind_group_layout(0).into();

                (pipeline, layout)
            })
        };

        let receiver = surface("receiver_fragment");

        let mixed = surface("mixed_fragment");

        let corrected = build("fullscreen", "corrected", format, &[], None);

        let corrected_layout = corrected.get_bind_group_layout(0).into();

        let composite = build("fullscreen", "composite", format, &[], None);

        let point_layout = points.get_bind_group_layout(0).into();

        let layout = composite.get_bind_group_layout(0).into();

        let sampler = device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,

            min_filter: FilterMode::Linear,

            ..default()
        });

        Self {
            clear,
            mask,
            points,
            receiver,
            mixed,
            corrected,
            corrected_layout,
            composite,
            point_layout,
            layout,
            sampler,
        }
    }
}
