/// Signed solar height, path position and ambient blend all come from one phase.
pub(crate) struct CycleSample {
    pub(crate) normalised_height: f32,
    pub(crate) path_position: f32,
    pub(crate) daylight_blend: f32,
}
