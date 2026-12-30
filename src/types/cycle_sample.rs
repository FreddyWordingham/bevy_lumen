/// Signed solar height, path position and ambient blend all come from one phase.
pub(crate) struct CycleSample {
    pub(crate) height: f32,
    pub(crate) position: f32,
    pub(crate) daylight: f32,
}
