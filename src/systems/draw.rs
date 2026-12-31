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

use crate::{
    constants::{MASK, POINT_MAP},
    resources::Frames,
    types::Pipelines,
};

/// Create a full-resolution lighting texture.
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

/// Clear a colour attachment before rendering.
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

/// Render directional shadows, point lights and
/// final scene illumination.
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

    // Lighting calculations require linear colour space.
    if ResolvedCompositingSpace::space(space).is_some() {
        return;
    }

    let format = target.main_texture_format();

    let p = pipelines.entry(format).or_insert_with(|| Pipelines::new(&device, format));

    let main = target.main_texture();

    let size = uvec2(main.width(), main.height());

    // Allocate both textures on first use and resize.
    if frame.targets.as_ref().is_none_or(|(old, _, _)| *old != size) {
        frame.targets = Some((
            size,
            texture(&device, size, MASK, "lumen sun mask"),
            texture(&device, size, POINT_MAP, "lumen point map"),
        ));
    }

    let Some((_, mask, points)) = &frame.targets else {
        return;
    };

    // Upload this frame's geometry and lighting data.
    frame.vertices.write_buffer(&device, &queue);

    frame.points.write_buffer(&device, &queue);

    frame.params.write_buffer(&device, &queue);

    let Some(params) = frame.params.binding() else {
        return;
    };

    let Ok(vertices) = u32::try_from(frame.vertices.len()) else {
        return;
    };

    let Ok(instances) = u32::try_from(frame.points.len()) else {
        return;
    };

    let encoder = context.command_encoder();

    // --------------------------------------------------------
    // Pass 1. Directional shadow opacity.
    // --------------------------------------------------------

    {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("lumen shadow mask"),

            color_attachments: &[Some(attachment(mask))],

            ..default()
        });

        if vertices > 0
            && let Some(buffer) = frame.vertices.buffer()
        {
            pass.set_pipeline(&p.mask);

            pass.set_vertex_buffer(0, *buffer.slice(..));

            pass.draw(0..vertices, 0..1);
        }
    }

    // --------------------------------------------------------
    // Pass 2. Accumulate all visible point lights.
    // --------------------------------------------------------

    {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("lumen point lights"),

            color_attachments: &[Some(attachment(points))],

            ..default()
        });

        if instances > 0
            && let Some(buffer) = frame.points.buffer()
        {
            pass.set_pipeline(&p.points);

            pass.set_vertex_buffer(0, *buffer.slice(..));

            // Six vertices per light.
            // All visible lights in one draw call.
            pass.draw(0..6, 0..instances);
        }
    }

    // --------------------------------------------------------
    // Pass 3. Apply illumination to the scene.
    // --------------------------------------------------------

    let post = target.post_process_write();

    let group = device.create_bind_group(
        "lumen lighting",
        &p.layout,
        &BindGroupEntries::sequential((post.source, mask, params, points)),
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
