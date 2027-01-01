use bevy::{
    camera::visibility::RenderLayers,
    ecs::system::SystemParam,
    math::Affine2,
    prelude::*,
    sprite::{Anchor, SpriteAlphaMode, SpriteImageMode},
};

use crate::{
    components::{Emissive, LightAnchor, ShadowCaster, ShadowOwner, ShadowReceiver},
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
    owners: Query<'w, 's, &'static ShadowOwner>,
    casters: Query<'w, 's, &'static ShadowCaster>,
    images: Option<Res<'w, Assets<Image>>>,
    layouts: Option<Res<'w, Assets<TextureAtlasLayout>>>,
}

impl Receivers<'_, '_> {
    fn owner(&self, id: Entity) -> Entity {
        self.owners.get(id).map_or(id, |owner| owner.0)
    }

    /// Store a light followed by only the foreign
    /// prisms that can block its rays.
    #[allow(clippy::cast_precision_loss)]
    fn source(&self, b: &mut ReceiverBatch, index: &ShadowIndex, owner: Entity, area: Rect, light: Source, dynamic: bool) {
        b.rays.push(light.xyz.extend(light.radius).to_array());

        let header = b.rays.push(light.rgb.extend(0.0).to_array());

        if light.shadows {
            index.visit_rect(area, |id, fp| {
                // The critical ownership test.
                if self.owner(id) == owner {
                    return;
                }

                let Ok(c) = self.casters.get(id) else {
                    return;
                };

                if !dynamic && c.mobility == ShadowMobility::Dynamic {
                    return;
                }

                // Upload each caster outline only once.
                let first = *b.starts.entry(id).or_insert_with(|| {
                    let v = fp.vertices();

                    let start = b.planes.push([v.len() as f32, 0.0, 0.0, 0.0]);

                    for (&a, &z) in v.iter().zip(v.iter().cycle().skip(1)) {
                        let n = (z - a).perp();

                        b.planes.push([n.x, n.y, a.x, a.y]);
                    }

                    start
                });

                b.rays.push([fp.base, fp.top, c.opacity.clamp(0.0, 1.0), first as f32]);
            });
        }

        let end = b.rays.len() as f32;

        b.rays.values_mut()[header][3] = end;
    }

    #[allow(clippy::too_many_arguments)]
    fn lighting(
        &self,
        batch: &mut ReceiverBatch,
        index: &ShadowIndex,
        sky: &Lighting,
        owner: Entity,
        area: Rect,
        mode: ShadowReceiver,
        height: f32,
        lights: &LightIndex,
    ) {
        let shadows = sky.static_shadows && mode != ShadowReceiver::NoShadows;

        let sun = sky.directional_light;

        // ------------------------------------------------
        // Directional sunlight
        // ------------------------------------------------

        if sun.elevation > 0.0 && sun.azimuth.is_finite() {
            let cap = sky.shadow_limit();

            let d = Vec2::from_angle(sun.azimuth) * cap;

            let region = area.union(Rect::from_corners(area.min + d, area.max + d));

            let source = Source {
                xyz: d.extend(cap * sun.slope()),

                radius: 0.0,

                rgb: sun.radiance,

                shadows: shadows && cap > 0.0,
            };

            self.source(batch, index, owner, region, source, sky.dynamic_shadows);
        }

        // ------------------------------------------------
        // Point lights
        // ------------------------------------------------

        // Only upward-facing surfaces reject lamps
        // underneath them.
        let min_z = if matches!(mode, ShadowReceiver::Top { .. }) {
            height
        } else {
            f32::NEG_INFINITY
        };

        lights.visit(area, min_z, |i| {
            let mut lamp = batch.lamps[i];

            // Individual height rejection.
            if lamp.xyz.z < min_z {
                return;
            }

            let pos = lamp.xyz.xy();

            let nearest = pos.clamp(area.min, area.max);

            // Exact circle-versus-rectangle test.
            if pos.distance_squared(nearest) >= lamp.radius * lamp.radius {
                return;
            }

            lamp.shadows &= shadows;

            self.source(batch, index, owner, area.union_point(pos), lamp, sky.dynamic_shadows);
        });
    }

    fn region(&self, sprite: &Sprite) -> Option<(Vec2, Vec2, Vec2)> {
        let pixels = self.images.as_ref()?.get(&sprite.image)?.size().as_vec2();

        let atlas = match &sprite.texture_atlas {
            Some(a) => a.texture_rect(self.layouts.as_ref()?)?.as_rect(),

            None => Rect::from_corners(Vec2::ZERO, pixels),
        };

        let rect = sprite
            .rect
            .map_or(atlas, |r| Rect::from_corners(atlas.min + r.min, atlas.min + r.max));

        let size = sprite.custom_size.unwrap_or_else(|| rect.size());

        let mut uv = rect.min / pixels;

        let mut span = rect.size() / pixels;

        if sprite.flip_x {
            uv.x += span.x;
            span.x = -span.x;
        }

        if sprite.flip_y {
            uv.y += span.y;
            span.y = -span.y;
        }

        (size.is_finite() && size.min_element() > 0.0 && uv.is_finite() && span.is_finite()).then_some((size, uv, span))
    }

