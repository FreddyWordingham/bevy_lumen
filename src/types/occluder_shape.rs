use bevy::prelude::*;

/// Local XY geometry in metres.
///
/// Rectangle and ellipse sizes are full extents.
/// Circles use a radius.
#[derive(Clone, Debug)]
pub enum OccluderShape {
    /// A rectangle centred on the local origin.
    Rect(Vec2),
    /// A circle centred on the local origin.
    Circle(f32),
    /// An ellipse centred on the local origin.
    Ellipse(Vec2),
    /// A collection of local-space vertices.
    ///
    /// The convex hull is calculated when building the footprint.
    Polygon(Vec<Vec2>),
}
