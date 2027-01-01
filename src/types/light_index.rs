use bevy::prelude::*;

use crate::types::Source;

const GRID_SIDE: usize = 16;
const CELL_COUNT: usize = GRID_SIDE * GRID_SIDE;
const LIGHTS_PER_MASK: usize = u64::BITS as usize;
const MIN_RECEIVERS: usize = 32;
const MAX_QUERY_CELLS: usize = 16;

/// Find candidate lights for each receiver in the current camera view.
///
/// Each bit refers to the original position in `ReceiverBatch::lamps`.
#[derive(Default)]
pub(crate) struct LightIndex {
    /// Lower-left corner of the visible world bounds.
    view_origin: Vec2,
    /// Conversion from world coordinates to grid coordinates.
    world_to_cell: Vec2,
    /// Number of admitted lamps.
    light_count: usize,
    /// Highest admitted lamp.
    max_light_height: f32,
    /// One grid of 64-bit masks for each group of 64 lights.
    cell_masks: Vec<[u64; CELL_COUNT]>,
    /// Highest lamp affecting each grid cell.
    cell_max_heights: Vec<f32>,
}

impl LightIndex {
    /// Convert a world position into a grid cell.
    fn cell(&self, world_position: Vec2) -> (usize, usize) {
        // Saturation and clamping map positions outside the visible bounds to the nearest edge cell.
        let cell_position = ((world_position - self.view_origin) * self.world_to_cell).as_uvec2();
        (
            (cell_position.x as usize).min(GRID_SIDE - 1),
            (cell_position.y as usize).min(GRID_SIDE - 1),
        )
    }

    /// Rebuild the index from the current camera's admitted lamps.
    ///
    /// Reuse allocated storage across frames and cameras.
    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn rebuild(&mut self, lamps: &[Source], view_bounds: Rect, receiver_count: usize) {
        self.light_count = lamps.len();
        self.max_light_height = lamps
            .iter()
            .map(|lamp| lamp.position_or_direction.z)
            .fold(f32::NEG_INFINITY, f32::max);

        self.cell_masks.clear();
        self.cell_max_heights.clear();

        // A linear scan costs less than building the index for small scenes.
        if self.light_count < LIGHTS_PER_MASK || receiver_count < MIN_RECEIVERS {
            return;
        }

        self.view_origin = view_bounds.min;
        self.world_to_cell = Vec2::splat(GRID_SIDE as f32) / view_bounds.size();

        if !self.view_origin.is_finite() || !self.world_to_cell.is_finite() || self.world_to_cell.min_element() <= 0.0 {
            return;
        }

        // Each group of 64 lights shares a 16 × 16 grid of masks.
        self.cell_masks
            .resize(self.light_count.div_ceil(LIGHTS_PER_MASK), [0; CELL_COUNT]);
        self.cell_max_heights.resize(CELL_COUNT, f32::NEG_INFINITY);

        for (light_index, light) in lamps.iter().enumerate() {
            let light_centre = light.position_or_direction.xy();
            let (min_column, min_row) = self.cell(light_centre - light.radius);
            let (max_column, max_row) = self.cell(light_centre + light.radius);

            let light_bit = 1_u64 << (light_index % LIGHTS_PER_MASK);
            let group_masks = &mut self.cell_masks[light_index / LIGHTS_PER_MASK];

            for row in min_row..=max_row {
                for column in min_column..=max_column {
                    let cell_index = row * GRID_SIDE + column;
                    group_masks[cell_index] |= light_bit;
                    self.cell_max_heights[cell_index] = self.cell_max_heights[cell_index].max(light.position_or_direction.z);
                }
            }
        }
    }

    /// Yield candidate indices in the original lamp order, each at most once.
    ///
    /// The caller still tests the exact radius and individual light height.
    pub(crate) fn visit(&self, receiver_bounds: Rect, min_light_height: f32, mut visit: impl FnMut(usize)) {
        // Skip receivers above every light in the view.
        if self.light_count == 0 || self.max_light_height < min_light_height {
            return;
        }

        // Small scenes and invalid view bounds bypass the index.
        if self.cell_masks.is_empty() {
            (0..self.light_count).for_each(visit);
            return;
        }

        let (min_column, min_row) = self.cell(receiver_bounds.min);
        let (max_column, max_row) = self.cell(receiver_bounds.max);

        // Very large receivers can be cheaper to resolve using a linear scan.
        if (max_column - min_column + 1) * (max_row - min_row + 1) > MAX_QUERY_CELLS {
            (0..self.light_count).for_each(visit);
            return;
        }

        let first_cell = min_row * GRID_SIDE + min_column;
        let single_cell = min_column == max_column && min_row == max_row;

        // Reject a top face when all lights in the overlapping cells are below it.
        if min_light_height > f32::NEG_INFINITY
            && (min_row..=max_row).all(|row| {
                (min_column..=max_column).all(|column| self.cell_max_heights[row * GRID_SIDE + column] < min_light_height)
            })
        {
            return;
        }

        for (group_index, group_masks) in self.cell_masks.iter().enumerate() {
            let mut candidate_mask = if single_cell {
                group_masks[first_cell]
            } else {
                let mut combined_mask = 0;
                for row in min_row..=max_row {
                    for column in min_column..=max_column {
                        combined_mask |= group_masks[row * GRID_SIDE + column];
                    }
                }
                combined_mask
            };

            // Drain the least significant set bit first, preserving the original addition order.
            while candidate_mask != 0 {
                visit(group_index * LIGHTS_PER_MASK + candidate_mask.trailing_zeros() as usize);
                candidate_mask &= candidate_mask - 1;
            }
        }
    }
}
