use std::f32::consts::TAU;

use bevy::prelude::*;

/// Define an occluder in local XY coordinates measured in metres.
///
/// Rectangle and ellipse sizes are full extents.
/// Circles use a radius.
#[derive(Clone, Debug)]
pub enum OccluderShape {
    /// Centre a rectangle on the local origin.
    Rect(Vec2),
    /// Centre a circle on the local origin.
    Circle(f32),
    /// Centre an ellipse on the local origin.
    Ellipse(Vec2),
    /// Use the convex hull of these local vertices as the footprint.
    Polygon(Vec<Vec2>),
}

impl OccluderShape {
    /// Project the local shape into a convex counterclockwise XY outline.
    pub(crate) fn world_outline(&self, transform: &GlobalTransform) -> Option<Vec<Vec2>> {
        use OccluderShape::{Circle, Ellipse, Polygon, Rect};

        let mut vertices = match self {
            Rect(size) if size.min_element() > 0.0 => {
                let half_size = *size * 0.5;
                vec![
                    -half_size,
                    vec2(half_size.x, -half_size.y),
                    half_size,
                    vec2(-half_size.x, half_size.y),
                ]
            }
            Circle(radius) if *radius > 0.0 => ellipse(Vec2::splat(2.0 * radius)),
            Ellipse(size) if size.min_element() > 0.0 => ellipse(*size),
            Polygon(vertices) if vertices.len() >= 3 => vertices.clone(),
            _ => return None,
        };

        for vertex in &mut vertices {
            *vertex = transform.transform_point(vertex.extend(0.0)).truncate();
            if !vertex.is_finite() {
                return None;
            }
        }

        let outline = hull(vertices);
        (outline.len() >= 3).then_some(outline)
    }
}

/// Approximate an ellipse by sampling 24 angles around its centre.
fn ellipse(size: Vec2) -> Vec<Vec2> {
    (0_u16..24)
        .map(|index| Vec2::from_angle(TAU * f32::from(index) / 24.0) * size * 0.5)
        .collect()
}

/// Construct a convex hull using Andrew's monotone chain algorithm.
///
/// Remove duplicate, interior and collinear points.
fn hull(mut points: Vec<Vec2>) -> Vec<Vec2> {
    points.sort_unstable_by(|first, second| first.x.total_cmp(&second.x).then(first.y.total_cmp(&second.y)));
    points.dedup();

    let mut outline: Vec<Vec2> = Vec::with_capacity(points.len() + 1);
    for _ in 0..2 {
        let chain_start = outline.len();
        for &point in &points {
            while outline.len() >= chain_start + 2 {
                let vertex_count = outline.len();
                let edge_start = outline[vertex_count - 2];
                let edge_end = outline[vertex_count - 1];
                if (edge_end - edge_start).perp_dot(point - edge_start) > 0.0 {
                    break;
                }
                outline.pop();
            }
            outline.push(point);
        }

        // The next chain starts at the endpoint of this one.
        outline.pop();
        points.reverse();
    }

    outline
}
