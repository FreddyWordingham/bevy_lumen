use bevy::{
    camera::visibility::RenderLayers,
    math::Affine2,
    prelude::*,
    render::{Extract, renderer::RenderDevice},
};

use crate::{
    components::{LumenCamera, PointLight, ShadowAtlasSettings, ShadowCaster, ShadowPriority},
    resources::{Frames, Lighting, RoofIndex, ShadowIndex},
    systems::Receivers,
    types::{Candidate, Frame, LightIndex, ShadowAtlasOverflow, ShadowMesh, Source},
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

enum PointTarget {
    /// A light that can contribute to the visible ground illumination.
    Ground([f32; 12]),
    /// A light required exclusively by offscreen anchored samples.
    AnchorsOnly(Source),
}

/// Classify a point light for this camera.
///
/// A light reaching the ground always goes through normal atlas admission.
fn point_target(
    light: &PointLight,
    pos: Vec2,
    scale: f32,
    clip: Affine2,
    bounds: Rect,
    anchors: Option<Rect>,
) -> Option<PointTarget> {
    let r = light.radius;

    // ------------------------------------------------
    // Validate geometry
    // ------------------------------------------------

    if !(pos.is_finite() && r > 0.0 && r <= PointLight::MAX_RADIUS) {
        return None;
    }

    // ------------------------------------------------
    // Determine influence
    // ------------------------------------------------

    let reaches = |area: Rect| {
        let nearest = pos.clamp(area.min, area.max);

        pos.distance_squared(nearest) < r * r
    };

    let on_screen = reaches(bounds);

    if !on_screen && !anchors.is_some_and(reaches) {
        return None;
    }

    // ------------------------------------------------
    // Calculate linear radiance
    // ------------------------------------------------

    let color = light.color;

    let rgb = vec3(color.red, color.green, color.blue) * (light.intensity * scale);

    if light.intensity <= 0.0 || scale <= 0.0 || !rgb.is_finite() || rgb.max_element() <= 0.0 {
        return None;
    }

    let rgb = rgb.max(Vec3::ZERO);

    // ------------------------------------------------
    // Anchor-only lighting
    // ------------------------------------------------

    if !on_screen {
        return Some(PointTarget::AnchorsOnly(Source::point(light, pos, rgb)));
    }

    // ------------------------------------------------
    // Visible ground lighting
    // ------------------------------------------------

    let center = clip.transform_point2(pos);

    let x = clip.transform_vector2(Vec2::X * r);

    let y = clip.transform_vector2(Vec2::Y * r);

    if !center.is_finite() || !x.is_finite() || !y.is_finite() {
        return None;
    }

    Some(PointTarget::Ground([
        // Clip-space centre.
        center.x, center.y, // Horizontal axis.
        x.x, x.y, // Vertical axis.
        y.x, y.y, // Linear radiance.
        rgb.x, rgb.y, rgb.z, // Atlas allocation is assigned later.
        0.0, 0.0, 0.0,
    ]))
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
    let mut overflow = 0;

    state.projected = 0;

    visible.retain(|lamp| {
        if remaining == 0 {
            if overflow == state.probes.len() {
                state.probes.push(default());
            }
            let probe = &mut state.probes[overflow];
            overflow += 1;

            let mut blocked = false;
            index.visit_point(&lamp.light, lamp.pos, sky.dynamic_shadows, |id, fp| {
                if !blocked && casters.contains(id) {
                    blocked = probe.blocks(lamp, fp, mesh, &mut state.projected);
                }
            });

            let mut light = lamp.light;
            if blocked {
                match settings.overflow {
                    ShadowAtlasOverflow::DropLight => {
                        dropped += 1;
                        return false;
                    }
                    ShadowAtlasOverflow::DisableShadows => {
                        light.shadows = false;
                        frame.stats.fallback_lights += 1;
                    }
                }
            }

            // Ground instances still have a zero tile width. Pass the same
            // shadow decision to sprite receivers without editing the entity.
            frame.receivers.lamp(&light, lamp.pos, lamp.instance);
            frame.points.push(lamp.instance);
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

    state.probes.truncate(overflow);

    // Include every admitted shadowed light.
    for lamp in &*visible {
        frame.receivers.lamp(&lamp.light, lamp.pos, lamp.instance);
    }

    atlas::allocate(visible, frame, settings, dropped);
}

fn extract_roofs(frame: &mut Frame, roof_index: &RoofIndex, clip: Affine2, bounds: Rect) {
    roof_index.visit(bounds, |v, coverage| {
        let before = frame.roofs.len();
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
        frame.stats.visible_roofs += usize::from(frame.roofs.len() > before);
    });
    frame.stats.roof_triangles = frame.roofs.len() / 3;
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
    device: Option<Res<RenderDevice>>,
    mut frames: ResMut<Frames>,
    mut scratch: Local<ShadowMesh>,
    mut visible: Local<Vec<Candidate>>,
    mut light_index: Local<LightIndex>,
    mut anchor_lamps: Local<Vec<Source>>,
) {
    // Release resources belonging to removed cameras.
    frames.0.retain(|&id, _| lighting.enabled && camera_q.contains(id));

    if !lighting.enabled {
        return;
    }

    let limit = device.as_ref().map_or(u32::MAX, |d| d.limits().max_texture_dimension_2d);
    let sun = &lighting.directional_light;

    let cap = lighting.shadow_limit();

    let direct = if sun.elevation > 0.0 { sun.radiance } else { Vec3::ZERO };

    for (id, camera, projection, transform, options, settings, layers) in &camera_q {
        let (Projection::Orthographic(_), Some((clip, bounds)), Some(size), Some(settings)) = (
            projection,
            mapping(camera, transform),
            camera.physical_target_size(),
            settings.copied().unwrap_or_default().resolved(limit),
        ) else {
            frames.0.remove(&id);

            continue;
        };

        let frame = frames.0.entry(id).or_default();

        frame.begin(settings.atlas_size, !options.show_mask && !receivers.sprites.is_empty());

        let ambient = lighting.outdoor_ambient.extend(f32::from(options.show_mask));

        frame.params.push(ambient.to_array());

        frame.params.push(direct.extend(0.0).to_array());
        frame.params.push(lighting.indoor_ambient.extend(0.0).to_array());

        // Roof coverage also applies at night and with cast shadows disabled.
        if !options.show_mask {
            extract_roofs(frame, &roof_index, clip, bounds);
        }

        // ------------------------------------------------
        // Point lights
        // ------------------------------------------------

        visible.clear();

        anchor_lamps.clear();

        // Collect receiver sprites and determine
        // whether offscreen samples require lighting.
        let anchors = receivers.collect(&mut frame.receivers, bounds, layers.unwrap_or_default());

        if !options.show_mask && lighting.point_light_scale > 0.0 {
            let diameter = atlas::unit_diameter(clip, size);

            for (id, light, transform, priority) in &light_data_q {
                let pos = transform.translation().xy();

                // ----------------------------------------
                // Classify the light
                // ----------------------------------------

                let instance = match point_target(light, pos, lighting.point_light_scale, clip, bounds, anchors) {
                    Some(PointTarget::Ground(instance)) => instance,

                    Some(PointTarget::AnchorsOnly(source)) => {
                        anchor_lamps.push(source);

                        continue;
                    }

                    None => continue,
                };

                // ----------------------------------------
                // Unshadowed ground lighting
                // ----------------------------------------

                if !lighting.static_shadows || !light.shadows || !light.height.is_finite() || light.height <= 0.0 {
                    frame.receivers.lamp(light, pos, instance);

                    frame.points.push(instance);

                    continue;
                }

                // ----------------------------------------
                // Shadow atlas candidates
                // ----------------------------------------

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

        // Perform ordinary atlas admission.
        pack_lights(
            &mut visible,
            frame,
            &lighting,
            &shadow_index,
            &shadow_caster_q,
            &mut scratch,
            settings,
        );

        // Record additional offscreen candidates before receiver preparation consumes the collection.
        frame.stats.anchor_only_lights = anchor_lamps.len();

        // Prepare owner-aware receiver geometry.
        receivers.prepare(
            &mut frame.receivers,
            clip,
            bounds,
            &mut anchor_lamps,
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
