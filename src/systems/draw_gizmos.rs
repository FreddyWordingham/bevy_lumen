use bevy::{prelude::*, sprite::SpriteImageMode};

use super::{
    extract::camera_mapping,
    receivers::{Receivers, anchor_sample, sprite_geometry},
};
use crate::{
    components::{LumenCamera, PointLight, ShadowReceiver},
    resources::{LumenGizmos, RoofIndex, ShadowIndex},
};

#[allow(clippy::needless_pass_by_value)]
pub(crate) fn draw_gizmos(
    mut gizmos: Gizmos,
    settings: Res<LumenGizmos>,
    cameras: Query<(&Camera, &Projection, &GlobalTransform), With<LumenCamera>>,
    shadows: Res<ShadowIndex>,
    roofs: Res<RoofIndex>,
    lights: Query<(&PointLight, &GlobalTransform)>,
    receivers: Receivers,
) {
    // Combine camera bounds to avoid drawing overlapping views twice.
    let Some(bounds) = cameras
        .iter()
        .filter(|(_, projection, _)| matches!(projection, Projection::Orthographic(_)))
        .filter_map(|(camera, _, transform)| camera_mapping(camera, transform).map(|(_, bounds)| bounds))
        .reduce(|combined, bounds| combined.union(bounds))
    else {
        return;
    };

    if let Some(colour) = settings.shadow_casters {
        shadows.visit_rect(bounds, |_, footprint| {
            gizmos.lineloop_2d(footprint.vertices().iter().copied(), colour);
        });
    }

    if let Some(colour) = settings.roofs {
        roofs.visit(bounds, |vertices, _| {
            gizmos.lineloop_2d(vertices.iter().copied(), colour);
        });
    }

    if let Some(colour) = settings.point_light_radii {
        for (light, transform) in &lights {
            let centre = transform.translation().xy();

            if !centre.is_finite() || !light.radius.is_finite() || light.radius <= 0.0 || light.radius > PointLight::MAX_RADIUS
            {
                continue;
            }

            let nearest_point = centre.clamp(bounds.min, bounds.max);

            if nearest_point.distance_squared(centre) <= light.radius * light.radius {
                gizmos.circle_2d(centre, light.radius, colour);
            }
        }
    }

    if settings.shadow_receivers.is_some() || settings.light_anchors.is_some() {
        draw_receivers(&mut gizmos, &settings, &receivers, bounds);
    }
}

fn draw_receivers(gizmos: &mut Gizmos, settings: &LumenGizmos, receivers: &Receivers, bounds: Rect) {
    for (_, sprite, anchor, transform, visibility, receiver, emissive, offset, _) in &receivers.sprites {
        // Emission takes precedence over receiver lighting.
        if !visibility.get() || emissive.is_some() || !matches!(sprite.image_mode, SpriteImageMode::Auto) {
            continue;
        }

        let Some((size, _, _)) = receivers.sprite_region(sprite) else {
            continue;
        };

        let Some((centre, half_width, half_height, _)) = sprite_geometry(transform.to_matrix(), anchor.0, size, bounds) else {
            continue;
        };

        if let Some(colour) = settings.shadow_receivers {
            let corners = [
                centre - half_width - half_height,
                centre + half_width - half_height,
                centre + half_width + half_height,
                centre - half_width + half_height,
            ];

            gizmos.lineloop_2d(corners, colour);
        }

        if let Some(colour) = settings.light_anchors
            && receiver == Some(&ShadowReceiver::Anchored)
        {
            let sample = anchor_sample(transform, offset);

            if sample.is_finite() {
                gizmos.line_2d(centre, sample, colour);
                gizmos.circle_2d(sample, 0.08, colour);
            }
        }
    }
}
