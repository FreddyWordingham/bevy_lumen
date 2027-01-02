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

/// World-to-clip transformation and conservative visible world bounds.
pub(super) fn camera_mapping(camera: &Camera, camera_transform: &GlobalTransform) -> Option<(Affine2, Rect)> {
    if !camera.is_active || camera.viewport.is_some() {
        return None;
    }

    let camera_to_world = camera_transform.to_matrix();
    if !camera_to_world.is_finite() || camera_to_world.determinant() == 0.0 {
        return None;
    }

    xy_projection(camera.clip_from_view() * camera_to_world.inverse())
}

/// Restrict an orthographic mapping to the XY plane.
fn xy_projection(world_to_clip_3d: Mat4) -> Option<(Affine2, Rect)> {
    let world_to_clip = Affine2::from_cols(
        world_to_clip_3d.x_axis.xy(),
        world_to_clip_3d.y_axis.xy(),
        world_to_clip_3d.w_axis.xy(),
    );
    if !world_to_clip.is_finite() || world_to_clip.matrix2.determinant() == 0.0 {
        return None;
    }

    let clip_to_world = world_to_clip.inverse();
    if !clip_to_world.is_finite() {
        return None;
    }

    let view_bounds = Rect::from_center_half_size(clip_to_world.translation, clip_to_world.matrix2.abs() * Vec2::ONE);
    Some((world_to_clip, view_bounds))
}

enum PointTarget {
    /// A light that can contribute to the visible ground illumination.
    Ground([f32; 12]),

    /// A light required exclusively by offscreen anchored samples.
    AnchorsOnly(Vec3),
}

/// Classify a point light for this camera.
///
/// A light reaching the ground always goes through normal atlas admission.
fn point_target(
    light: &PointLight,
    world_position: Vec2,
    intensity_scale: f32,
    world_to_clip: Affine2,
    view_bounds: Rect,
    anchor_bounds: Option<Rect>,
    flicker_multiplier: impl FnOnce() -> f32,
) -> Option<PointTarget> {
    let radius = light.radius;

    if !(world_position.is_finite() && radius > 0.0 && radius <= PointLight::MAX_RADIUS) {
        return None;
    }

    let light_reaches = |area: Rect| {
        let nearest_point = world_position.clamp(area.min, area.max);

        world_position.distance_squared(nearest_point) < radius * radius
    };

    let reaches_ground = light_reaches(view_bounds);

    if !reaches_ground && !anchor_bounds.is_some_and(light_reaches) {
        return None;
    }

    let color = light.color;

    let radiance = vec3(color.red, color.green, color.blue) * (light.intensity * intensity_scale);

    if light.intensity <= 0.0 || intensity_scale <= 0.0 || !radiance.is_finite() || radiance.max_element() <= 0.0 {
        return None;
    }

    // Sample once per visible light before separating ground and anchor-only paths.
    let radiance = radiance.max(Vec3::ZERO) * flicker_multiplier();

    if !radiance.is_finite() {
        return None;
    }

    // Anchor-only lights never occupy a ground shadow tile.
    if !reaches_ground {
        return Some(PointTarget::AnchorsOnly(radiance));
    }

    // Project both axes to preserve the light footprint under camera rotation.
    let clip_centre = world_to_clip.transform_point2(world_position);

    let clip_axis_x = world_to_clip.transform_vector2(Vec2::X * radius);

    let clip_axis_y = world_to_clip.transform_vector2(Vec2::Y * radius);

    if !clip_centre.is_finite() || !clip_axis_x.is_finite() || !clip_axis_y.is_finite() {
        return None;
    }

    Some(PointTarget::Ground([
        // The point shader expects the centre, two axes and linear radiance in this order.
        clip_centre.x,
        clip_centre.y,
        clip_axis_x.x,
        clip_axis_x.y,
        clip_axis_y.x,
        clip_axis_y.y,
        radiance.x,
        radiance.y,
        radiance.z,
        // Atlas allocation fills the last three components for shadowed lights.
        0.0,
        0.0,
        0.0,
    ]))
}

