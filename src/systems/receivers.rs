use bevy::{
    camera::visibility::RenderLayers,
    ecs::system::SystemParam,
    math::Affine2,
    prelude::*,
    sprite::{Anchor, SpriteAlphaMode, SpriteImageMode},
};

use crate::{
    components::{Emissive, LightAnchor, LightFlicker, ShadowCaster, ShadowOwner, ShadowReceiver},
    resources::{Lighting, RoofIndex, ShadowIndex},
    types::{LightIndex, ReceiverBatch, ShadowMobility, Source},
};

type Visual = (
    Entity,
    &'static Sprite,
    &'static Anchor,
    &'static GlobalTransform,
    &'static ViewVisibility,
    Option<&'static ShadowReceiver>,
    Option<&'static Emissive>,
    Option<&'static LightAnchor>,
    Option<&'static RenderLayers>,
);

type Tagged = Or<(With<ShadowReceiver>, With<Emissive>)>;

#[derive(SystemParam)]
pub(crate) struct Receivers<'w, 's> {
    pub(crate) sprites: Query<'w, 's, Visual, Tagged>,

    flickers: Query<'w, 's, &'static LightFlicker>,
    time: Option<Res<'w, Time<Virtual>>>,

    owners: Query<'w, 's, &'static ShadowOwner>,
    pub(super) casters: Query<'w, 's, &'static ShadowCaster>,

    images: Option<Res<'w, Assets<Image>>>,
    layouts: Option<Res<'w, Assets<TextureAtlasLayout>>>,
}

impl Receivers<'_, '_> {
    pub(super) fn flicker_multiplier(&self, entity: Entity) -> f32 {
        let Ok(flicker) = self.flickers.get(entity) else {
            return 1.0;
        };

        self.time
            .as_ref()
            .map_or(1.0, |time| flicker.multiplier(entity, time.elapsed_secs_f64()))
    }

    pub(super) fn owner(&self, entity: Entity) -> Entity {
        self.owners.get(entity).map_or(entity, |owner| owner.0)
    }

    /// Write the light and its potential blockers in the order expected by the receiver shader.
    #[allow(clippy::cast_precision_loss)]
    fn push_light_record(
        &self,
        batch: &mut ReceiverBatch,
        shadow_index: &ShadowIndex,
        owner: Entity,
        ray_bounds: Rect,
        light: Source,
        include_dynamic: bool,
    ) {
        batch
            .light_records
            .push(light.position_or_direction.extend(light.radius).to_array());

        let radiance_row = batch.light_records.push(light.radiance.extend(0.0).to_array());

        if light.shadows {
            shadow_index.visit_rect(ray_bounds, |caster_entity, footprint| {
                // Always skip the receiver's own casters and respect the emitter's exclusion.
                let caster_owner = self.owner(caster_entity);

                if caster_owner == owner || light.excluded_owner == Some(caster_owner) {
                    return;
                }

                let Ok(caster) = self.casters.get(caster_entity) else {
                    return;
                };

                if !include_dynamic && caster.mobility == ShadowMobility::Dynamic {
                    return;
                }

                // Share each caster outline across all lights and receivers in this batch.
                let outline_offset = *batch.outline_offsets.entry(caster_entity).or_insert_with(|| {
                    let vertices = footprint.vertices();

                    let outline_start = batch.caster_planes.push([vertices.len() as f32, 0.0, 0.0, 0.0]);

                    for (&edge_start, &edge_end) in vertices.iter().zip(vertices.iter().cycle().skip(1)) {
                        let inward_normal = (edge_end - edge_start).perp();

                        batch
                            .caster_planes
                            .push([inward_normal.x, inward_normal.y, edge_start.x, edge_start.y]);
                    }

                    outline_start
                });

                batch.light_records.push([
                    footprint.base_height,
                    footprint.top_height,
                    caster.opacity.clamp(0.0, 1.0),
                    outline_offset as f32,
                ]);
            });
        }

        // The last component tells the shader where the next light begins.
        let next_light_row = batch.light_records.len() as f32;
        batch.light_records.values_mut()[radiance_row][3] = next_light_row;
    }

