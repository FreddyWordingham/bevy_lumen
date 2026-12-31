use bevy::{math::Affine2, prelude::*, render::Extract};

use crate::{
    components::{LumenCamera, PointLight, ShadowCaster},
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

/// World-to-clip transform and conservative world bounds
/// for a full-target camera.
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

/// Restrict the orthographic mapping to the XY plane.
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

/// Pack one visible light. Radius is always in world metres.
fn point_instance(light: &PointLight, pos: Vec2, scale: f32, clip: Affine2, bounds: Rect) -> Option<[f32; 9]> {
    let r = light.radius;

    if !(pos.is_finite() && r > 0.0 && r <= PointLight::MAX_RADIUS) {
        return None;
    }

    // Include lights outside the camera whose discs
    // reach into view.
    let nearest = pos.clamp(bounds.min, bounds.max);

    if pos.distance_squared(nearest) >= r * r {
        return None;
    }

    let color = light.color;

    let rgb = vec3(color.red, color.green, color.blue) * (light.intensity * scale);

    if light.intensity <= 0.0 || scale <= 0.0 || !rgb.is_finite() || rgb.max_element() <= 0.0 {
        return None;
    }

    let rgb = rgb.max(Vec3::ZERO);

    let center = clip.transform_point2(pos);

    let x = clip.transform_vector2(Vec2::X * r);
    let y = clip.transform_vector2(Vec2::Y * r);

    if !center.is_finite() || !x.is_finite() || !y.is_finite() {
        return None;
    }

    Some([center.x, center.y, x.x, x.y, y.x, y.y, rgb.x, rgb.y, rgb.z])
}

/// Extract per-camera lighting before the render passes run.
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn extract(
    cameras: Extract<Query<CameraData, With<Camera2d>>>,
    sky: Extract<Res<Lighting>>,
    index: Extract<Res<ShadowIndex>>,
    casters: Extract<Query<&ShadowCaster>>,
    lights: Extract<Query<(&PointLight, &GlobalTransform)>>,
    mut frames: ResMut<Frames>,
    mut scratch: Local<ShadowMesh>,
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
        frame.points.clear();

        let ambient = sky.outdoor_ambient.extend(f32::from(options.show_mask));

        frame.params.push(ambient.to_array());

        frame.params.push(direct.extend(0.0).to_array());

        // Stage 6A previews all lights without point shadows.
        if !options.show_mask && sky.point_light_scale > 0.0 {
            for (light, transform) in &lights {
                let pos = transform.translation().xy();

                if let Some(instance) = point_instance(light, pos, sky.point_light_scale, clip, bounds) {
                    frame.points.push(instance);
                }
            }
        }

        // Point lights have already been extracted.
        // The remaining work concerns directional shadows.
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

#[cfg(test)]
mod point_tests;
