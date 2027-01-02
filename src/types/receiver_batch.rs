use std::{hash::Hash, ops::Range};

use bevy::{
    ecs::entity::EntityHashMap,
    platform::collections::HashMap,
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
    resources::CameraLightingStats,
    types::{Pipelines, Source},
};

/// Collect the sprite instances and lighting data for one camera.
pub(crate) struct ReceiverBatch {
    pub(crate) enabled: bool,
    pub(crate) lamps: Vec<Source>,

    // Sort by depth before grouping adjacent sprites that share a texture.
    pub(crate) draw_order: Vec<(f32, Entity)>,
    pub(crate) image_ids: Vec<AssetId<Image>>,

    // Each caster shares its outline across the lights and sprites in this batch.
    pub(crate) outline_offsets: EntityHashMap<usize>,
    pub(crate) sprite_instances: RawBufferVec<[f32; 26]>,
    pub(crate) light_records: RawBufferVec<[f32; 4]>,
    pub(crate) caster_planes: RawBufferVec<[f32; 4]>,
}

impl Default for ReceiverBatch {
    fn default() -> Self {
        Self {
            enabled: false,
            lamps: Vec::new(),
            draw_order: Vec::new(),
            image_ids: Vec::new(),
            outline_offsets: default(),
            sprite_instances: RawBufferVec::new(BufferUsages::VERTEX),
            light_records: RawBufferVec::new(BufferUsages::STORAGE),
            caster_planes: RawBufferVec::new(BufferUsages::STORAGE),
        }
    }
}

impl ReceiverBatch {
    pub(crate) fn reset(&mut self, enabled: bool) {
        self.enabled = enabled;
        self.lamps.clear();
        self.draw_order.clear();
        self.image_ids.clear();
        self.outline_offsets.clear();
        self.sprite_instances.clear();
        self.light_records.clear();
        self.caster_planes.clear();

        if enabled {
            // GPU bindings require nonempty buffers even if no light or caster reaches a sprite.
            self.light_records.push([0.0; 4]);
            self.caster_planes.push([0.0; 4]);
        }
    }

    pub(crate) fn push_lamp(
        &mut self,
        light: &PointLight,
        world_position: Vec2,
        light_instance: [f32; 12],
        excluded_owner: Option<Entity>,
    ) {
        if self.enabled {
            let radiance = Vec3::from_slice(&light_instance[6..9]);

            self.lamps
                .push(Source::point(light, world_position, radiance, excluded_owner));
        }
    }

