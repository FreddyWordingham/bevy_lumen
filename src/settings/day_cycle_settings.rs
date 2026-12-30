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
    /// Zero keeps night lighting until sunrise.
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
        let span = self.sunset - self.sunrise;
        if span < 0.0 { 1.0 + span } else { span }
    }

    pub(crate) fn sample(&self, time: f32) -> CycleSample {
        let day = self.daylight_fraction();
        if day <= 0.0 || day >= 1.0 {
            return CycleSample {
                height: if day <= 0.0 { -1.0 } else { 1.0 },
                position: 0.0,
                daylight: day,
            };
        }

        // Wrap first so a large cycle count cannot swallow the sunrise offset.
        let time = if time.is_finite() { time.rem_euclid(1.0) } else { 0.5 };
        let elapsed = (time - self.sunrise).rem_euclid(1.0);
        let night = 1.0 - day;
        let daytime = elapsed < day;
        // Centre each half-orbit on its midpoint.
        // The light reaches the exact configured noon azimuth even with a steep azimuth curve.
        let (progress, sign) = if daytime {
            (elapsed / day, 1.0)
        } else {
            ((elapsed - day) / night, -1.0)
        };
        let (offset, altitude) = ((progress - 0.5) * PI).sin_cos();
        let position = sign * offset;
        let height = sign * altitude.max(0.0);

        // Convert each duration to the corresponding height on its own arc.
        // Limiting both to half an arc prevents overlaps on very short days or nights.
        let low = (PI * (self.twilight / night).min(0.5)).sin();
        let high = (PI * (self.daylight_fade / day).min(0.5)).sin();
        let daylight = if low + high > 0.0 {
            smooth((height + low) / (low + high))
        } else if daytime {
            1.0
        } else {
            0.0
        };

        CycleSample {
            height,
            position,
            daylight,
        }
    }
}
