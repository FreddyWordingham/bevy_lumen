use bevy::{
    prelude::*,
    render::{
        render_resource::{
            BindGroupLayout, BlendComponent, BlendFactor, BlendOperation, BlendState, ColorTargetState, ColorWrites,
            RawFragmentState, RawRenderPipelineDescriptor, RawVertexBufferLayout, RawVertexState, RenderPipeline,
            ShaderModuleDescriptor, ShaderSource, TextureFormat, VertexAttribute, VertexFormat, VertexStepMode,
        },
        renderer::RenderDevice,
    },
};

use crate::constants::{MASK, POINT_MAP};

/// GPU pipelines shared by cameras using the same
/// main texture format.
pub(crate) struct Pipelines {
    pub(crate) mask: RenderPipeline,
    pub(crate) points: RenderPipeline,
    pub(crate) composite: RenderPipeline,
    pub(crate) layout: BindGroupLayout,
}

impl Pipelines {
    pub(crate) fn new(device: &RenderDevice, format: TextureFormat) -> Self {
        let shader = device.create_and_validate_shader_module(ShaderModuleDescriptor {
            label: Some("lumen lighting"),

            source: ShaderSource::Wgsl(include_str!("../shaders/lighting.wgsl").into()),
        });

        // Construct a vertex attribute.
        let attr = |shader_location, offset, format| VertexAttribute {
            format,
            offset,
            shader_location,
        };

        // Directional shadow vertices.
        let vertices = [Some(RawVertexBufferLayout {
            array_stride: 12,

            step_mode: VertexStepMode::Vertex,

            attributes: &[attr(0, 0, VertexFormat::Float32x3)],
        })];

        // Point light instances.
        let instances = [Some(RawVertexBufferLayout {
            array_stride: 36,

            step_mode: VertexStepMode::Instance,

            attributes: &[
                attr(0, 0, VertexFormat::Float32x2),
                attr(1, 8, VertexFormat::Float32x2),
                attr(2, 16, VertexFormat::Float32x2),
                attr(3, 24, VertexFormat::Float32x3),
            ],
        })];

        // Both blending modes use the full source
        // and destination contributions.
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

        // Shared pipeline construction.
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

        let mask = build("mask_vertex", "mask_fragment", MASK, &vertices, blend(BlendOperation::Max));

        let points = build(
            "point_vertex",
            "point_fragment",
            POINT_MAP,
            &instances,
            blend(BlendOperation::Add),
        );

        let composite = build("fullscreen", "composite", format, &[], None);

        let layout = composite.get_bind_group_layout(0).into();

        Self {
            mask,
            points,
            composite,
            layout,
        }
    }
}
