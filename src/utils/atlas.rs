use std::cmp::Reverse;

use bevy::{math::Affine2, prelude::*};

use crate::{
    components::ShadowAtlasSettings,
    types::{AtlasState, Candidate, Frame},
};

/// Largest projected diameter in physical pixels for a unit-radius light.
pub(crate) fn unit_diameter(world_to_clip: Affine2, target_size: UVec2) -> f32 {
    let projected_horizontal = world_to_clip.matrix2.x_axis * target_size.as_vec2();
    let projected_vertical = world_to_clip.matrix2.y_axis * target_size.as_vec2();
    f32::midpoint(
        (projected_horizontal + projected_vertical.perp()).length(),
        (projected_horizontal - projected_vertical.perp()).length(),
    )
}

const fn area(tile_size: u16) -> u32 {
    (tile_size as u32).pow(2)
}

/// Map an aligned area offset to a square in Morton order.
pub(crate) fn tile(texel_offset: u32, tile_size: u16, atlas_size: u16) -> Vec3 {
    debug_assert_eq!(texel_offset % area(tile_size), 0);
    debug_assert!(texel_offset + area(tile_size) <= area(atlas_size));

    let (mut tile_x, mut tile_y, mut quadrant_size) = (0, 0, atlas_size);

    while quadrant_size > tile_size {
        quadrant_size /= 2;
        let quadrant = (texel_offset / area(quadrant_size)) % 4;

        if quadrant & 1 != 0 {
            tile_x += quadrant_size;
        }
        if quadrant & 2 != 0 {
            tile_y += quadrant_size;
        }
    }

    vec3(f32::from(tile_x), f32::from(tile_y), f32::from(tile_size))
}

/// Convert local coordinates to the atlas's clip space.
pub(crate) fn local_to_atlas_space(light_local_position: Vec2, atlas_tile: Vec3, atlas_size: u16) -> Vec2 {
    let tile_uv = (light_local_position * vec2(0.5, -0.5) + Vec2::splat(0.5)).clamp(Vec2::ZERO, Vec2::ONE);
    let atlas_pixel = atlas_tile.xy() + tile_uv * atlas_tile.z;
    atlas_pixel / f32::from(atlas_size) * vec2(2.0, -2.0) + vec2(-1.0, 1.0)
}

/// Allocate tiles in priority order, starting each light at the minimum resolution.
pub(crate) fn allocate(
    candidates: &mut [Candidate],
    frame: &mut Frame,
    atlas_settings: ShadowAtlasSettings,
    dropped_lights: usize,
) {
    let atlas_state = &mut frame.atlas_state;
    atlas_state.requested_sizes.clear();
    let mut free_texels = area(atlas_settings.atlas_size);

    // Reserve minimum tiles and retain requested resolutions.
    for lamp in &*candidates {
        atlas_state.requested_sizes.insert(lamp.light_entity, lamp.requested_size);
        free_texels -= area(lamp.tile_size);
    }

    // Doubling a tile's side costs three more tiles of its current size.
    // Offer each light an upgrade before advancing to the next size.
    let mut tier_size = atlas_settings.min_tile;
    while tier_size < atlas_settings.max_tile && free_texels >= 3 * area(tier_size) {
        for lamp in &mut *candidates {
            if lamp.tile_size == tier_size && lamp.requested_size > tier_size {
                lamp.tile_size *= 2;
                free_texels -= 3 * area(tier_size);
                if free_texels < 3 * area(tier_size) {
                    break;
                }
            }
        }
        tier_size *= 2;
    }

    // Release old shadow data before placing this frame's tiles.
    atlas_state
        .shadow_cache
        .retain(|light_entity, _| atlas_state.requested_sizes.contains_key(light_entity));
    place(candidates, atlas_state, atlas_settings.atlas_size);
    let tiles_by_size = queue_tiles(candidates, frame, frame.atlas_texture.is_some());

    let atlas_state = &mut frame.atlas_state;
    let stats = &mut frame.stats;
    stats.atlas_size = atlas_settings.atlas_size;
    stats.atlas_capacity = atlas_settings.capacity();
    stats.visible_lights = frame.light_instances.len() + dropped_lights;
    stats.shadowed_lights = candidates.len();
    stats.dropped_lights = dropped_lights;
    stats.shadow_projections = atlas_state.projection_count;
    stats.atlas_tiles_redrawn = atlas_state.redraw_count;
    stats.atlas_tiles_reused = candidates.len() - atlas_state.redraw_count;
    stats.atlas_tiles_by_size = tiles_by_size;
    stats.atlas_triangles = atlas_state.shadow_vertex_count / 3;

    let allocation_report = atlas_settings.log_allocations.then_some((
        tiles_by_size,
        dropped_lights,
        stats.fallback_lights,
        atlas_state.projection_count,
        atlas_state.redraw_count,
    ));

    if allocation_report.is_some() && allocation_report != atlas_state.last_report {
        info!(
            "Atlas {} [64, 128, 256, 512, 1024, 2048] = {tiles_by_size:?}, dropped {dropped_lights}, \
             fallback {}, projected {}, redraw {}, reused {}",
            stats.atlas_size,
            stats.fallback_lights,
            atlas_state.projection_count,
            atlas_state.redraw_count,
            stats.atlas_tiles_reused,
        );
    }
    atlas_state.last_report = allocation_report;
}

