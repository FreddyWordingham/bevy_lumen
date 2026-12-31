use std::f32::consts::TAU;

use bevy::prelude::*;

use crate::types::{OccluderShape, ShadowFootprint, ShadowMobility};

/// An object capable of casting shadows onto the ground.
#[derive(Component, Clone, Debug)]
#[require(Transform)]
pub struct ShadowCaster {
    /// Local-space footprint of the object.
    pub shape: OccluderShape,
    /// Base height, in metres.
    pub base_height: f32,
    /// Top above the ground, in metres.
    pub top_height: f32,
    /// Shadow opacity in the range 0.0 to 1.0.
    pub opacity: f32,
    /// Expected frequency of movement.
    pub mobility: ShadowMobility,
}

impl ShadowCaster {
    /// Create a shadow caster with both elevations measured from the ground.
    ///
    /// A valid footprint requires finite heights satisfying `0.0 <= base_height < top_height`.
    #[must_use]
    pub const fn new(shape: OccluderShape, top_height: f32, mobility: ShadowMobility) -> Self {
        Self {
            shape,
            base_height: 0.0,
            top_height,
            opacity: 1.0,
            mobility,
        }
    }

    #[must_use]
    pub const fn with_base_height(mut self, base_height: f32) -> Self {
        self.base_height = base_height;
        self
    }

    #[must_use]
    pub const fn with_opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity;
        self
    }

    /// Project local XY into world XY.
    ///
    /// Returns `None` for invalid heights, non-finite coordinates and collapsed outlines.
    #[must_use]
    pub fn footprint(&self, transform: &GlobalTransform) -> Option<ShadowFootprint> {
        use OccluderShape::{Circle, Ellipse, Polygon, Rect};

        if !self.base_height.is_finite()
            || !self.top_height.is_finite()
            || self.base_height < 0.0
            || self.base_height >= self.top_height
        {
            return None;
        }

        let mut points = match &self.shape {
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

        (points.len() >= 3).then_some(ShadowFootprint {
            points,
            base: self.base_height,
            top: self.top_height,
        })
    }
}

/// Approximate an ellipse with a regular polygon.
fn ellipse(size: Vec2) -> Vec<Vec2> {
    (0_u16..24)
        .map(|i| Vec2::from_angle(TAU * f32::from(i) / 24.0) * size * 0.5)
        .collect()
}

/// Construct a convex hull using Andrew's monotone chain algorithm.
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