    #[allow(clippy::too_many_arguments)]
    fn prepare_lighting(
        &self,
        batch: &mut ReceiverBatch,
        shadow_index: &ShadowIndex,
        lighting: &Lighting,
        owner: Entity,
        sample_bounds: Rect,
        receiver_mode: ShadowReceiver,
        receiver_height: f32,
        light_index: &LightIndex,
        first_anchor_only_light: usize,
    ) {
        let cast_shadows = lighting.static_shadows && receiver_mode != ShadowReceiver::NoShadows;
        let sun = lighting.directional_light;

        // Extend the receiver bounds towards the sun to include offscreen blockers.
        if sun.elevation > 0.0 && sun.azimuth.is_finite() {
            let max_shadow_length = lighting.shadow_limit();
            let sun_offset = Vec2::from_angle(sun.azimuth) * max_shadow_length;
            let ray_bounds = sample_bounds.union(Rect::from_corners(
                sample_bounds.min + sun_offset,
                sample_bounds.max + sun_offset,
            ));
            let sun_source = Source {
                position_or_direction: sun_offset.extend(max_shadow_length * sun.slope()),
                radius: 0.0,
                radiance: sun.radiance,
                shadows: cast_shadows && max_shadow_length > 0.0,
                excluded_owner: None,
            };
            self.push_light_record(batch, shadow_index, owner, ray_bounds, sun_source, lighting.dynamic_shadows);
        }

        // Only top faces reject lights below the receiving surface.
        let min_light_height = if matches!(receiver_mode, ShadowReceiver::Top { .. }) {
            receiver_height
        } else {
            f32::NEG_INFINITY
        };

        light_index.visit(sample_bounds, min_light_height, |lamp_index| {
            // Lights beyond the camera bounds can still reach an offscreen anchor.
            if lamp_index >= first_anchor_only_light && receiver_mode != ShadowReceiver::Anchored {
                return;
            }

            let mut lamp = batch.lamps[lamp_index];
            if lamp.position_or_direction.z < min_light_height {
                return;
            }

            let lamp_position = lamp.position_or_direction.xy();
            let nearest_point = lamp_position.clamp(sample_bounds.min, sample_bounds.max);
            if lamp_position.distance_squared(nearest_point) >= lamp.radius * lamp.radius {
                return;
            }

            lamp.shadows &= cast_shadows;
            self.push_light_record(
                batch,
                shadow_index,
                owner,
                sample_bounds.union_point(lamp_position),
                lamp,
                lighting.dynamic_shadows,
            );
        });
    }

    /// Resolve sprite size and signed UV extents after cropping and flipping.
    pub(super) fn sprite_region(&self, sprite: &Sprite) -> Option<(Vec2, Vec2, Vec2)> {
        let image_size = self.images.as_ref()?.get(&sprite.image)?.size().as_vec2();
        let atlas_rect = match &sprite.texture_atlas {
            Some(texture_atlas) => texture_atlas.texture_rect(self.layouts.as_ref()?)?.as_rect(),
            None => Rect::from_corners(Vec2::ZERO, image_size),
        };

        // A custom crop is relative to the atlas entry.
        let source_rect = sprite.rect.map_or(atlas_rect, |crop_rect| {
            Rect::from_corners(atlas_rect.min + crop_rect.min, atlas_rect.min + crop_rect.max)
        });
        let sprite_size = sprite.custom_size.unwrap_or_else(|| source_rect.size());

        let mut uv_origin = source_rect.min / image_size;
        let mut uv_size = source_rect.size() / image_size;

        if sprite.flip_x {
            uv_origin.x += uv_size.x;
            uv_size.x = -uv_size.x;
        }

        if sprite.flip_y {
            uv_origin.y += uv_size.y;
            uv_size.y = -uv_size.y;
        }

        (sprite_size.is_finite() && sprite_size.min_element() > 0.0 && uv_origin.is_finite() && uv_size.is_finite())
            .then_some((sprite_size, uv_origin, uv_size))
    }

