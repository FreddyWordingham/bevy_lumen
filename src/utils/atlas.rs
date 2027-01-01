use std::cmp::Reverse;

use bevy::{math::Affine2, prelude::*};

use crate::{
    components::ShadowAtlasSettings,
    types::{AtlasState, Candidate, Frame},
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
pub(crate) fn tile(cursor: u32, side: u16, atlas_size: u16) -> Vec3 {
    debug_assert_eq!(cursor % area(side), 0);

    debug_assert!(cursor + area(side) <= area(atlas_size));

    let (mut x, mut y, mut span) = (0, 0, atlas_size);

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
pub(crate) fn local_to_atlas_space(local: Vec2, tile: Vec3, atlas_size: u16) -> Vec2 {
    let uv = (local * vec2(0.5, -0.5) + Vec2::splat(0.5)).clamp(Vec2::ZERO, Vec2::ONE);
    let pixel = tile.xy() + uv * tile.z;
    pixel / f32::from(atlas_size) * vec2(2.0, -2.0) + vec2(-1.0, 1.0)
}

/// Input is in priority order.
///
/// Each admitted lamp already owns its minimum.
pub(crate) fn allocate(lamps: &mut [Candidate], frame: &mut Frame, settings: ShadowAtlasSettings, dropped: usize) {
    let state = &mut frame.atlas_state;

    state.previous.clear();

    let mut spare = area(settings.atlas_size);

    // Reserve minimum tiles and retain
    // requested resolutions.
    for lamp in &*lamps {
        state.previous.insert(lamp.id, lamp.desired);

        spare -= area(lamp.side);
    }

    // Preserve Stage 6C's tiered upgrades.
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

    // Release any light that is no longer admitted.
    state.lights.retain(|id, _| state.previous.contains_key(id));

    // Preserve compatible tile locations.
    place(lamps, state, settings.atlas_size);

    // Generate GPU work only where necessary.
    let counts = queue_tiles(lamps, frame, frame.atlas.is_some());

    let state = &mut frame.atlas_state;

    let counters = &mut frame.stats;
    counters.atlas_size = settings.atlas_size;
    counters.atlas_capacity = settings.capacity();
    counters.visible_lights = frame.points.len() + dropped;
    counters.shadowed_lights = lamps.len();
    counters.dropped_lights = dropped;
    counters.shadow_projections = state.projected;
    counters.atlas_tiles_redrawn = state.redrawn;
    counters.atlas_tiles_reused = lamps.len() - state.redrawn;
    counters.atlas_tiles_by_size = counts;
    counters.atlas_triangles = state.split / 3;

    let report =
        settings
            .log_allocations
            .then_some((counts, dropped, counters.fallback_lights, state.projected, state.redrawn));

    if report.is_some() && report != state.last {
        info!(
            "Atlas {} [64, 128, 256, 512, 1024, 2048] = {counts:?}, dropped {dropped}, \
             fallback {}, projected {}, redraw {}, reused {}",
            counters.atlas_size, counters.fallback_lights, state.projected, state.redrawn, counters.atlas_tiles_reused,
        );
    }

    state.last = report;
}

/// Reserve surviving owners first within each size.
///
/// One flag per 64 by 64 square, expressed in the same Morton order as `tile()`.
fn place(lamps: &mut [Candidate], state: &AtlasState, atlas_size: u16) {
    const UNIT: usize = 64 * 64;

    let mut slots = [false; area(ShadowAtlasSettings::MAX_ATLAS_SIZE) as usize / UNIT];
    let used = &mut slots[..area(atlas_size) as usize / UNIT];

    // Larger squares must be placed first.
    lamps.sort_unstable_by_key(|l| (Reverse(l.side), l.id));

    // Process lights with equal tile sizes together.
    for group in lamps.chunk_by_mut(|a, b| a.side == b.side) {
        let step = area(group[0].side) as usize / UNIT;

        // Retain compatible previous allocations.
        for lamp in &mut *group {
            lamp.cursor = None;

            if let Some((old, side)) = state.lights[&lamp.id].slot
                && side == lamp.side
            {
                let start = old as usize / UNIT;

                let Some(block) = used.get_mut(start..start + step) else {
                    continue;
                };

                if !block.contains(&true) {
                    block.fill(true);

                    lamp.cursor = Some(old);
                }
            }
        }

        // Find unused aligned regions of this size.
        let mut free = used
            .chunks_exact_mut(step)
            .enumerate()
            .filter(|(_, block)| !block.contains(&true));

        // Assign the remaining lights.
        for lamp in group.iter_mut().filter(|l| l.cursor.is_none()) {
            let (i, block) = free.next().expect("admitted squares fit");

            block.fill(true);

            lamp.cursor = Some(u32::try_from(i).unwrap() * area(lamp.side));
        }
    }
}

/// Prepare data for a full redraw, a partial redraw,
/// or a cache hit.
fn queue_tiles(lamps: &mut [Candidate], frame: &mut Frame, has_texture: bool) -> [usize; 6] {
    let state = &mut frame.atlas_state;

    // A missing texture or previously skipped rendering
    // pass requires a complete refresh.
    let refresh = state.pending || !has_texture;

    let mut counts = [0; 6];

    state.redrawn = 0;

    for lamp in &mut *lamps {
        let cursor = lamp.cursor.expect("placed tile");

        let rect = tile(cursor, lamp.side, frame.atlas_size);

        let cache = state.lights.get_mut(&lamp.id).unwrap();

        let slot = Some((cursor, lamp.side));

        // A tile relocation or resolution change
        // invalidates its GPU contents.
        cache.dirty |= refresh || cache.slot != slot;

        cache.slot = slot;

        if cache.dirty {
            state.redrawn += 1;

            for (local, opacity) in cache.vertices() {
                let p = local_to_atlas_space(local, rect, frame.atlas_size);

                frame.atlas_vertices.push([p.x, p.y, opacity]);
            }
        }

        counts[lamp.side.ilog2() as usize - 6] += 1;

        // Every light still needs an instance,
        // including those with cached shadow maps.
        lamp.instance[9..].copy_from_slice(&rect.to_array());

        frame.points.push(lamp.instance);
    }

    // Record the end of the actual shadow geometry.
    state.split = frame.atlas_vertices.len();

    state.pending = state.redrawn > 0;

    let partial = state.redrawn < lamps.len();

    // Append zero-opacity clearing quads for
    // partial atlas updates.
    for lamp in &*lamps {
        let cache = state.lights.get_mut(&lamp.id).unwrap();

        if partial && cache.dirty {
            let rect = Vec3::from_slice(&lamp.instance[9..]);

            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let p = local_to_atlas_space(vec2(x, y), rect, frame.atlas_size);

                frame.atlas_vertices.push([p.x, p.y, 0.0]);
            }
        }

        cache.dirty = false;
    }

    counts
}
