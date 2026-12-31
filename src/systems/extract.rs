use bevy::{math::Affine2, prelude::*, render::Extract};

use crate::{
    components::{LumenCamera, ShadowCaster},
    resources::{Frames, Lighting, ShadowIndex},
    types::ShadowMesh,
};

type CameraData = (
    Entity,
    &'static Camera,
    &'static Projection,
    &'static GlobalTransform,
    &'static LumenCamera,
);

/// Calculate the world-to-clip transformation and
/// conservative visible world bounds for a camera.
fn mapping(camera: &Camera, transform: &GlobalTransform) -> Option<(Affine2, Rect)> {
    if !camera.is_active || camera.viewport.is_some() || camera.physical_target_size().is_none() {
        return None;
    }

    let world = transform.to_matrix();

    if !world.is_finite() || world.determinant() == 0.0 {
        return None;
    }

    plane(camera.clip_from_view() * world.inverse())
}

/// Extract a two-dimensional transformation from
/// an orthographic world-to-clip matrix.
fn plane(m: Mat4) -> Option<(Affine2, Rect)> {
    let clip = Affine2::from_cols(m.x_axis.xy(), m.y_axis.xy(), m.w_axis.xy());

    if !clip.is_finite() || clip.matrix2.determinant() == 0.0 {
        return None;
    }

    let inv = clip.inverse();

    if !inv.is_finite() {
        return None;
    }

    let bounds = Rect::from_center_half_size(inv.translation, inv.matrix2.abs() * Vec2::ONE);

    Some((clip, bounds))
}

/// Extract camera-specific directional shadow geometry
/// from the main world.
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn extract(
    cameras: Extract<Query<CameraData, With<Camera2d>>>,
    sky: Extract<Res<Lighting>>,
    index: Extract<Res<ShadowIndex>>,
    casters: Extract<Query<&ShadowCaster>>,
    mut scratch: Local<ShadowMesh>,
    mut frames: ResMut<Frames>,
) {
    // Release resources belonging to removed cameras.
    frames.0.retain(|&id, _| sky.enabled && cameras.contains(id));

    if !sky.enabled {
        return;
    }

    let sun = &sky.directional_light;
    let cap = sky.shadow_limit();

    let direct = if sun.elevation > 0.0 { sun.radiance } else { Vec3::ZERO };

    for (id, camera, projection, transform, options) in &cameras {
        let (Projection::Orthographic(_), Some((clip, bounds))) = (projection, mapping(camera, transform)) else {
            frames.0.remove(&id);
            continue;
        };

        let frame = frames.0.entry(id).or_default();

        frame.vertices.clear();
        frame.params.clear();

        frame
            .params
            .push(sky.outdoor_ambient.extend(f32::from(options.show_mask)).to_array());

        frame.params.push(direct.extend(0.0).to_array());

        // Ambient and direct lighting still apply when
        // directional shadows are disabled.
        if !sky.static_shadows || sun.elevation <= 0.0 {
            continue;
        }

        index.visit_directional(sun, bounds, cap, sky.dynamic_shadows, |entity, fp| {
            let Ok(caster) = casters.get(entity) else {
                return;
            };

            let opacity = caster.opacity.clamp(0.0, 1.0);

            scratch.clear();

            scratch.directional(fp, sun, cap);

            for &point in scratch.triangles.iter().flatten() {
                let p = clip.transform_point2(point);

                frame.vertices.push([p.x, p.y, opacity]);
            }
        });
    }
}