    #[allow(clippy::cast_precision_loss, clippy::too_many_arguments)]
    pub(crate) fn prepare(
        &self,
        batch: &mut ReceiverBatch,
        clip: Affine2,
        bounds: Rect,
        layers: &RenderLayers,
        sky: &Lighting,
        index: &ShadowIndex,
        roofs: &RoofIndex,
        lights: &mut LightIndex,
    ) {
        if !batch.enabled {
            return;
        }

        // Collect visible sprites on this camera's layers.
        for (id, sprite, _, transform, visible, _, _, _, mask) in &self.sprites {
            if visible.get()
                && layers.intersects(mask.unwrap_or_default())
                && matches!(sprite.image_mode, SpriteImageMode::Auto)
            {
                batch.order.push((transform.translation().z, id));
            }
        }

        // Build the point light index for this camera.
        lights.rebuild(&batch.lamps, bounds, batch.order.len());

        // Draw lower sprites first.
        batch.order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));

        for i in 0..batch.order.len() {
            let (id, sprite, anchor, transform, _, receiver, emission, offset, _) = self.sprites.get(batch.order[i].1).unwrap();

            // Emission takes precedence over receiver lighting.
            let mode = if emission.is_some() {
                ShadowReceiver::Surface
            } else {
                receiver.copied().unwrap_or_default()
            };

            let Some((size, uv, span)) = self.region(sprite) else {
                continue;
            };

            let matrix = transform.to_matrix();

            let mut half_x = matrix.x_axis.xy() * size.x * 0.5;

            let mut half_y = matrix.y_axis.xy() * size.y * 0.5;

            let centre = transform.translation().xy() - 2.0 * (half_x * anchor.0.x + half_y * anchor.0.y);

            let mut area = Rect::from_center_half_size(centre, half_x.abs() + half_y.abs());

            if !matrix.is_finite() || !area.min.cmple(bounds.max).all() || !bounds.min.cmple(area.max).all() {
                continue;
            }

            let clip_centre = clip.transform_point2(centre);

            let axis_x = clip.transform_vector2(half_x);

            let axis_y = clip.transform_vector2(half_y);

            let mut sample = centre;

            // Anchored receivers use a single lighting position.
            if mode == ShadowReceiver::Anchored {
                sample = matrix.transform_point3(offset.map_or(Vec2::ZERO, |a| a.0).extend(0.0)).xy();

                if !sample.is_finite() {
                    continue;
                }

                half_x = Vec2::ZERO;
                half_y = Vec2::ZERO;

                area = Rect::from_corners(sample, sample);
            }

            let height = match mode {
                ShadowReceiver::Top { height } | ShadowReceiver::Elevated { height } => height,

                _ => 0.0,
            };

            if !height.is_finite() || height < 0.0 {
                continue;
            }

            let first = batch.rays.len();

            let tint = sprite.color.to_linear();

            // A negative strength identifies an ordinary receiver.
            let strength = emission.copied().map_or_else(
                || {
                    self.lighting(batch, index, sky, self.owner(id), area, mode, height, lights);
                    -1.0
                },
                Emissive::strength,
            );

            let cutoff = match sprite.alpha_mode {
                SpriteAlphaMode::Blend => -1.0,

                SpriteAlphaMode::Opaque => -2.0,

                SpriteAlphaMode::Mask(threshold) => threshold.clamp(0.0, 1.0),
            };

            batch.images.push(sprite.image.id());

            batch.quads.push([
                // Clip-space centre and horizontal axis.
                clip_centre.x,
                clip_centre.y,
                axis_x.x,
                axis_x.y,
                // Vertical axis and world sample position.
                axis_y.x,
                axis_y.y,
                sample.x,
                sample.y,
                // World-space surface axes.
                half_x.x,
                half_x.y,
                half_y.x,
                half_y.y,
                // Texture coordinates.
                uv.x,
                uv.y,
                span.x,
                span.y,
                // Lighting records, height and tint alpha.
                first as f32,
                batch.rays.len() as f32,
                height,
                sprite.color.alpha(),
                // Zero selects pixel coverage. Anchors store 1 + world-space coverage.
                cutoff,
                if mode == ShadowReceiver::Anchored {
                    1.0 + roofs.coverage_at(sample)
                } else {
                    0.0
                },
                // Linear tint and emission strength.
                tint.red,
                tint.green,
                tint.blue,
                strength,
            ]);
        }
    }
}
