use std::collections::HashMap;

use bevy::{
    prelude::*,
    render::{
        render_asset::RenderAssets,
        render_resource::{
            BindGroupEntries, BindingResource, CommandEncoder, Extent3d, LoadOp, Operations, RawBufferVec,
            RenderPassColorAttachment, RenderPassDescriptor, StoreOp, TextureDescriptor, TextureDimension, TextureFormat,
            TextureUsages, TextureView,
        },
        renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery},
        sync_world::MainEntity,
        texture::GpuImage,
        view::{ResolvedCompositingSpace, ViewTarget},
    },
};

use crate::{
    constants::{MASK, POINT_MAP},
    resources::Frames,
    types::{Frame, Pipelines},
};

/// Create a lighting texture.
fn texture(device: &RenderDevice, size: UVec2, format: TextureFormat, label: &str) -> TextureView {
    device
        .create_texture(&TextureDescriptor {
            label: Some(label),
            size: Extent3d {
                width: size.x,
                height: size.y,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&default())
}

/// Clear the destination before rendering.
fn attachment(view: &TextureView) -> RenderPassColorAttachment<'_> {
    RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: Operations {
            load: LoadOp::Clear(default()),
            store: StoreOp::Store,
        },
    }
}

/// Resize the shadow mask and point map together when the camera target changes.
fn prepare_screen_textures(frame: &mut Frame, device: &RenderDevice, target_size: UVec2) {
    if frame
        .screen_textures
        .as_ref()
        .is_none_or(|(previous_size, _, _)| *previous_size != target_size)
    {
        // The next receiver batch will allocate a correction texture at the new size.
        frame.sprite_corrections = None;
        frame.screen_textures = Some((
            target_size,
            texture(device, target_size, MASK, "lumen sun mask"),
            texture(device, target_size, POINT_MAP, "lumen point map"),
        ));
    }
}

/// Render shadow triangles and clear only the dirty tiles on partial atlas updates.
fn render_mask(
    encoder: &mut CommandEncoder,
    label: &str,
    mask_texture: &TextureView,
    mask_vertices: &RawBufferVec<[f32; 3]>,
    shadow_vertex_count: usize,
    pipelines: &Pipelines,
) -> Option<()> {
    let total_vertex_count = u32::try_from(mask_vertices.len()).ok()?;
    let shadow_vertex_count = u32::try_from(shadow_vertex_count).ok()?;
    let mut mask_attachment = attachment(mask_texture);

    // Partial updates append clearing quads after the shadow vertices.
    // Load the old atlas to preserve tiles that do not need a redraw.
    if shadow_vertex_count < total_vertex_count {
        mask_attachment.ops.load = LoadOp::Load;
    }

    let mut mask_pass = encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(mask_attachment)],
        ..default()
    });

    if total_vertex_count > 0 {
        mask_pass.set_vertex_buffer(0, *mask_vertices.buffer()?.slice(..));

        // Clear the dirty rectangles before drawing their replacement geometry.
        if shadow_vertex_count < total_vertex_count {
            mask_pass.set_pipeline(&pipelines.clear_tiles);
            mask_pass.draw(shadow_vertex_count..total_vertex_count, 0..1);
        }

        mask_pass.set_pipeline(&pipelines.shadow_mask);
        mask_pass.draw(0..shadow_vertex_count, 0..1);
    }

    Some(())
}

/// Apply ground lighting and any sprite corrections in a single full-screen pass.
fn composite_scene(
    encoder: &mut CommandEncoder,
    view_target: &ViewTarget,
    device: &RenderDevice,
    pipelines: &Pipelines,
    ground_inputs: (&TextureView, BindingResource<'_>, &TextureView),
    sprite_corrections: Option<&TextureView>,
) {
    let (sun_mask, lighting_uniforms, point_map) = ground_inputs;
    let post_process = view_target.post_process_write();
    let (composite_pipeline, composite_bind_group) = if let Some(correction_texture) = sprite_corrections {
        let entries = BindGroupEntries::with_indices((
            (0, post_process.source),
            (1, sun_mask),
            (2, lighting_uniforms),
            (3, point_map),
            (10, correction_texture),
        ));
        (
            &pipelines.corrected_composite,
            device.create_bind_group("lumen corrected", &pipelines.corrected_composite_layout, &entries),
        )
    } else {
        let entries = BindGroupEntries::sequential((post_process.source, sun_mask, lighting_uniforms, point_map));
        (
            &pipelines.composite,
            device.create_bind_group("lumen lighting", &pipelines.composite_layout, &entries),
        )
    };

    let mut composite_pass = encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("lumen composite"),
        color_attachments: &[Some(attachment(post_process.destination))],
        ..default()
    });
    composite_pass.set_pipeline(composite_pipeline);
    composite_pass.set_bind_group(0, &composite_bind_group, &[]);
    composite_pass.draw(0..3, 0..1);
}

