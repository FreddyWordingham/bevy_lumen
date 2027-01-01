/// How to handle a ground light that needs a tile
/// when the atlas is full.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShadowAtlasOverflow {
    /// Omit this light from both ground and sprite lighting.
    #[default]
    DropLight,
    /// Keep this light without shadows.
    /// It can shine through walls.
    DisableShadows,
}
