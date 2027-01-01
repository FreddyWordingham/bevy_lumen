/// Global intensity multipliers.
/// Set both to one for constant point light intensity.
#[derive(Clone, Copy, Debug)]
pub struct PointLightSettings {
    /// Multiplier in full daylight.
    pub day_scale: f32,
    /// Multiplier at night.
    pub night_scale: f32,
}

impl Default for PointLightSettings {
    fn default() -> Self {
        Self {
            day_scale: 0.43,
            night_scale: 1.0,
        }
    }
}

impl PointLightSettings {
    /// Both multipliers must be finite and non-negative.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.day_scale.is_finite() && self.day_scale >= 0.0 && self.night_scale.is_finite() && self.night_scale >= 0.0
    }
}
