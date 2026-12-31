use bevy::render::render_resource::TextureFormat;

/// One byte of shadow opacity per pixel.
pub(crate) const MASK: TextureFormat = TextureFormat::R8Unorm;
