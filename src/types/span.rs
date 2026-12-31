use bevy::prelude::*;

use crate::constants::CELL;

/// Inclusive rectangular range of spatial cells.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Span {
    pub(super) lo: IVec2,
    pub(super) hi: IVec2,
}

impl Span {
    pub(super) fn new(area: Rect) -> Self {
        Self {
            lo: (area.min / CELL).floor().as_ivec2(),
            hi: (area.max / CELL).floor().as_ivec2(),
        }
    }

    /// Bound enumeration even for very large transforms.
    pub(super) fn large(self) -> bool {
        let width = i64::from(self.hi.x) - i64::from(self.lo.x) + 1;

        let height = i64::from(self.hi.y) - i64::from(self.lo.y) + 1;

        width > 4096 / height
    }

    pub(super) fn cells(self) -> impl Iterator<Item = IVec2> {
        (self.lo.y..=self.hi.y).flat_map(move |y| (self.lo.x..=self.hi.x).map(move |x| ivec2(x, y)))
    }
}
