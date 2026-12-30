use bevy::prelude::*;

/// Ambient light in linear RGB, including strength.
/// Values above one are allowed.
#[derive(Clone, Copy, Debug)]
pub struct AmbientLightSettings {
    /// Outdoor fill in daylight, including areas in shadow.
    pub day_outdoor: Vec3,
    /// Outdoor fill at night.
    pub night_outdoor: Vec3,
    /// Fill under a roof in daylight.
    pub day_indoor: Vec3,
    /// Fill under a roof at night.
    pub night_indoor: Vec3,
}

impl Default for AmbientLightSettings {
    fn default() -> Self {
        Self {
            day_outdoor: Vec3::new(0.40, 0.48, 0.59),
            night_outdoor: Vec3::new(0.065, 0.104, 0.215),
            day_indoor: Vec3::new(0.30, 0.30, 0.34),
            night_indoor: Vec3::new(0.058, 0.066, 0.105),
        }
    }
}

impl AmbientLightSettings {
    /// All colour channels must be finite and non-negative.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        [self.day_outdoor, self.night_outdoor, self.day_indoor, self.night_indoor]
            .into_iter()
            .all(|color| color.is_finite() && color.min_element() >= 0.0)
    }
}
