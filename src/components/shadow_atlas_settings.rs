use bevy::prelude::*;

use crate::{constants::TEXELS_PER_ATLAS_AXIS, types::ShadowAtlasOverflow};

/// Optional per-camera controls for point shadow resolution.
#[derive(Component, Clone, Copy, Debug)]
pub struct ShadowAtlasSettings {
    /// Requested texture side in texels.
    ///
    /// Must be a power of two in 64..=4096.
    /// The effective size is limited by the render device.
    pub atlas_size: u16,

    /// Policy for lights that need a tile after all slots have been taken.
    pub overflow: ShadowAtlasOverflow,

    /// Minimum tile side in texels.
    /// Must be a power of two in 64..=2048.
    pub min_tile: u16,

    /// Maximum tile side, with the same constraints.
    ///
    /// Capped at the effective atlas size.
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
            atlas_size: TEXELS_PER_ATLAS_AXIS,
            overflow: ShadowAtlasOverflow::DropLight,
            min_tile: 64,
            max_tile: 1024,
            texels_per_pixel: 1.0,
            log_allocations: false,
        }
    }
}

impl ShadowAtlasSettings {
    /// Largest supported atlas side.
    /// The largest individual tile is 2048.
    pub const MAX_ATLAS_SIZE: u16 = 4096;

    /// Check the tile limits and requested resolution.
    /// The renderer falls back to the defaults for invalid settings.
    #[must_use]
    pub const fn is_valid(self) -> bool {
        self.atlas_size.is_power_of_two()
            && self.atlas_size <= Self::MAX_ATLAS_SIZE
            && self.atlas_size >= self.min_tile
            && self.min_tile >= 64
            && self.min_tile.is_power_of_two()
            && self.max_tile <= 2048
            && self.max_tile.is_power_of_two()
            && self.min_tile <= self.max_tile
            && self.texels_per_pixel.is_finite()
            && self.texels_per_pixel > 0.0
    }

    /// Requested number of minimum-sized tiles before device limits.
    ///
    /// Returns zero for invalid settings.
    #[must_use]
    pub fn capacity(self) -> usize {
        if !self.is_valid() {
            return 0;
        }

        usize::from(self.atlas_size / self.min_tile).pow(2)
    }

    /// Resolve settings against the render device's maximum supported texture dimension.
    pub(crate) fn resolved(self, max_texture_dimension: u32) -> Option<Self> {
        if max_texture_dimension < 64 {
            return None;
        }

        let mut settings = if self.is_valid() { self } else { Self::default() };

        while u32::from(settings.atlas_size) > max_texture_dimension {
            settings.atlas_size /= 2;
        }

        settings.min_tile = settings.min_tile.min(settings.atlas_size);
        settings.max_tile = settings.max_tile.min(settings.atlas_size);

        Some(settings)
    }

    pub(crate) fn desired(self, diameter_pixels: f32, previous_tile_size: Option<u16>) -> u16 {
        let requested_texels = diameter_pixels * self.texels_per_pixel;
        let mut tile_size = self.min_tile;

        // Keep the current resolution until demand crosses the boundary by ten percent.
        while tile_size < self.max_tile {
            let resize_threshold = match previous_tile_size {
                Some(previous_size) if previous_size > tile_size => 0.90,
                Some(_) => 1.10,
                None => 1.0,
            };

            if requested_texels <= f32::from(tile_size) * resize_threshold {
                break;
            }
            tile_size *= 2;
        }

        tile_size
    }
}
