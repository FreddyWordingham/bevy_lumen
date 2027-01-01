use std::collections::HashMap;

use bevy::{
    prelude::*,
    render::{
        render_asset::RenderAssets,
        render_resource::{
            BindGroupEntries, CommandEncoder, Extent3d, LoadOp, Operations, RawBufferVec, RenderPassColorAttachment,
            RenderPassDescriptor, StoreOp, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureView,
        },
        renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery},
        sync_world::MainEntity,
        texture::GpuImage,
        view::{ResolvedCompositingSpace, ViewTarget},
    },
};

use crate::{
    constants::{MASK, POINT_MAP, TEXELS_PER_ATLAS_AXIS},
    resources::Frames,
    types::Pipelines,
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

/// A suffix of zero-opacity quads means a partial update.
fn render_mask(
    encoder: &mut CommandEncoder,
    label: &str,
    output: &TextureView,
    data: &RawBufferVec<[f32; 3]>,
    split: usize,
    p: &Pipelines,
) -> Option<()> {
    let count = u32::try_from(data.len()).ok()?;

    let split = u32::try_from(split).ok()?;

    let mut color = attachment(output);

    // Preserve the previous contents when only
    // some atlas tiles are being updated.
    if split < count {
        color.ops.load = LoadOp::Load;
    }

    let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some(label),

        color_attachments: &[Some(color)],

        ..default()
    });

    if count > 0 {
        pass.set_vertex_buffer(0, *data.buffer()?.slice(..));

        // First overwrite dirty rectangles with zero.
        if split < count {
            pass.set_pipeline(&p.clear);

            pass.draw(split..count, 0..1);
        }

        // Then render the replacement shadow geometry.
        pass.set_pipeline(&p.mask);

        pass.draw(0..split, 0..1);
    }

    Some(())
}

/// Render shadow masks, point lights and final illumination.
#[allow(clippy::needless_pass_by_value, clippy::too_many_arguments)]
pub(crate) fn draw(
    view: ViewQuery<(&MainEntity, &ViewTarget, Option<&ResolvedCompositingSpace>)>,
    mut frames: ResMut<Frames>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    images: Res<RenderAssets<GpuImage>>,
    mut context: RenderContext,
    mut pipelines: Local<HashMap<TextureFormat, Pipelines>>,
) {
    let (id, target, space) = view.into_inner();

    let Some(frame) = frames.0.get_mut(&id.id()) else {
        return;
    };

    if ResolvedCompositingSpace::space(space).is_some() {
        return;
    }

    let format = target.main_texture_format();

    let p = pipelines.entry(format).or_insert_with(|| Pipelines::new(&device, format));

    let main = target.main_texture();

    let size = uvec2(main.width(), main.height());

    // --------------------------------------------------------
    // Prepare screen-space textures.
    // --------------------------------------------------------

    if frame.targets.as_ref().is_none_or(|(old, _, _)| *old != size) {
        frame.correction = None;

        frame.targets = Some((
            size,
            texture(&device, size, MASK, "lumen sun mask"),
            texture(&device, size, POINT_MAP, "lumen point map"),
        ));
    }

    let Some((_, mask, points)) = &frame.targets else {
        return;
    };

    // --------------------------------------------------------
    // Prepare the fixed-resolution shadow atlas.
    // --------------------------------------------------------

    let has_shadows = !frame.atlas_state.previous.is_empty();

    let atlas: &TextureView = if has_shadows {
        frame
            .atlas
            .get_or_insert_with(|| texture(&device, UVec2::splat(u32::from(TEXELS_PER_ATLAS_AXIS)), MASK, "lumen atlas"))
    } else {
        // All tile widths are zero.
        // The shader will skip sampling.
        mask
    };

    // --------------------------------------------------------
    // Upload CPU buffers.
    // --------------------------------------------------------

    frame.roofs.write_buffer(&device, &queue);

    frame.vertices.write_buffer(&device, &queue);

    frame.atlas_vertices.write_buffer(&device, &queue);

    frame.points.write_buffer(&device, &queue);

    frame.params.write_buffer(&device, &queue);

    // Measure prepared geometry before upload can
    // suppress unsupported receiver batches.
    frame.stats.visible_receivers = frame.receivers.images.len();

    frame.stats.directional_triangles = frame.vertices.len() / 3;

    frame.receivers.upload(&device, &queue);

    let Some(params) = frame.params.binding() else {
        return;
    };
    let encoder = context.command_encoder();

    // --------------------------------------------------------
    // Pass 1. Render directional shadows.
    // --------------------------------------------------------

    if render_mask(encoder, "lumen sun mask", mask, &frame.vertices, frame.vertices.len(), p).is_none() {
        return;
    }

    // --------------------------------------------------------
    // Pass 2. Refresh the point shadow atlas when required.
    // --------------------------------------------------------

    if frame.atlas_state.pending {
        if render_mask(
            encoder,
            "lumen atlas",
            atlas,
            &frame.atlas_vertices,
            frame.atlas_state.split,
            p,
        )
        .is_none()
        {
            return;
        }

        // The update has now been encoded successfully.
        frame.atlas_state.pending = false;
    }

    // --------------------------------------------------------
    // Pass 3. Accumulate point lights and receiving surfaces.
    // --------------------------------------------------------

    let batch = &frame.receivers;

    let mixed = !batch.images.is_empty() && p.mixed.is_some();

    let correction = mixed.then(|| {
        &*frame
            .correction
            .get_or_insert_with(|| texture(&device, size, POINT_MAP, "lumen sprite corrections"))
    });

    batch.accumulate(
        encoder,
        attachment(points),
        correction.map(attachment),
        (mask, &params, points),
        atlas,
        &frame.points,
        &frame.roofs,
        &device,
        &images,
        p,
        &mut frame.stats,
    );

    // --------------------------------------------------------
    // Pass 4. Apply illumination to the scene.
    // --------------------------------------------------------

    let post = target.post_process_write();

    let (pipeline, group) = if let Some(delta) = correction {
        let entries = BindGroupEntries::with_indices(((0, post.source), (1, mask), (2, params), (3, points), (10, delta)));

        (
            &p.corrected,
            device.create_bind_group("lumen corrected", &p.corrected_layout, &entries),
        )
    } else {
        let entries = BindGroupEntries::sequential((post.source, mask, params, points));

        (&p.composite, device.create_bind_group("lumen lighting", &p.layout, &entries))
    };

    let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("lumen composite"),
        color_attachments: &[Some(attachment(post.destination))],
        ..default()
    });

    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &group, &[]);
    pass.draw(0..3, 0..1);

    // This frame is now eligible for publication.
    frame.encoded = true;
}
