use bevy::prelude::*;

use crate::settings::{AmbientLightSettings, DayCycleSettings, DirectionalLightSettings, PointLightSettings};

/// Configuration shared by the clock, outdoor and indoor fill, and light sources.
///
/// Insert this resource before adding [`LumenPlugin`](crate::LumenPlugin) to customise the initial sample.
/// After changing settings, call [`Lighting::set_time`](crate::Lighting::set_time) again with the current time.
/// The game owns the clock.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct LightingSettings {
    /// Sunrise, sunset and ambient transitions.
    pub day_cycle: DayCycleSettings,
    /// Solar path, colour and intensity.
    pub directional_light: DirectionalLightSettings,
    /// Linear ambient colours.
    pub ambient_light: AmbientLightSettings,
    /// Global point light intensity multipliers.
    pub point_light: PointLightSettings,
}

impl LightingSettings {
    /// Check all settings before accepting a user-supplied profile.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.day_cycle.is_valid()
            && self.directional_light.is_valid()
            && self.ambient_light.is_valid()
            && self.point_light.is_valid()
    }

    /// Fraction of the cycle in direct daylight, excluding twilight.
    #[must_use]
    pub fn daylight_fraction(&self) -> f32 {
        self.day_cycle.daylight_fraction()
    }
}
