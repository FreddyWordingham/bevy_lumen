use bevy::{
    ecs::entity::EntityHashMap,
    prelude::*,
    render::{
        render_asset::RenderAssets,
        render_resource::{
            BindGroupEntries, BindingResource, BufferUsages, CommandEncoder, RawBufferVec, RenderPassColorAttachment,
            RenderPassDescriptor, TextureView,
        },
        renderer::{RenderDevice, RenderQueue},
        texture::GpuImage,
    },
};

use crate::{
    components::PointLight,
    types::{Pipelines, Source},
};

pub(crate) struct ReceiverBatch {
    pub(crate) enabled: bool,
    pub(crate) lamps: Vec<Source>,
    pub(crate) order: Vec<(f32, Entity)>,
    pub(crate) images: Vec<AssetId<Image>>,
    pub(crate) starts: EntityHashMap<usize>,
    pub(crate) quads: RawBufferVec<[f32; 26]>,
    pub(crate) rays: RawBufferVec<[f32; 4]>,
    pub(crate) planes: RawBufferVec<[f32; 4]>,
}

impl Default for ReceiverBatch {
    fn default() -> Self {
        Self {
            enabled: false,
            lamps: Vec::new(),
            order: Vec::new(),
            images: Vec::new(),
            starts: default(),
            quads: RawBufferVec::new(BufferUsages::VERTEX),
            rays: RawBufferVec::new(BufferUsages::STORAGE),
            planes: RawBufferVec::new(BufferUsages::STORAGE),
        }
    }
}

impl ReceiverBatch {
    pub(crate) fn reset(&mut self, enabled: bool) {
        self.enabled = enabled;

        self.lamps.clear();
        self.order.clear();
        self.images.clear();
        self.starts.clear();

        self.quads.clear();
        self.rays.clear();
        self.planes.clear();

        if enabled {
            // Ensure nonempty storage buffer bindings.
            self.rays.push([0.0; 4]);
            self.planes.push([0.0; 4]);
        }
    }

    pub(crate) fn lamp(&mut self, light: &PointLight, pos: Vec2, instance: [f32; 12]) {
        if self.enabled {
            let h = light.height;

            self.lamps.push(Source {
                xyz: pos.extend(if h.is_finite() { h } else { 0.0 }),
                radius: light.radius,
                rgb: Vec3::from_slice(&instance[6..9]),
                shadows: light.shadows && h.is_finite() && h > 0.0,
            });
        }
    }

    pub(crate) fn upload(&mut self, device: &RenderDevice, queue: &RenderQueue) {
        if self.images.is_empty() || device.limits().max_storage_buffers_per_shader_stage < 2 {
            return;
        }

        // Every row index sent as f32 must be exact.
        let bytes = device.limits().max_storage_buffer_binding_size;

        let limit = usize::try_from((bytes / 16).min(1 << 24)).unwrap();

        if self.rays.len().max(self.planes.len()) > limit {
            self.images.clear();

            return;
        }

        self.quads.write_buffer(device, queue);
        self.rays.write_buffer(device, queue);
        self.planes.write_buffer(device, queue);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn accumulate(
        &self,
        encoder: &mut CommandEncoder,

        output: RenderPassColorAttachment<'_>,

        correction: Option<RenderPassColorAttachment<'_>>,

        ground: (&TextureView, &BindingResource<'_>, &TextureView),

        atlas: &TextureView,

        lights: &RawBufferVec<[f32; 12]>,
        roofs: &RawBufferVec<[f32; 3]>,

        device: &RenderDevice,

        gpu: &RenderAssets<GpuImage>,

        p: &Pipelines,
    ) {
        let Ok(instances) = u32::try_from(lights.len()) else {
            return;
        };

        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("lumen point lights"),

            color_attachments: &[Some(output)],

            ..default()
        });

        // Alpha starts at zero. Overlapping roof polygons take the maximum.
        if let Ok(count) = u32::try_from(roofs.len())
            && count > 0
            && let Some(buffer) = roofs.buffer()
        {
            pass.set_pipeline(&p.roof);
            pass.set_vertex_buffer(0, *buffer.slice(..));
            pass.draw(0..count, 0..1);
        }

        // Point fragments add RGB and zero alpha.
        if instances > 0
            && let Some(buffer) = lights.buffer()
        {
            let group = device.create_bind_group(
                "lumen atlas",
                &p.point_layout,
                &BindGroupEntries::with_indices(((4, atlas), (5, &p.sampler))),
            );

            pass.set_pipeline(&p.points);

            pass.set_bind_group(0, &group, &[]);

            pass.set_vertex_buffer(0, *buffer.slice(..));

            pass.draw(0..6, 0..instances);
        }

        // The correction pass samples the completed point and roof map.
        drop(pass);
        let (Some(output), Some((pipeline, layout))) = (correction, &p.mixed) else {
            return;
        };

        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("lumen sprite corrections"),
            color_attachments: &[Some(output)],
            ..default()
        });
        pass.set_pipeline(pipeline);
        pass.set_vertex_buffer(0, *self.quads.buffer().unwrap().slice(..));

        let (mask, params, points) = ground;
        let mut start = 0;

        for group in self.images.chunk_by(|a, b| a == b) {
            let end = start + u32::try_from(group.len()).unwrap();
            if let Some(image) = gpu.get(group[0]) {
                let bindings = device.create_bind_group(
                    "lumen mixed sprites",
                    layout,
                    &BindGroupEntries::with_indices((
                        (1, mask),
                        (2, params.clone()),
                        (3, points),
                        (6, &image.texture_view),
                        (7, &image.sampler),
                        (8, self.rays.binding().unwrap()),
                        (9, self.planes.binding().unwrap()),
                    )),
                );
                pass.set_bind_group(0, &bindings, &[]);
                pass.draw(0..6, start..end);
            }
            start = end;
        }
    }
}