    #[allow(clippy::cast_precision_loss, clippy::too_many_arguments)]
    pub(crate) fn prepare(
        &self,
        batch: &mut ReceiverBatch,
        world_to_clip: Affine2,
        view_bounds: Rect,
        anchor_only_lights: &mut Vec<Source>,
        lighting: &Lighting,
        shadow_index: &ShadowIndex,
        roof_index: &RoofIndex,
        light_index: &mut LightIndex,
    ) {
        if !batch.enabled {
            return;
        }

        // Keep the boundary between ground lights and lights visible only to anchors.
        let first_anchor_only_light = batch.lamps.len();
        batch.lamps.append(anchor_only_lights);
        light_index.rebuild(&batch.lamps, view_bounds, batch.draw_order.len());

        // Preserve sprite compositing order and break ties by entity.
        batch
            .draw_order
            .sort_unstable_by(|left, right| left.0.total_cmp(&right.0).then(left.1.cmp(&right.1)));

        for draw_index in 0..batch.draw_order.len() {
            let (sprite_entity, sprite, sprite_anchor, transform, _, receiver, emissive, light_offset, _) =
                self.sprites.get(batch.draw_order[draw_index].1).unwrap();

            // Emission takes precedence over receiver lighting.
            let receiver_mode = if emissive.is_some() {
                ShadowReceiver::Surface
            } else {
                receiver.copied().unwrap_or_default()
            };

            let Some((sprite_size, uv_origin, uv_size)) = self.sprite_region(sprite) else {
                continue;
            };

            let local_to_world = transform.to_matrix();
            let Some((world_centre, mut world_half_axis_x, mut world_half_axis_y, mut sample_bounds)) =
                sprite_geometry(local_to_world, sprite_anchor.0, sprite_size, view_bounds)
            else {
                continue;
            };

            let clip_centre = world_to_clip.transform_point2(world_centre);
            let clip_axis_x = world_to_clip.transform_vector2(world_half_axis_x);
            let clip_axis_y = world_to_clip.transform_vector2(world_half_axis_y);
            let mut sample_position = world_centre;

            // Anchored receivers use a single lighting position.
            if receiver_mode == ShadowReceiver::Anchored {
                sample_position = anchor_sample(transform, light_offset);
                if !sample_position.is_finite() {
                    continue;
                }

                world_half_axis_x = Vec2::ZERO;
                world_half_axis_y = Vec2::ZERO;
                sample_bounds = Rect::from_corners(sample_position, sample_position);
            }

            let Some(receiver_height) = sample_height(receiver_mode) else {
                continue;
            };

            let first_light_row = batch.light_records.len();
            let tint = sprite.color.to_linear();

            // A negative strength identifies an ordinary receiver.
            let emission_strength = emissive.copied().map_or_else(
                || {
                    self.prepare_lighting(
                        batch,
                        shadow_index,
                        lighting,
                        self.owner(sprite_entity),
                        sample_bounds,
                        receiver_mode,
                        receiver_height,
                        light_index,
                        first_anchor_only_light,
                    );

                    -1.0
                },
                |emission| emission.strength(self.flicker_multiplier(sprite_entity)),
            );

            batch.image_ids.push(sprite.image.id());
            batch.sprite_instances.push([
                // Clip-space centre and horizontal axis.
                clip_centre.x,
                clip_centre.y,
                clip_axis_x.x,
                clip_axis_x.y,
                // Vertical axis and world sample position.
                clip_axis_y.x,
                clip_axis_y.y,
                sample_position.x,
                sample_position.y,
                // World-space surface axes.
                world_half_axis_x.x,
                world_half_axis_x.y,
                world_half_axis_y.x,
                world_half_axis_y.y,
                // Texture coordinates.
                uv_origin.x,
                uv_origin.y,
                uv_size.x,
                uv_size.y,
                // Lighting records, height and tint alpha.
                first_light_row as f32,
                batch.light_records.len() as f32,
                receiver_height,
                sprite.color.alpha(),
                // Zero selects per-pixel roof coverage.
                // Anchors store one plus the coverage at the sample position.
                alpha_cutoff(sprite.alpha_mode),
                if receiver_mode == ShadowReceiver::Anchored {
                    1.0 + roof_index.coverage_at(sample_position)
                } else {
                    0.0
                },
                // Linear tint and emission strength.
                tint.red,
                tint.green,
                tint.blue,
                emission_strength,
            ]);
        }
    }

