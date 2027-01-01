use bevy::prelude::*;

use crate::types::Source;

const SIDE: usize = 16;
const CELLS: usize = SIDE * SIDE;
const WORD: usize = u64::BITS as usize;
const MIN_RECEIVERS: usize = 32;
const MAX_QUERY_CELLS: usize = 16;

/// Temporary broad phase over one camera's admitted
/// point lights.
///
/// Each bit refers to the original position in
/// `ReceiverBatch::lamps`.
#[derive(Default)]
pub(crate) struct LightIndex {
    /// Lower-left corner of the visible world bounds.
    origin: Vec2,
    /// Conversion from world coordinates to grid coordinates.
    scale: Vec2,
    /// Number of admitted lamps.
    count: usize,
    /// Highest admitted lamp.
    highest: f32,
    /// One grid of 64-bit masks for each group of 64 lights.
    masks: Vec<[u64; CELLS]>,
    /// Highest lamp affecting each grid cell.
    tops: Vec<f32>,
}

impl LightIndex {
    /// Convert a world position into a grid cell.
    fn cell(&self, p: Vec2) -> (usize, usize) {
        // Saturation and clamping map positions outside the visible bounds to the nearest edge cell.
        let q = ((p - self.origin) * self.scale).as_uvec2();
        ((q.x as usize).min(SIDE - 1), (q.y as usize).min(SIDE - 1))
    }

    /// Rebuild the index from the current camera's admitted lamps.
    ///
    /// Reuse allocated storage across frames and cameras.
    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn rebuild(&mut self, lamps: &[Source], view: Rect, receivers: usize) {
        self.count = lamps.len();

        self.highest = lamps.iter().map(|s| s.xyz.z).fold(f32::NEG_INFINITY, f32::max);

        self.masks.clear();
        self.tops.clear();

        // Small scenes can use the original linear scan.
        if self.count < WORD || receivers < MIN_RECEIVERS {
            return;
        }

        self.origin = view.min;

        self.scale = Vec2::splat(SIDE as f32) / view.size();

        if !self.origin.is_finite() || !self.scale.is_finite() || self.scale.min_element() <= 0.0 {
            return;
        }

        // One 16 × 16 plane of masks per group of 64 lights.
        self.masks.resize(self.count.div_ceil(WORD), [0; CELLS]);

        self.tops.resize(CELLS, f32::NEG_INFINITY);

        for (i, light) in lamps.iter().enumerate() {
            let p = light.xyz.xy();

            let (x0, y0) = self.cell(p - light.radius);

            let (x1, y1) = self.cell(p + light.radius);

            let bit = 1_u64 << (i % WORD);

            let cells = &mut self.masks[i / WORD];

            for y in y0..=y1 {
                for x in x0..=x1 {
                    let cell = y * SIDE + x;

                    cells[cell] |= bit;

                    self.tops[cell] = self.tops[cell].max(light.xyz.z);
                }
            }
        }
    }

    /// Yield candidate indices in the original lamp order, each at most once.
    ///
    /// The caller still tests the exact radius and individual light height.
    pub(crate) fn visit(&self, area: Rect, min_z: f32, mut visit: impl FnMut(usize)) {
        // Global height rejection.
        if self.count == 0 || self.highest < min_z {
            return;
        }

        // Small scene or invalid view bounds.
        if self.masks.is_empty() {
            (0..self.count).for_each(visit);

            return;
        }

        let (x0, y0) = self.cell(area.min);
        let (x1, y1) = self.cell(area.max);

        // Very large receivers can be cheaper to resolve using a linear scan.
        if (x1 - x0 + 1) * (y1 - y0 + 1) > MAX_QUERY_CELLS {
            (0..self.count).for_each(visit);

            return;
        }

        let first = y0 * SIDE + x0;
        let single = x0 == x1 && y0 == y1;

        // Local height rejection.
        if min_z > f32::NEG_INFINITY && (y0..=y1).all(|y| (x0..=x1).all(|x| self.tops[y * SIDE + x] < min_z)) {
            return;
        }

        for (word, cells) in self.masks.iter().enumerate() {
            let mut bits = if single {
                cells[first]
            } else {
                let mut union = 0;

                for y in y0..=y1 {
                    for x in x0..=x1 {
                        union |= cells[y * SIDE + x];
                    }
                }

                union
            };

            // Drain the least significant set bit first, preserving the original addition order.
            while bits != 0 {
                visit(word * WORD + bits.trailing_zeros() as usize);
                bits &= bits - 1;
            }
        }
    }
}
