use bevy::{camera::visibility::RenderLayers, math::Affine2, prelude::*, render::Extract};

use crate::{
    components::{LumenCamera, PointLight, ShadowAtlasSettings, ShadowCaster, ShadowPriority},
    resources::{Frames, Lighting, RoofIndex, ShadowIndex},
    systems::Receivers,
    types::{Candidate, Frame, LightIndex, ShadowMesh},
    utils::atlas,
};

type LightData = (
    Entity,
    &'static PointLight,
    &'static GlobalTransform,
    Option<&'static ShadowPriority>,
);

type CameraData = (
    Entity,
    &'static Camera,
    &'static Projection,
    &'static GlobalTransform,
    &'static LumenCamera,
    Option<&'static ShadowAtlasSettings>,
    Option<&'static RenderLayers>,
);

/// World-to-clip transformation and conservative
/// visible world bounds.
fn mapping(camera: &Camera, transform: &GlobalTransform) -> Option<(Affine2, Rect)> {
    if !camera.is_active || camera.viewport.is_some() {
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

fn pack_lights(
    visible: &mut Vec<Candidate>,
    frame: &mut Frame,
    sky: &Lighting,
    index: &ShadowIndex,
    casters: &Query<&ShadowCaster>,
    mesh: &mut ShadowMesh,
    settings: ShadowAtlasSettings,
) {
    visible.sort_unstable_by(|a, b| {
        b.priority
            .cmp(&a.priority)
            .then_with(|| b.light.radius.total_cmp(&a.light.radius))
            .then_with(|| a.id.cmp(&b.id))
    });

    let state = &mut frame.atlas_state;

    let mut remaining = settings.capacity();

    let mut dropped = 0;

    state.projected = 0;

    visible.retain(|lamp| {
        if remaining == 0 {
            let mut blocked = false;

            index.visit_point(&lamp.light, lamp.pos, sky.dynamic_shadows, |id, fp| {
                if !blocked && casters.contains(id) {
                    mesh.clear();

                    mesh.point(fp, &lamp.light, lamp.pos);

                    state.projected += 1;

                    blocked = !mesh.triangles.is_empty();
                }
            });

            if blocked {
                dropped += 1;
            } else {
                frame.receivers.lamp(&lamp.light, lamp.pos, lamp.instance);

                frame.points.push(lamp.instance);
            }

            return false;
        }

        let cache = state.lights.entry(lamp.id).or_default();

        cache.begin(lamp);

        index.visit_point(&lamp.light, lamp.pos, sky.dynamic_shadows, |id, fp| {
            if let Ok(caster) = casters.get(id) {
                let opacity = caster.opacity.clamp(0.0, 1.0);

                state.projected += usize::from(cache.visit(lamp, id, fp, opacity, mesh));
            }
        });

        if !cache.finish() {
            frame.receivers.lamp(&lamp.light, lamp.pos, lamp.instance);

            frame.points.push(lamp.instance);

            return false;
        }

        remaining -= 1;

        true
    });

    // Include every admitted shadowed light.
    for lamp in &*visible {
        frame.receivers.lamp(&lamp.light, lamp.pos, lamp.instance);
    }

    atlas::allocate(visible, frame, settings, dropped);
}

#[allow(clippy::needless_pass_by_value, clippy::too_many_arguments)]
pub(crate) fn extract(
    receivers: Extract<Receivers>,
    lighting: Extract<Res<Lighting>>,
    shadow_index: Extract<Res<ShadowIndex>>,
    roof_index: Extract<Res<RoofIndex>>,
    camera_q: Extract<Query<CameraData, With<Camera2d>>>,
    shadow_caster_q: Extract<Query<&ShadowCaster>>,
    light_data_q: Extract<Query<LightData>>,
    mut frames: ResMut<Frames>,
    mut scratch: Local<ShadowMesh>,
    mut visible: Local<Vec<Candidate>>,
    mut light_index: Local<LightIndex>,
) {
    // Release resources belonging to removed cameras.
    frames.0.retain(|&id, _| lighting.enabled && camera_q.contains(id));

    if !lighting.enabled {
        return;
    }

    let sun = &lighting.directional_light;

    let cap = lighting.shadow_limit();

    let direct = if sun.elevation > 0.0 { sun.radiance } else { Vec3::ZERO };

    for (id, camera, projection, transform, options, settings, layers) in &camera_q {
        let (Projection::Orthographic(_), Some((clip, bounds)), Some(size)) =
            (projection, mapping(camera, transform), camera.physical_target_size())
        else {
            frames.0.remove(&id);

            continue;
        };

        let frame = frames.0.entry(id).or_default();

        frame.roofs.clear();
        frame.vertices.clear();
        frame.atlas_vertices.clear();
        frame.params.clear();
        frame.points.clear();

        frame.receivers.reset(!options.show_mask && !receivers.sprites.is_empty());

        let ambient = lighting.outdoor_ambient.extend(f32::from(options.show_mask));

        frame.params.push(ambient.to_array());

        frame.params.push(direct.extend(0.0).to_array());
        frame.params.push(lighting.indoor_ambient.extend(0.0).to_array());

        // Roof coverage also applies at night and with cast shadows disabled.
        if !options.show_mask {
            roof_index.visit(bounds, |v, coverage| {
                let a = clip.transform_point2(v[0]);
                for edge in v[1..].windows(2) {
                    let b = clip.transform_point2(edge[0]);
                    let c = clip.transform_point2(edge[1]);
                    if a.is_finite() && b.is_finite() && c.is_finite() {
                        for p in [a, b, c] {
                            frame.roofs.push([p.x, p.y, coverage]);
                        }
                    }
                }
            });
        }

        // ------------------------------------------------
        // Point lights
        // ------------------------------------------------

        let settings = settings.copied().filter(|s| s.is_valid()).unwrap_or_default();

        visible.clear();

        if !options.show_mask && lighting.point_light_scale > 0.0 {
            let diameter = atlas::unit_diameter(clip, size);

            for (id, light, transform, priority) in &light_data_q {
                let pos = transform.translation().xy();

                if let Some(instance) = point_instance(light, pos, lighting.point_light_scale, clip, bounds) {
                    if !lighting.static_shadows || !light.shadows || !light.height.is_finite() || light.height <= 0.0 {
                        frame.receivers.lamp(light, pos, instance);
                        frame.points.push(instance);
                        continue;
                    }

                    let previous = frame.atlas_state.previous.get(&id).copied();

                    visible.push(Candidate {
                        id,
                        priority: priority.map_or(0, |p| p.0),
                        light: *light,
                        pos,
                        instance,
                        cursor: None,
                        desired: settings.desired(diameter * light.radius, previous),
                        side: settings.min_tile,
                    });
                }
            }
        }

        pack_lights(
            &mut visible,
            frame,
            &lighting,
            &shadow_index,
            &shadow_caster_q,
            &mut scratch,
            settings,
        );

        receivers.prepare(
            &mut frame.receivers,
            clip,
            bounds,
            layers.unwrap_or_default(),
            &lighting,
            &shadow_index,
            &roof_index,
            &mut light_index,
        );

        // ------------------------------------------------
        // Directional shadows
        // ------------------------------------------------

        if !lighting.static_shadows || sun.elevation <= 0.0 {
            continue;
        }

        shadow_index.visit_directional(sun, bounds, cap, lighting.dynamic_shadows, |entity, fp| {
            let Ok(caster) = shadow_caster_q.get(entity) else {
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
