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

/// GPU pipelines shared by cameras using the same main texture format.
pub(crate) struct Pipelines {
    /// Replace existing mask values with supplied opacity.
    pub(crate) clear: RenderPipeline,
    /// Combine overlapping shadows using maximum opacity.
    pub(crate) mask: RenderPipeline,
    pub(crate) points: RenderPipeline,
    pub(crate) composite: RenderPipeline,
    pub(crate) point_layout: BindGroupLayout,
    pub(crate) layout: BindGroupLayout,
    pub(crate) sampler: Sampler,
}

impl Pipelines {
    pub(crate) fn new(device: &RenderDevice, format: TextureFormat) -> Self {
        let shader = device.create_and_validate_shader_module(ShaderModuleDescriptor {
            label: Some("lumen lighting"),

            source: ShaderSource::Wgsl(include_str!("../shaders/lighting.wgsl").into()),
        });

        let attr = |shader_location, offset, format| VertexAttribute {
            format,
            offset,
            shader_location,
        };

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

        let points = build(
            "point_vertex",
            "point_fragment",
            POINT_MAP,
            &instances,
            blend(BlendOperation::Add),
        );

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
            composite,
            point_layout,
            layout,
            sampler,
        }
    }
}
