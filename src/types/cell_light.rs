/// The committed illumination and exposure of one grid cell.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CellLight {
    /// Natural illumination from the sky or indoor ambient light.
    pub daylight: f32,
    /// Combined contribution of visible point lights.
    pub artificial: f32,
    /// Whether the cell is covered by a roof.
    pub roofed: bool,
    /// Whether the cell has an unobstructed view towards the sun.
    pub sky_visible: bool,
}

impl CellLight {
    /// Total gameplay illumination.
    /// Values may exceed one when multiple lights overlap.
    #[must_use]
    pub fn total(self) -> f32 {
        self.daylight + self.artificial
    }
}
