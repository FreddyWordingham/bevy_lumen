pub(crate) fn smooth(value: f32) -> f32 {
    let x = value.clamp(0.0, 1.0);
    x * x * x.mul_add(-2.0, 3.0)
}