    pub(crate) fn upload(&mut self, device: &RenderDevice, queue: &RenderQueue) {
        if self.image_ids.is_empty() || device.limits().max_storage_buffers_per_shader_stage < 2 {
            return;
        }

        // Each row takes 16 bytes and the shader reads its index as an exactly representable f32.
        let max_binding_bytes = device.limits().max_storage_buffer_binding_size;
        let max_buffer_rows = usize::try_from((max_binding_bytes / 16).min(1 << 24)).unwrap();
        if self.light_records.len().max(self.caster_planes.len()) > max_buffer_rows {
            self.image_ids.clear();
            return;
        }

        self.sprite_instances.write_buffer(device, queue);
        self.light_records.write_buffer(device, queue);
        self.caster_planes.write_buffer(device, queue);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn accumulate(
        &self,
        encoder: &mut CommandEncoder,
        point_map_target: RenderPassColorAttachment<'_>,
        correction_target: Option<RenderPassColorAttachment<'_>>,
        ground_inputs: (&TextureView, &BindingResource<'_>, &TextureView),
        shadow_atlas: &TextureView,
        light_instances: &RawBufferVec<[f32; 12]>,
        roof_vertices: &RawBufferVec<[f32; 3]>,
        device: &RenderDevice,
        gpu_images: &RenderAssets<GpuImage>,
        pipelines: &Pipelines,
        stats: &mut CameraLightingStats,
    ) {
        let Ok(light_count) = u32::try_from(light_instances.len()) else {
            return;
        };

        let mut point_pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("lumen point lights"),
            color_attachments: &[Some(point_map_target)],
            ..default()
        });

        // Roofs write coverage to the alpha channel of the point map.
        if let Ok(roof_vertex_count) = u32::try_from(roof_vertices.len())
            && roof_vertex_count > 0
            && let Some(roof_buffer) = roof_vertices.buffer()
        {
            point_pass.set_pipeline(&pipelines.roof_coverage);
            point_pass.set_vertex_buffer(0, *roof_buffer.slice(..));
            point_pass.draw(0..roof_vertex_count, 0..1);
        }

        // Add each light to the RGB channels while preserving roof coverage.
        if light_count > 0
            && let Some(light_buffer) = light_instances.buffer()
        {
            let atlas_bind_group = device.create_bind_group(
                "lumen atlas",
                &pipelines.point_light_layout,
                &BindGroupEntries::with_indices(((4, shadow_atlas), (5, &pipelines.atlas_sampler))),
            );

            point_pass.set_pipeline(&pipelines.point_lights);
            point_pass.set_bind_group(0, &atlas_bind_group, &[]);
            point_pass.set_vertex_buffer(0, *light_buffer.slice(..));
            point_pass.draw(0..6, 0..light_count);
        }

        // Finish writing the point map before the correction pass samples it.
        drop(point_pass);

        let (Some(sprite_target), Some((correction_pipeline, correction_layout))) =
            (correction_target, &pipelines.sprite_correction)
        else {
            return;
        };

        let mut correction_pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("lumen sprite corrections"),
            color_attachments: &[Some(sprite_target)],
            ..default()
        });
        correction_pass.set_pipeline(correction_pipeline);
        correction_pass.set_vertex_buffer(0, *self.sprite_instances.buffer().unwrap().slice(..));

        let (sun_mask, lighting_uniforms, point_map) = ground_inputs;
        draw_image_runs(
            &self.image_ids,
            |image_id| {
                let sprite_image = gpu_images.get(image_id)?;
                let sprite_bind_group = device.create_bind_group(
                    "lumen mixed sprites",
                    correction_layout,
                    &BindGroupEntries::with_indices((
                        (1, sun_mask),
                        (2, lighting_uniforms.clone()),
                        (3, point_map),
                        (6, &sprite_image.texture_view),
                        (7, &sprite_image.sampler),
                        (8, self.light_records.binding()?),
                        (9, self.caster_planes.binding()?),
                    )),
                );

                stats.receiver_bind_groups += 1;
                Some(sprite_bind_group)
            },
            |bind_group, instance_range| {
                correction_pass.set_bind_group(0, bind_group, &[]);
                stats.drawn_receivers += instance_range.len();
                correction_pass.draw(0..6, instance_range);
                stats.receiver_batches += 1;
            },
        );

        trace!(
            target: "bevy_lumen::batching",
            "receivers={} bind_groups={} draws={}",
            self.image_ids.len(),
            stats.receiver_bind_groups,
            stats.receiver_batches,
        );
    }
}

/// Preserve transparency order and resolve each image once per pass.
///
/// Missing images still occupy their original instance ranges.
fn draw_image_runs<ImageId: Copy + Eq + Hash, BindGroup>(
    image_ids: &[ImageId],
    mut resolve_bind_group: impl FnMut(ImageId) -> Option<BindGroup>,
    mut draw_instances: impl FnMut(&BindGroup, Range<u32>),
) {
    let mut bind_groups = HashMap::<ImageId, Option<BindGroup>>::default();
    let mut first_instance = 0_u32;

    for image_run in image_ids.chunk_by(|previous_image, next_image| previous_image == next_image) {
        let Ok(end_instance) = u32::try_from(first_instance as usize + image_run.len()) else {
            return;
        };
        let image_id = image_run[0];

        // A single image needs only one draw and no binding cache.
        if image_run.len() == image_ids.len() {
            if let Some(bind_group) = resolve_bind_group(image_id) {
                draw_instances(&bind_group, first_instance..end_instance);
            }
            return;
        }

        if let Some(bind_group) = bind_groups.entry(image_id).or_insert_with(|| resolve_bind_group(image_id)) {
            draw_instances(bind_group, first_instance..end_instance);
        }

        first_instance = end_instance;
    }
}
