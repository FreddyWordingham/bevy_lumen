use bevy::{math::Affine2, prelude::*, render::Extract};

use crate::{
    components::{LumenCamera, PointLight, ShadowCaster},
    constants::{MAX_OCCUPIED_SHADOWS_TILES, TEXELS_PER_ATLAS_AXIS, TEXELS_PER_TILE_AXIS, TILES_PER_ATLAS_AXIS},
    resources::{Frames, Lighting, ShadowIndex},
    types::{Frame, ShadowMesh},
};

type CameraData = (
    Entity,
    &'static Camera,
    &'static Projection,
    &'static GlobalTransform,
    &'static LumenCamera,
);

/// World-to-clip transformation and conservative
/// visible world bounds.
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

/// Restrict an orthographic mapping to the XY plane.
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

/// Pack the screen-space data for a visible point light.
fn point_instance(light: &PointLight, pos: Vec2, scale: f32, clip: Affine2, bounds: Rect) -> Option<[f32; 12]> {
    let r = light.radius;

    if !(pos.is_finite() && r > 0.0 && r <= PointLight::MAX_RADIUS) {
        return None;
    }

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

    Some([
        center.x, center.y, x.x, x.y, y.x, y.y, rgb.x, rgb.y, rgb.z, // Atlas allocation is assigned later.
        0.0, 0.0, 0.0,
    ])
}

/// Top-left texel and side length.
///
/// A zero side means fully visible.
fn tile(slot: u16) -> Option<Vec3> {
    (slot < MAX_OCCUPIED_SHADOWS_TILES).then(|| {
        vec3(
            f32::from(slot % TILES_PER_ATLAS_AXIS * TEXELS_PER_TILE_AXIS),
            f32::from(slot / TILES_PER_ATLAS_AXIS * TEXELS_PER_TILE_AXIS),
            f32::from(TEXELS_PER_TILE_AXIS),
        )
    })
}

/// Map light-local XY in [-1, 1] into atlas clip space.
fn atlas_clip(local: Vec2, tile: Vec3) -> Vec2 {
    let uv = (local * vec2(0.5, -0.5) + Vec2::splat(0.5)).clamp(Vec2::ZERO, Vec2::ONE);

    let pixel = tile.xy() + uv * tile.z;

    pixel / f32::from(TEXELS_PER_ATLAS_AXIS) * vec2(2.0, -2.0) + vec2(-1.0, 1.0)
}

/// A visible light awaiting atlas allocation.
pub(crate) struct Candidate {
    id: Entity,
    light: PointLight,
    pos: Vec2,
    instance: [f32; 12],
}

/// Generate point shadow geometry and assign atlas tiles.
///
/// Only a light with projected triangles consumes a slot.
fn pack_lights(
    visible: &mut [Candidate],
    frame: &mut Frame,
    sky: &Lighting,
    index: &ShadowIndex,
    casters: &Query<&ShadowCaster>,
    mesh: &mut ShadowMesh,
) {
    // Stable ordering when the camera could exceed the available atlas capacity.
    if visible.len() > usize::from(MAX_OCCUPIED_SHADOWS_TILES) {
        visible.sort_unstable_by_key(|c| c.id);
    }

    let mut used = 0;

    for candidate in visible {
        let light = &candidate.light;

        let pos = candidate.pos;

        let mut instance = candidate.instance;

        if sky.static_shadows && light.shadows && light.height.is_finite() && light.height > 0.0 {
            let slot = tile(used);

            let mut needs_tile = false;

            index.visit_point(light, pos, sky.dynamic_shadows, |entity, fp| {
                let Ok(caster) = casters.get(entity) else {
                    return;
                };

                mesh.clear();

                mesh.point(fp, light, pos);

                if mesh.triangles.is_empty() {
                    return;
                }

                needs_tile = true;

                let Some(rect) = slot else {
                    return;
                };

                let opacity = caster.opacity.clamp(0.0, 1.0);

                for &point in mesh.triangles.iter().flatten() {
                    let local = (point - pos) / light.radius;

                    let p = atlas_clip(local, rect);

                    frame.atlas_vertices.push([p.x, p.y, opacity]);
                }
            });

            if needs_tile {
                // A missing tile would allow light
                // to leak through solid obstacles.
                let Some(rect) = slot else {
                    continue;
                };

                instance[9..].copy_from_slice(&rect.to_array());

                used += 1;
            }
        }

        frame.points.push(instance);
    }
}

/// Extract per-camera lighting and shadow geometry.
#[allow(clippy::needless_pass_by_value, clippy::too_many_arguments)]
pub(crate) fn extract(
    cameras: Extract<Query<CameraData, With<Camera2d>>>,
    sky: Extract<Res<Lighting>>,
    index: Extract<Res<ShadowIndex>>,
    casters: Extract<Query<&ShadowCaster>>,
    lights: Extract<Query<(Entity, &PointLight, &GlobalTransform)>>,
    mut frames: ResMut<Frames>,
    mut scratch: Local<ShadowMesh>,
    mut visible: Local<Vec<Candidate>>,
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
        frame.atlas_vertices.clear();
        frame.params.clear();
        frame.points.clear();

        let ambient = sky.outdoor_ambient.extend(f32::from(options.show_mask));

        frame.params.push(ambient.to_array());

        frame.params.push(direct.extend(0.0).to_array());

        // ----------------------------------------------------
        // Point lights
        // ----------------------------------------------------

        if !options.show_mask && sky.point_light_scale > 0.0 {
            visible.clear();

            for (id, light, transform) in &lights {
                let pos = transform.translation().xy();

                if let Some(instance) = point_instance(light, pos, sky.point_light_scale, clip, bounds) {
                    visible.push(Candidate {
                        id,
                        light: *light,
                        pos,
                        instance,
                    });
                }
            }

            pack_lights(&mut visible, frame, &sky, &index, &casters, &mut scratch);
        }

        // ----------------------------------------------------
        // Directional shadows
        // ----------------------------------------------------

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
