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

/// One byte of shadow opacity per pixel.
const MASK: TextureFormat = TextureFormat::R8Unorm;

/// GPU pipelines shared by cameras using the same main texture format.
pub(crate) struct Pipelines {
    pub(crate) mask: RenderPipeline,
    pub(crate) composite: RenderPipeline,
    pub(crate) layout: BindGroupLayout,
}

impl Pipelines {
    pub(crate) fn new(device: &RenderDevice, format: TextureFormat) -> Self {
        let shader = device.create_and_validate_shader_module(ShaderModuleDescriptor {
            label: Some("lumen sun"),
            source: ShaderSource::Wgsl(include_str!("../shaders/sun.wgsl").into()),
        });

        // Three f32 values per shadow vertex.
        let vertices = [Some(RawVertexBufferLayout {
            array_stride: 12,
            step_mode: VertexStepMode::Vertex,
            attributes: &[VertexAttribute {
                format: VertexFormat::Float32x3,
                offset: 0,
                shader_location: 0,
            }],
        })];

        // Overlapping shadows retain the highest opacity.
        let max = BlendComponent {
            src_factor: BlendFactor::One,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Max,
        };

        let build = |vs, fs, output, mask: bool| {
            device.create_render_pipeline(&RawRenderPipelineDescriptor {
                label: Some(fs),

                layout: None,

                vertex: RawVertexState {
                    module: &shader,
                    entry_point: Some(vs),
                    compilation_options: default(),
                    buffers: if mask { &vertices } else { &[] },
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
                        blend: mask.then_some(BlendState { color: max, alpha: max }),
                        write_mask: ColorWrites::ALL,
                    })],
                }),

                multiview_mask: None,
                cache: None,
            })
        };

        let mask = build("mask_vertex", "mask_fragment", MASK, true);
        let composite = build("fullscreen", "composite", format, false);
        let layout = composite.get_bind_group_layout(0).into();

        Self { mask, composite, layout }
    }
}
