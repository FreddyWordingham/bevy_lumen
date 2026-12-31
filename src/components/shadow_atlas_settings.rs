use bevy::prelude::*;

use crate::constants::TEXELS_PER_ATLAS_AXIS;

/// Optional per-camera controls for point shadow resolution.
#[derive(Component, Clone, Copy, Debug)]
pub struct ShadowAtlasSettings {
    /// Minimum tile side in texels.
    /// Must be a power of two in 64..=2048.
    pub min_tile: u16,

    /// Maximum tile side, with the same constraints.
    /// Equal limits force fixed resolution.
    pub max_tile: u16,

    /// Desired shadow texels per physical screen pixel.
    /// Must be finite and positive.
    pub texels_per_pixel: f32,

    /// Report changes to the allocation histogram in the log.
    pub log_allocations: bool,
}

impl Default for ShadowAtlasSettings {
    fn default() -> Self {
        Self {
            min_tile: 64,
            max_tile: 1024,
            texels_per_pixel: 1.0,
            log_allocations: false,
        }
    }
}

impl ShadowAtlasSettings {
    /// Invalid settings fall back to the defaults for this camera.
    #[must_use]
    pub const fn is_valid(self) -> bool {
        self.min_tile >= 64
            && self.min_tile.is_power_of_two()
            && self.max_tile <= TEXELS_PER_ATLAS_AXIS
            && self.max_tile.is_power_of_two()
            && self.min_tile <= self.max_tile
            && self.texels_per_pixel.is_finite()
            && self.texels_per_pixel > 0.0
    }

    pub(crate) fn capacity(self) -> usize {
        usize::from(TEXELS_PER_ATLAS_AXIS / self.min_tile).pow(2)
    }

    pub(crate) fn desired(self, diameter: f32, previous: Option<u16>) -> u16 {
        let demand = diameter * self.texels_per_pixel;

        let mut side = self.min_tile;

        while side < self.max_tile {
            let threshold = match previous {
                Some(old) if old > side => 0.90,
                Some(_) => 1.10,
                None => 1.0,
            };

            if demand <= f32::from(side) * threshold {
                break;
            }

            side *= 2;
        }

        side
    }
}
