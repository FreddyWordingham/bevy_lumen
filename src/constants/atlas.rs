/// Width and height of an individual shadow tile in texels.
pub(crate) const TEXELS_PER_TILE_AXIS: u16 = 128;

/// Number of tiles along either axis.
pub(crate) const TILES_PER_ATLAS_AXIS: u16 = 20;

/// Width and height of the complete shadow atlas.
pub(crate) const TEXELS_PER_ATLAS_AXIS: u16 = TEXELS_PER_TILE_AXIS * TILES_PER_ATLAS_AXIS;

/// Maximum number of occupied shadow tiles.
pub(crate) const MAX_OCCUPIED_SHADOWS_TILES: u16 = TILES_PER_ATLAS_AXIS.pow(2);
