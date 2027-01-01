use bevy::prelude::*;

use crate::constants::CELL;

/// A span includes both extreme cells of a rectangle.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Span {
    pub(super) min_cell: IVec2,
    pub(super) max_cell: IVec2,
}

impl Span {
    pub(super) fn new(bounds: Rect) -> Self {
        Self {
            min_cell: (bounds.min / CELL).floor().as_ivec2(),
            max_cell: (bounds.max / CELL).floor().as_ivec2(),
        }
    }

    /// Check whether a span exceeds 4096 cells without overflowing the product.
    pub(super) fn large(self) -> bool {
        let width = i64::from(self.max_cell.x) - i64::from(self.min_cell.x) + 1;
        let height = i64::from(self.max_cell.y) - i64::from(self.min_cell.y) + 1;
        width > 4096 / height
    }

    pub(super) fn cells(self) -> impl Iterator<Item = IVec2> {
        (self.min_cell.y..=self.max_cell.y)
            .flat_map(move |row| (self.min_cell.x..=self.max_cell.x).map(move |column| ivec2(column, row)))
    }
}
