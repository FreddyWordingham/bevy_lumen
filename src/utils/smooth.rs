pub(crate) fn smooth(value: f32) -> f32 {
    let clamped = value.clamp(0.0, 1.0);
    clamped * clamped * clamped.mul_add(-2.0, 3.0)
}
