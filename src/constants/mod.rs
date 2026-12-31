#[cfg(feature = "render")]
mod mask;
#[cfg(feature = "render")]
mod point_map;
#[cfg(feature = "render")]
mod texels_per_atlas_axis;

#[cfg(feature = "render")]
pub(crate) use mask::MASK;
#[cfg(feature = "render")]
pub(crate) use point_map::POINT_MAP;
#[cfg(feature = "render")]
pub(crate) use texels_per_atlas_axis::TEXELS_PER_ATLAS_AXIS;
