use bevy::prelude::*;

use crate::types::Span;

/// Each entry stores geometry with its world bounds and occupied cells.
pub(crate) struct Cached<Geometry> {
    pub(crate) geometry: Geometry,
    pub(crate) bounds: Rect,
    pub(crate) span: Span,
}
