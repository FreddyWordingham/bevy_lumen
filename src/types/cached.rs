use bevy::prelude::*;

use crate::types::Span;

/// Geometry with its world bounds and occupied bins.
pub(crate) struct Cached<T> {
    pub(crate) fp: T,
    pub(crate) bounds: Rect,
    pub(crate) span: Span,
}