fn allocate_light_shadows(
    candidates: &mut Vec<Candidate>,
    frame: &mut Frame,
    lighting: &Lighting,
    shadow_index: &ShadowIndex,
    receivers: &Receivers,
    shadow_mesh: &mut ShadowMesh,
    atlas_settings: ShadowAtlasSettings,
) {
    // Prefer higher priorities, then larger lights, with the entity as a stable tie-breaker.
    candidates.sort_unstable_by(|left, right| {
        right
            .priority
            .cmp(&left.priority)
            .then_with(|| right.light.radius.total_cmp(&left.light.radius))
            .then_with(|| left.light_entity.cmp(&right.light_entity))
    });

    let atlas_state = &mut frame.atlas_state;
    let mut remaining_tiles = atlas_settings.capacity();
    let mut dropped_lights = 0;
    let mut overflow_count = 0;

    atlas_state.projection_count = 0;

    candidates.retain(|lamp| {
        // Apply the same exclusion before probing overflow or updating the cached shadow.
        let blocking_caster = |caster_entity| {
            if lamp
                .excluded_owner
                .is_some_and(|owner| receivers.owner(caster_entity) == owner)
            {
                return None;
            }

            receivers.casters.get(caster_entity).ok()
        };

        if remaining_tiles == 0 {
            // Overflow only affects lights with at least one projected shadow.
            if overflow_count == atlas_state.overflow_probes.len() {
                atlas_state.overflow_probes.push(default());
            }

            let overflow_probe = &mut atlas_state.overflow_probes[overflow_count];

            overflow_count += 1;

            let mut needs_tile = false;

            shadow_index.visit_point(
                &lamp.light,
                lamp.world_position,
                lighting.dynamic_shadows,
                |caster_entity, footprint| {
                    if !needs_tile && blocking_caster(caster_entity).is_some() {
                        needs_tile = overflow_probe.blocks(lamp, footprint, shadow_mesh, &mut atlas_state.projection_count);
                    }
                },
            );

            let mut light = lamp.light;

            if needs_tile {
                match atlas_settings.overflow {
                    ShadowAtlasOverflow::DropLight => {
                        dropped_lights += 1;
                        return false;
                    }
                    ShadowAtlasOverflow::DisableShadows => {
                        light.shadows = false;
                        frame.stats.fallback_lights += 1;
                    }
                }
            }

            // The zero tile width tells the ground shader to skip the shadow mask.
            // Apply the same decision to receivers without modifying the light component.
            frame
                .receivers
                .push_lamp(&light, lamp.world_position, lamp.instance, lamp.excluded_owner);

            frame.light_instances.push(lamp.instance);
            return false;
        }

        let cached_shadow = atlas_state.shadow_cache.entry(lamp.light_entity).or_default();

        cached_shadow.begin(lamp);

        shadow_index.visit_point(
            &lamp.light,
            lamp.world_position,
            lighting.dynamic_shadows,
            |caster_entity, footprint| {
                if let Some(caster) = blocking_caster(caster_entity) {
                    let opacity = caster.opacity.clamp(0.0, 1.0);

                    atlas_state.projection_count +=
                        usize::from(cached_shadow.visit(lamp, caster_entity, footprint, opacity, shadow_mesh));
                }
            },
        );

        // A light without projected shadows needs no tile.
        if !cached_shadow.finish() {
            frame
                .receivers
                .push_lamp(&lamp.light, lamp.world_position, lamp.instance, lamp.excluded_owner);

            frame.light_instances.push(lamp.instance);
            return false;
        }

        remaining_tiles -= 1;
        true
    });

    atlas_state.overflow_probes.truncate(overflow_count);

    // Receivers use the same admitted lights as the ground pass.
    for lamp in &*candidates {
        frame
            .receivers
            .push_lamp(&lamp.light, lamp.world_position, lamp.instance, lamp.excluded_owner);
    }

    atlas::allocate(candidates, frame, atlas_settings, dropped_lights);
}

fn extract_roofs(frame: &mut Frame, roof_index: &RoofIndex, world_to_clip: Affine2, view_bounds: Rect) {
    roof_index.visit(view_bounds, |outline, coverage| {
        let initial_vertex_count = frame.roof_vertices.len();
        let fan_origin = world_to_clip.transform_point2(outline[0]);

        for edge in outline[1..].windows(2) {
            let edge_start = world_to_clip.transform_point2(edge[0]);
            let edge_end = world_to_clip.transform_point2(edge[1]);

            if fan_origin.is_finite() && edge_start.is_finite() && edge_end.is_finite() {
                for vertex in [fan_origin, edge_start, edge_end] {
                    frame.roof_vertices.push([vertex.x, vertex.y, coverage]);
                }
            }
        }

        frame.stats.visible_roofs += usize::from(frame.roof_vertices.len() > initial_vertex_count);
    });

    frame.stats.roof_triangles = frame.roof_vertices.len() / 3;
}

fn extract_directional_shadows(
    frame: &mut Frame,
    lighting: &Lighting,
    shadow_index: &ShadowIndex,
    casters: &Query<&ShadowCaster>,
    shadow_mesh: &mut ShadowMesh,
    world_to_clip: Affine2,
    view_bounds: Rect,
) {
    let sun = &lighting.directional_light;
    if !lighting.static_shadows || sun.elevation <= 0.0 {
        return;
    }

    let max_shadow_length = lighting.shadow_limit();
    shadow_index.visit_directional(
        sun,
        view_bounds,
        max_shadow_length,
        lighting.dynamic_shadows,
        |caster_entity, footprint| {
            let Ok(caster) = casters.get(caster_entity) else {
                return;
            };

            let opacity = caster.opacity.clamp(0.0, 1.0);
            shadow_mesh.clear();
            shadow_mesh.directional(footprint, sun, max_shadow_length);

            for &world_vertex in shadow_mesh.triangles.iter().flatten() {
                let clip_position = world_to_clip.transform_point2(world_vertex);
                frame.sun_shadow_vertices.push([clip_position.x, clip_position.y, opacity]);
            }
        },
    );
}

