#[cfg(feature = "render")]
mod atlas;
#[cfg(feature = "render")]
mod mask;
#[cfg(feature = "render")]
mod point_map;

#[cfg(feature = "render")]
pub(crate) use atlas::{MAX_OCCUPIED_SHADOWS_TILES, TEXELS_PER_ATLAS_AXIS, TEXELS_PER_TILE_AXIS, TILES_PER_ATLAS_AXIS};
#[cfg(feature = "render")]
pub(crate) use mask::MASK;
#[cfg(feature = "render")]
pub(crate) use point_map::POINT_MAP;