/// Render shadow masks, point lights and final illumination.
#[allow(clippy::needless_pass_by_value, clippy::too_many_arguments)]
pub(crate) fn draw(
    view: ViewQuery<(&MainEntity, &ViewTarget, Option<&ResolvedCompositingSpace>)>,
    mut frames: ResMut<Frames>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    gpu_images: Res<RenderAssets<GpuImage>>,
    mut context: RenderContext,
    mut pipelines_by_format: Local<HashMap<TextureFormat, Pipelines>>,
) {
    let (camera_entity, view_target, compositing_space) = view.into_inner();
    let Some(frame) = frames.0.get_mut(&camera_entity.id()) else {
        return;
    };

    if ResolvedCompositingSpace::space(compositing_space).is_some() {
        return;
    }

    let scene_format = view_target.main_texture_format();
    let pipelines = pipelines_by_format
        .entry(scene_format)
        .or_insert_with(|| Pipelines::new(&device, scene_format));

    let main_texture = view_target.main_texture();
    let target_size = uvec2(main_texture.width(), main_texture.height());
    prepare_screen_textures(frame, &device, target_size);
    let Some((_, sun_mask, point_map)) = &frame.screen_textures else {
        return;
    };

    let shadow_atlas: &TextureView = if frame.atlas_state.requested_sizes.is_empty() {
        // The shader needs a valid texture binding but skips sampling when all tile widths are zero.
        sun_mask
    } else {
        let atlas_size = UVec2::splat(u32::from(frame.atlas_size));
        frame
            .atlas_texture
            .get_or_insert_with(|| texture(&device, atlas_size, MASK, "lumen atlas"))
    };

    frame.roof_vertices.write_buffer(&device, &queue);
    frame.sun_shadow_vertices.write_buffer(&device, &queue);
    frame.atlas_vertices.write_buffer(&device, &queue);
    frame.light_instances.write_buffer(&device, &queue);
    frame.lighting_uniforms.write_buffer(&device, &queue);

    // Count prepared sprites before upload can discard unsupported receiver batches.
    frame.stats.visible_receivers = frame.receivers.image_ids.len();
    frame.stats.directional_triangles = frame.sun_shadow_vertices.len() / 3;
    frame.receivers.upload(&device, &queue);

    let Some(lighting_uniforms) = frame.lighting_uniforms.binding() else {
        return;
    };

    let encoder = context.command_encoder();
    if render_mask(
        encoder,
        "lumen sun mask",
        sun_mask,
        &frame.sun_shadow_vertices,
        frame.sun_shadow_vertices.len(),
        pipelines,
    )
    .is_none()
    {
        return;
    }

    // Keep the redraw pending until the encoder accepts the complete atlas update.
    if frame.atlas_state.redraw_pending {
        if render_mask(
            encoder,
            "lumen atlas",
            shadow_atlas,
            &frame.atlas_vertices,
            frame.atlas_state.shadow_vertex_count,
            pipelines,
        )
        .is_none()
        {
            return;
        }
        frame.atlas_state.redraw_pending = false;
    }

    let batch = &frame.receivers;
    let needs_corrections = !batch.image_ids.is_empty() && pipelines.sprite_correction.is_some();
    let sprite_corrections = needs_corrections.then(|| {
        &*frame
            .sprite_corrections
            .get_or_insert_with(|| texture(&device, target_size, POINT_MAP, "lumen sprite corrections"))
    });

    batch.accumulate(
        encoder,
        attachment(point_map),
        sprite_corrections.map(attachment),
        (sun_mask, &lighting_uniforms, point_map),
        shadow_atlas,
        &frame.light_instances,
        &frame.roof_vertices,
        &device,
        &gpu_images,
        pipelines,
        &mut frame.stats,
    );

    composite_scene(
        encoder,
        view_target,
        &device,
        pipelines,
        (sun_mask, lighting_uniforms, point_map),
        sprite_corrections,
    );

    // Only publish statistics for frames that reached the composite pass.
    frame.encoded = true;
}