#[allow(clippy::needless_pass_by_value, clippy::too_many_arguments)]
pub(crate) fn extract(
    receivers: Extract<Receivers>,
    lighting: Extract<Res<Lighting>>,
    shadow_index: Extract<Res<ShadowIndex>>,
    roof_index: Extract<Res<RoofIndex>>,
    cameras: Extract<Query<CameraData, With<Camera2d>>>,
    point_lights: Extract<Query<LightData>>,
    device: Option<Res<RenderDevice>>,
    mut frames: ResMut<Frames>,
    mut shadow_mesh: Local<ShadowMesh>,
    mut candidates: Local<Vec<Candidate>>,
    mut light_index: Local<LightIndex>,
    mut anchor_only_lights: Local<Vec<Source>>,
) {
    // Release resources belonging to removed cameras.
    frames
        .0
        .retain(|&camera_entity, _| lighting.enabled && cameras.contains(camera_entity));

    if !lighting.enabled {
        return;
    }

    let max_texture_dimension = device
        .as_ref()
        .map_or(u32::MAX, |render_device| render_device.limits().max_texture_dimension_2d);

    for (camera_entity, camera, projection, camera_transform, camera_options, atlas_settings, camera_layers) in &cameras {
        let (Projection::Orthographic(_), Some((world_to_clip, view_bounds)), Some(target_size), Some(atlas_settings)) = (
            projection,
            camera_mapping(camera, camera_transform),
            camera.physical_target_size(),
            atlas_settings.copied().unwrap_or_default().resolved(max_texture_dimension),
        ) else {
            frames.0.remove(&camera_entity);
            continue;
        };

        let has_sprites = !receivers.sprites.is_empty();

        let frame = frames.0.entry(camera_entity).or_default();
        let show_mask = camera_options.show_mask;

        frame.begin(&lighting, atlas_settings.atlas_size, show_mask, has_sprites);

        // Roof coverage also applies at night and with cast shadows disabled.
        if !show_mask {
            extract_roofs(frame, &roof_index, world_to_clip, view_bounds);
        }

        candidates.clear();
        anchor_only_lights.clear();

        // Visible sprites can sample lights outside the camera bounds through their anchors.
        let anchor_bounds = receivers.collect(&mut frame.receivers, view_bounds, camera_layers.unwrap_or_default());

        if !show_mask && lighting.point_light_scale > 0.0 {
            let unit_diameter_pixels = atlas::unit_diameter(world_to_clip, target_size);

            for (light_entity, light, light_transform, priority) in &point_lights {
                let world_position = light_transform.translation().xy();

                let excluded_owner = || (!light.self_occlusion).then(|| receivers.owner(light_entity));

                let instance = match point_target(
                    light,
                    world_position,
                    lighting.point_light_scale,
                    world_to_clip,
                    view_bounds,
                    anchor_bounds,
                    || receivers.flicker_multiplier(light_entity),
                ) {
                    Some(PointTarget::Ground(instance)) => instance,

                    Some(PointTarget::AnchorsOnly(radiance)) => {
                        anchor_only_lights.push(Source::point(light, world_position, radiance, excluded_owner()));

                        continue;
                    }

                    None => continue,
                };

                // Unshadowed lights bypass atlas allocation.
                if !lighting.static_shadows || !light.shadows || !light.height.is_finite() || light.height <= 0.0 {
                    frame.receivers.push_lamp(light, world_position, instance, None);

                    frame.light_instances.push(instance);
                    continue;
                }

                let previous_tile_size = frame.atlas_state.requested_sizes.get(&light_entity).copied();

                candidates.push(Candidate {
                    light_entity,
                    excluded_owner: excluded_owner(),
                    priority: priority.map_or(0, |shadow_priority| shadow_priority.0),
                    light: *light,
                    world_position,
                    instance,
                    tile_offset: None,
                    requested_size: atlas_settings.desired(unit_diameter_pixels * light.radius, previous_tile_size),
                    tile_size: atlas_settings.min_tile,
                });
            }
        }

        // Decide which lights can cast shadows before preparing the receiver data.
        allocate_light_shadows(
            &mut candidates,
            frame,
            &lighting,
            &shadow_index,
            &receivers,
            &mut shadow_mesh,
            atlas_settings,
        );

        // Receiver preparation consumes the offscreen list, so record its length first.
        frame.stats.anchor_only_lights = anchor_only_lights.len();
        receivers.prepare(
            &mut frame.receivers,
            world_to_clip,
            view_bounds,
            &mut anchor_only_lights,
            &lighting,
            &shadow_index,
            &roof_index,
            &mut light_index,
        );

        extract_directional_shadows(
            frame,
            &lighting,
            &shadow_index,
            &receivers.casters,
            &mut shadow_mesh,
            world_to_clip,
            view_bounds,
        );
    }
}
