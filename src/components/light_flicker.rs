use bevy::prelude::*;

/// Vary the rendered brightness of a [`crate::PointLight`] or [`crate::Emissive`] on this entity.
///
/// Both components use the same multiplier when present together.
/// The effect follows Bevy's virtual time and leaves gameplay illumination unchanged.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct LightFlicker {
    /// Maximum fractional change from the base intensity, clamped to 0.0 through 1.0.
    pub amplitude: f32,

    /// Number of new brightness targets per second in the faster layer.
    pub frequency_hz: f32,

    /// Share a seed to synchronise separate entities.
    /// By default each entity uses its own index.
    pub seed: Option<u32>,
}

impl Default for LightFlicker {
    fn default() -> Self {
        Self {
            amplitude: 0.25,
            frequency_hz: 10.0,
            seed: None,
        }
    }
}

impl LightFlicker {
    /// Sample the intensity multiplier at an absolute time in seconds.
    /// Invalid inputs or a disabled effect return 1.0.
    #[must_use]
    pub fn multiplier(&self, entity: Entity, elapsed_seconds: f64) -> f32 {
        if !self.amplitude.is_finite()
            || self.amplitude <= 0.0
            || !self.frequency_hz.is_finite()
            || self.frequency_hz <= 0.0
            || !elapsed_seconds.is_finite()
            || elapsed_seconds < 0.0
        {
            return 1.0;
        }

        let position = elapsed_seconds * f64::from(self.frequency_hz);

        if !position.is_finite() {
            return 1.0;
        }

        let seed = self.seed.unwrap_or_else(|| entity.index_u32());

        let slow = smooth_noise(position * 0.37, seed);
        let fast = smooth_noise(position, seed ^ 0xA511_E9B3);

        let variation = slow.mul_add(0.65, fast * 0.35);

        self.amplitude.min(1.0).mul_add(variation, 1.0)
    }
}

/// Interpolate between two adjacent targets with zero slope at both ends.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn smooth_noise(position: f64, seed: u32) -> f32 {
    let index = position.floor() as u64;
    let fraction = position.fract() as f32;

    let weight = fraction * fraction * fraction.mul_add(-2.0, 3.0);

    let start = target(index, seed);
    let end = target(index.wrapping_add(1), seed);

    (end - start).mul_add(weight, start)
}

/// Mix the sample index and seed with `SplitMix64` to avoid mutable random state.
fn target(index: u64, seed: u32) -> f32 {
    let mut value = (index ^ (u64::from(seed) << 32)).wrapping_add(0x9E37_79B9_7F4A_7C15);

    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);

    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);

    value ^= value >> 31;

    // Keep the result strictly inside (-1, 1) so a dim frame never switches the light off.
    let sample = (value >> 48) as u16;

    (f32::from(sample) - 32_767.5) / 32_768.0
}
