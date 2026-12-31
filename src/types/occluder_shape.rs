use std::f32::consts::TAU;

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
    /// The convex hull is calculated when building
    /// the footprint.
    Polygon(Vec<Vec2>),
}

impl OccluderShape {
    /// Project the local shape into a convex
    /// counterclockwise XY outline.
    pub(crate) fn world_outline(&self, transform: &GlobalTransform) -> Option<Vec<Vec2>> {
        use OccluderShape::{Circle, Ellipse, Polygon, Rect};

        let mut points = match self {
            Rect(size) if size.min_element() > 0.0 => {
                let h = *size * 0.5;

                vec![-h, vec2(h.x, -h.y), h, vec2(-h.x, h.y)]
            }

            Circle(r) if *r > 0.0 => ellipse(Vec2::splat(2.0 * r)),

            Ellipse(size) if size.min_element() > 0.0 => ellipse(*size),

            Polygon(vertices) if vertices.len() >= 3 => vertices.clone(),

            _ => return None,
        };

        for p in &mut points {
            *p = transform.transform_point(p.extend(0.0)).truncate();

            if !p.is_finite() {
                return None;
            }
        }

        let points = hull(points);

        (points.len() >= 3).then_some(points)
    }
}

/// Approximate an ellipse with a regular polygon.
fn ellipse(size: Vec2) -> Vec<Vec2> {
    (0_u16..24)
        .map(|i| Vec2::from_angle(TAU * f32::from(i) / 24.0) * size * 0.5)
        .collect()
}

/// Construct a convex hull using Andrew's monotone
/// chain algorithm.
///
/// Removes duplicate, interior and collinear points.
fn hull(mut points: Vec<Vec2>) -> Vec<Vec2> {
    points.sort_unstable_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));

    points.dedup();

    let mut result: Vec<Vec2> = Vec::with_capacity(points.len() + 1);

    for _ in 0..2 {
        let start = result.len();

        for &p in &points {
            while result.len() >= start + 2 {
                let n = result.len();

                let a = result[n - 2];
                let b = result[n - 1];

                if (b - a).perp_dot(p - a) > 0.0 {
                    break;
                }

                result.pop();
            }

            result.push(p);
        }

        result.pop();
        points.reverse();
    }

    result
}
