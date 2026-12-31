use bevy::render::render_resource::TextureFormat;

/// RGB accumulates linear point lighting.
/// Alpha holds the greatest roof coverage.
pub(crate) const POINT_MAP: TextureFormat = TextureFormat::Rgba16Float;
