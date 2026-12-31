use bevy::render::render_resource::TextureFormat;

/// Linear RGB can exceed 1.0 when lights overlap.
pub(crate) const POINT_MAP: TextureFormat = TextureFormat::Rgba16Float;
