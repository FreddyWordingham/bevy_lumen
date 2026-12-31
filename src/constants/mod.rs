#[cfg(feature = "render")]
mod mask;
#[cfg(feature = "render")]
mod point_map;

#[cfg(feature = "render")]
pub(crate) use mask::MASK;
#[cfg(feature = "render")]
pub(crate) use point_map::POINT_MAP;
