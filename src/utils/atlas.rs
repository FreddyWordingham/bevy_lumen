use std::cmp::Reverse;

use bevy::{math::Affine2, prelude::*};

use crate::{
    components::ShadowAtlasSettings,
    constants::TEXELS_PER_ATLAS_AXIS,
    types::{Candidate, Frame},
};

/// Largest projected diameter in physical pixels for a unit-radius light.
pub(crate) fn unit_diameter(clip: Affine2, size: UVec2) -> f32 {
    let x = clip.matrix2.x_axis * size.as_vec2();
    let y = clip.matrix2.y_axis * size.as_vec2();
    f32::midpoint((x + y.perp()).length(), (x - y.perp()).length())
}

const fn area(side: u16) -> u32 {
    (side as u32).pow(2)
}

/// Map an aligned area offset to a square in Morton order.
pub(crate) fn tile(cursor: u32, side: u16) -> Vec3 {
    debug_assert_eq!(cursor % area(side), 0);
    debug_assert!(cursor + area(side) <= area(TEXELS_PER_ATLAS_AXIS));

    let (mut x, mut y, mut span) = (0, 0, TEXELS_PER_ATLAS_AXIS);
    while span > side {
        span /= 2;

        let quadrant = (cursor / area(span)) % 4;

        if quadrant & 1 != 0 {
            x += span;
        }

        if quadrant & 2 != 0 {
            y += span;
        }
    }

    vec3(f32::from(x), f32::from(y), f32::from(side))
}

/// Convert local coordinates to the atlas's clip space.
pub(crate) fn local_to_atlas_space(local: Vec2, tile: Vec3) -> Vec2 {
    let uv = (local * vec2(0.5, -0.5) + Vec2::splat(0.5)).clamp(Vec2::ZERO, Vec2::ONE);
    let pixel = tile.xy() + uv * tile.z;
    pixel / f32::from(TEXELS_PER_ATLAS_AXIS) * vec2(2.0, -2.0) + vec2(-1.0, 1.0)
}

/// Input is in priority order.
///
/// Each admitted lamp already owns its minimum.
pub(crate) fn allocate(lamps: &mut [Candidate], frame: &mut Frame, settings: ShadowAtlasSettings, dropped: usize) {
    let state = &mut frame.atlas_state;

    state.previous.clear();

    let mut spare = area(TEXELS_PER_ATLAS_AXIS);

    // Reserve minimum tiles and retain requested resolution.
    for lamp in &*lamps {
        state.previous.insert(lamp.id, lamp.desired);
        spare -= area(lamp.side);
    }

    // Upgrade one resolution tier at a time.
    let mut side = settings.min_tile;

    while side < settings.max_tile && spare >= 3 * area(side) {
        for lamp in &mut *lamps {
            if lamp.side == side && lamp.desired > side {
                lamp.side *= 2;

                spare -= 3 * area(side);

                if spare < 3 * area(side) {
                    break;
                }
            }
        }

        side *= 2;
    }

    // Larger squares must be placed first.
    lamps.sort_unstable_by_key(|l| (Reverse(l.side), l.id));

    let mut cursor = 0;

    let mut counts = [0; 6];

    for lamp in lamps {
        let rect = tile(cursor, lamp.side);

        cursor += area(lamp.side);

        counts[lamp.side.ilog2() as usize - 6] += 1;

        // Convert the previously generated local geometry
        // into atlas clip space.
        for v in &mut frame.atlas_vertices.values_mut()[lamp.vertices.clone()] {
            let p = local_to_atlas_space(vec2(v[0], v[1]), rect);
            v[0] = p.x;
            v[1] = p.y;
        }

        // Preserve Stage 6B's GPU instance layout.
        lamp.instance[9..].copy_from_slice(&rect.to_array());

        frame.points.push(lamp.instance);
    }

    let report = settings.log_allocations.then_some((counts, dropped));

    if report.is_some() && report != state.last {
        info!(
            "Atlas [64, 128, 256, 512, 1024, 2048] = \
             {counts:?}, dropped {dropped}"
        );
    }

    state.last = report;
}