/// Keep existing tile locations wherever the new sizes allow it.
fn place(candidates: &mut [Candidate], atlas_state: &AtlasState, atlas_size: u16) {
    // Each flag represents a 64 by 64 square in the same Morton order as `tile()`.
    const TEXELS_PER_SLOT: usize = 64 * 64;
    let mut slot_flags = [false; area(ShadowAtlasSettings::MAX_ATLAS_SIZE) as usize / TEXELS_PER_SLOT];
    let occupied_slots = &mut slot_flags[..area(atlas_size) as usize / TEXELS_PER_SLOT];

    // Placing large tiles first keeps the remaining space usable by smaller ones.
    candidates.sort_unstable_by_key(|lamp| (Reverse(lamp.tile_size), lamp.light_entity));
    for size_group in candidates.chunk_by_mut(|left, right| left.tile_size == right.tile_size) {
        let slots_per_tile = area(size_group[0].tile_size) as usize / TEXELS_PER_SLOT;

        // Retain compatible previous allocations.
        for lamp in &mut *size_group {
            lamp.tile_offset = None;

            if let Some((previous_offset, previous_size)) = atlas_state.shadow_cache[&lamp.light_entity].slot
                && previous_size == lamp.tile_size
            {
                let first_slot = previous_offset as usize / TEXELS_PER_SLOT;
                let Some(tile_slots) = occupied_slots.get_mut(first_slot..first_slot + slots_per_tile) else {
                    continue;
                };

                if !tile_slots.contains(&true) {
                    tile_slots.fill(true);
                    lamp.tile_offset = Some(previous_offset);
                }
            }
        }

        // Assign the remaining lights to free regions aligned to this tile size.
        let mut free_tiles = occupied_slots
            .chunks_exact_mut(slots_per_tile)
            .enumerate()
            .filter(|(_, tile_slots)| !tile_slots.contains(&true));

        for lamp in size_group.iter_mut().filter(|lamp| lamp.tile_offset.is_none()) {
            let (tile_index, tile_slots) = free_tiles.next().expect("admitted squares fit");
            tile_slots.fill(true);
            lamp.tile_offset = Some(u32::try_from(tile_index).unwrap() * area(lamp.tile_size));
        }
    }
}

/// Prepare data for a full redraw, a partial redraw, or a cache hit.
fn queue_tiles(candidates: &mut [Candidate], frame: &mut Frame, has_texture: bool) -> [usize; 6] {
    let atlas_state = &mut frame.atlas_state;
    // A missing texture or previously skipped rendering pass requires a complete refresh.
    let redraw_all = atlas_state.redraw_pending || !has_texture;
    let mut tiles_by_size = [0; 6];
    atlas_state.redraw_count = 0;

    for lamp in &mut *candidates {
        let tile_offset = lamp.tile_offset.expect("placed tile");
        let atlas_tile = tile(tile_offset, lamp.tile_size, frame.atlas_size);
        let cached_shadow = atlas_state.shadow_cache.get_mut(&lamp.light_entity).unwrap();
        let tile_assignment = Some((tile_offset, lamp.tile_size));

        // A tile relocation or resolution change invalidates its GPU contents.
        cached_shadow.dirty |= redraw_all || cached_shadow.slot != tile_assignment;
        cached_shadow.slot = tile_assignment;

        if cached_shadow.dirty {
            atlas_state.redraw_count += 1;
            for (light_local_position, opacity) in cached_shadow.vertices() {
                let atlas_position = local_to_atlas_space(light_local_position, atlas_tile, frame.atlas_size);
                frame.atlas_vertices.push([atlas_position.x, atlas_position.y, opacity]);
            }
        }

        tiles_by_size[lamp.tile_size.ilog2() as usize - 6] += 1;

        // Cache hits still need a light instance pointing at the existing tile.
        lamp.instance[9..].copy_from_slice(&atlas_tile.to_array());
        frame.light_instances.push(lamp.instance);
    }

    // The draw pass clears dirty tiles before drawing the new shadow geometry.
    atlas_state.shadow_vertex_count = frame.atlas_vertices.len();
    atlas_state.redraw_pending = atlas_state.redraw_count > 0;
    let partial_redraw = atlas_state.redraw_count < candidates.len();

    // Full redraws clear the texture in one operation and need no clearing quads.
    for lamp in &*candidates {
        let cached_shadow = atlas_state.shadow_cache.get_mut(&lamp.light_entity).unwrap();

        if partial_redraw && cached_shadow.dirty {
            let atlas_tile = Vec3::from_slice(&lamp.instance[9..]);
            for (corner_x, corner_y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let atlas_position = local_to_atlas_space(vec2(corner_x, corner_y), atlas_tile, frame.atlas_size);
                frame.atlas_vertices.push([atlas_position.x, atlas_position.y, 0.0]);
            }
        }

        cached_shadow.dirty = false;
    }

    tiles_by_size
}
