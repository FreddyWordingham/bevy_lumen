use bevy::prelude::*;

/// Relative luminance coefficients for linear sRGB.
const LUMINANCE_WEIGHTS: Vec3 = Vec3::new(0.2126, 0.7152, 0.0722);

/// Calculate the relative luminance of a linear RGB colour.
///
/// Values may exceed one when light intensity exceeds
/// the reference white level.
#[must_use]
pub(crate) fn luminance(rgb: Vec3) -> f32 {
    rgb.dot(LUMINANCE_WEIGHTS)
}