    /// Select sprites before point-light culling.
    ///
    /// Only visible anchored sprites can require light outside this camera's world bounds.
    pub(crate) fn collect(&self, batch: &mut ReceiverBatch, view_bounds: Rect, camera_layers: &RenderLayers) -> Option<Rect> {
        if !batch.enabled {
            return None;
        }

        let mut anchor_bounds: Option<Rect> = None;

        for (sprite_entity, sprite, sprite_anchor, transform, visibility, receiver, emissive, light_offset, sprite_layers) in
            &self.sprites
        {
            if !visibility.get()
                || !camera_layers.intersects(sprite_layers.unwrap_or_default())
                || !matches!(sprite.image_mode, SpriteImageMode::Auto)
            {
                continue;
            }

            batch.draw_order.push((transform.translation().z, sprite_entity));

            if emissive.is_some() || receiver != Some(&ShadowReceiver::Anchored) {
                continue;
            }

            let sample_position = anchor_sample(transform, light_offset);
            if !sample_position.is_finite() || view_bounds.contains(sample_position) {
                continue;
            }

            // Another camera may have marked this sprite visible, so check this view as well.
            let Some((sprite_size, _, _)) = self.sprite_region(sprite) else {
                continue;
            };

            if sprite_geometry(transform.to_matrix(), sprite_anchor.0, sprite_size, view_bounds).is_some() {
                anchor_bounds = Some(anchor_bounds.map_or_else(
                    || Rect::from_corners(sample_position, sample_position),
                    |sample_bounds| sample_bounds.union_point(sample_position),
                ));
            }
        }

        anchor_bounds
    }
}

/// Reject invalid heights before storing the receiver in the GPU buffer.
fn sample_height(receiver: ShadowReceiver) -> Option<f32> {
    let height = match receiver {
        ShadowReceiver::Top { height } | ShadowReceiver::Elevated { height } => height,
        _ => 0.0,
    };

    (height.is_finite() && height >= 0.0).then_some(height)
}

/// Encode the sprite alpha mode for the coverage function in receivers.wgsl.
const fn alpha_cutoff(alpha_mode: SpriteAlphaMode) -> f32 {
    match alpha_mode {
        SpriteAlphaMode::Blend => -1.0,
        SpriteAlphaMode::Opaque => -2.0,
        SpriteAlphaMode::Mask(threshold) => threshold.clamp(0.0, 1.0),
    }
}

/// Resolve the lighting sample in world space.
pub(super) fn anchor_sample(transform: &GlobalTransform, light_offset: Option<&LightAnchor>) -> Vec2 {
    light_offset.map_or_else(
        || transform.translation().xy(),
        |light_anchor| transform.transform_point(light_anchor.0.extend(0.0)).xy(),
    )
}

/// A sprite's world centre, axes and bounding box for the current camera.
pub(super) fn sprite_geometry(
    local_to_world: Mat4,
    sprite_anchor: Vec2,
    sprite_size: Vec2,
    view_bounds: Rect,
) -> Option<(Vec2, Vec2, Vec2, Rect)> {
    let world_half_axis_x = local_to_world.x_axis.xy() * sprite_size.x * 0.5;
    let world_half_axis_y = local_to_world.y_axis.xy() * sprite_size.y * 0.5;

    let world_centre =
        local_to_world.w_axis.xy() - 2.0 * (world_half_axis_x * sprite_anchor.x + world_half_axis_y * sprite_anchor.y);
    let sprite_bounds = Rect::from_center_half_size(world_centre, world_half_axis_x.abs() + world_half_axis_y.abs());

    (local_to_world.is_finite()
        && sprite_bounds.min.cmple(view_bounds.max).all()
        && view_bounds.min.cmple(sprite_bounds.max).all())
    .then_some((world_centre, world_half_axis_x, world_half_axis_y, sprite_bounds))
}
