use std::collections::HashMap;

use bevy::{
    prelude::*,
    render::{
        render_resource::{
            BindGroupEntries, Extent3d, LoadOp, Operations, RenderPassColorAttachment, RenderPassDescriptor, StoreOp,
            TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureView,
        },
        renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery},
        sync_world::MainEntity,
        view::{ResolvedCompositingSpace, ViewTarget},
    },
};

use crate::{resources::Frames, types::Pipelines};

/// One byte of shadow opacity per pixel.
const MASK: TextureFormat = TextureFormat::R8Unorm;

/// Create a full-resolution shadow texture.
fn mask_texture(device: &RenderDevice, size: UVec2) -> TextureView {
    device
        .create_texture(&TextureDescriptor {
            label: Some("lumen sun mask"),
            size: Extent3d {
                width: size.x,
                height: size.y,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: MASK,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&default())
}

/// Create a colour attachment that clears its
/// destination before drawing.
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

/// Render the sun mask and apply directional lighting.
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn draw(
    view: ViewQuery<(&MainEntity, &ViewTarget, Option<&ResolvedCompositingSpace>)>,
    mut frames: ResMut<Frames>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    mut context: RenderContext,
    mut pipelines: Local<HashMap<TextureFormat, Pipelines>>,
) {
    let (id, target, space) = view.into_inner();

    let Some(frame) = frames.0.get_mut(&id.id()) else {
        return;
    };

    // This shader expects a linear composition space.
    if ResolvedCompositingSpace::space(space).is_some() {
        return;
    }

    let format = target.main_texture_format();
    let p = pipelines.entry(format).or_insert_with(|| Pipelines::new(&device, format));
    let texture = target.main_texture();
    let size = uvec2(texture.width(), texture.height());

    // Allocate on first use and when the target resizes.
    if frame.mask.as_ref().is_none_or(|(old, _)| *old != size) {
        frame.mask = Some((size, mask_texture(&device, size)));
    }

    let Some((_, mask)) = &frame.mask else {
        return;
    };

    // Upload the current geometry and lighting values.
    frame.vertices.write_buffer(&device, &queue);
    frame.params.write_buffer(&device, &queue);

    let Some(params) = frame.params.binding() else {
        return;
    };

    let Ok(count) = u32::try_from(frame.vertices.len()) else {
        return;
    };

    let encoder = context.command_encoder();

    // Pass 1. Render directional shadow opacity.
    {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("lumen shadow mask"),

            color_attachments: &[Some(attachment(mask))],

            ..default()
        });

        if count > 0
            && let Some(buffer) = frame.vertices.buffer()
        {
            pass.set_pipeline(&p.mask);

            pass.set_vertex_buffer(0, *buffer.slice(..));

            pass.draw(0..count, 0..1);
        }
    }

    // Pass 2. Apply illumination to the scene.
    let post = target.post_process_write();

    let group = device.create_bind_group(
        "lumen sunlight",
        &p.layout,
        &BindGroupEntries::sequential((post.source, mask, params)),
    );

    let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("lumen composite"),

        color_attachments: &[Some(attachment(post.destination))],

        ..default()
    });

    pass.set_pipeline(&p.composite);
    pass.set_bind_group(0, &group, &[]);
    pass.draw(0..3, 0..1);
}
