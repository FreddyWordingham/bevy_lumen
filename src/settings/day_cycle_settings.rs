use std::f32::consts::{PI, TAU};

use crate::{types::CycleSample, utils::smooth};

/// Times and durations are fractions of one full cycle.
///
/// A sunset earlier than sunrise wraps across the cycle boundary.
/// Equal times give permanent night.
/// Sunrise 0 and sunset 1 give permanent midday.
#[derive(Clone, Copy, Debug)]
pub struct DayCycleSettings {
    /// Start of daylight in [0, 1).
    pub sunrise: f32,
    /// End of daylight in [0, 1].
    pub sunset: f32,
    /// Ambient transition before sunrise and after sunset, on each side.
    /// Zero keeps the night lighting until sunrise.
    /// Capped at half the available night.
    pub twilight: f32,
    /// Ambient transition after sunrise and before sunset, on each side.
    /// Capped at half the available day.
    /// Set both durations to zero for a hard switch.
    pub daylight_fade: f32,
}

impl Default for DayCycleSettings {
    fn default() -> Self {
        Self {
            sunrise: 0.25,
            sunset: 0.75,
            // Convert the original ambient thresholds into fractions of a full cycle.
            twilight: 0.26_f32.asin() / TAU,
            daylight_fade: 0.54_f32.asin() / TAU,
        }
    }
}

impl DayCycleSettings {
    /// Times must lie within the cycle and transition lengths within [0, 0.5].
    #[must_use]
    pub fn is_valid(&self) -> bool {
        (0.0..1.0).contains(&self.sunrise)
            && (0.0..=1.0).contains(&self.sunset)
            && (0.0..=0.5).contains(&self.twilight)
            && (0.0..=0.5).contains(&self.daylight_fade)
    }

    /// Fraction of the cycle from sunrise to sunset, crossing zero when needed.
    #[must_use]
    pub fn daylight_fraction(&self) -> f32 {
        let daylight_span = self.sunset - self.sunrise;
        if daylight_span < 0.0 {
            1.0 + daylight_span
        } else {
            daylight_span
        }
    }

    pub(crate) fn sample(&self, time: f32) -> CycleSample {
        let day_length = self.daylight_fraction();

        if day_length <= 0.0 || day_length >= 1.0 {
            return CycleSample {
                normalised_height: if day_length <= 0.0 { -1.0 } else { 1.0 },
                path_position: 0.0,
                daylight_blend: day_length,
            };
        }

        // Wrap first so a large cycle count cannot swallow the sunrise offset.
        let time = if time.is_finite() { time.rem_euclid(1.0) } else { 0.5 };
        let time_since_sunrise = (time - self.sunrise).rem_euclid(1.0);
        let night_length = 1.0 - day_length;
        let is_daytime = time_since_sunrise < day_length;

        // Centre each half-orbit on its midpoint.
        // The light reaches the exact configured noon azimuth even with a steep azimuth curve.
        let (arc_progress, arc_sign) = if is_daytime {
            (time_since_sunrise / day_length, 1.0)
        } else {
            ((time_since_sunrise - day_length) / night_length, -1.0)
        };

        let (horizontal_offset, vertical_offset) = ((arc_progress - 0.5) * PI).sin_cos();
        let path_position = arc_sign * horizontal_offset;
        let normalised_height = arc_sign * vertical_offset.max(0.0);

        // Convert each duration to the corresponding height on its own arc.
        // Limiting both to half an arc prevents overlaps on very short days or nights.
        let twilight_depth = (PI * (self.twilight / night_length).min(0.5)).sin();
        let fade_height = (PI * (self.daylight_fade / day_length).min(0.5)).sin();

        let daylight_blend = if twilight_depth + fade_height > 0.0 {
            smooth((normalised_height + twilight_depth) / (twilight_depth + fade_height))
        } else if is_daytime {
            1.0
        } else {
            0.0
        };

        CycleSample {
            normalised_height,
            path_position,
            daylight_blend,
        }
    }
}
