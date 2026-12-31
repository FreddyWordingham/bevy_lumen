use std::mem;

use bevy::prelude::*;

use crate::{
    components::PointLight,
    types::{DirectionalLight, ShadowFootprint},
};

/// Accumulates shadow triangles in world metres.
///
/// Clear between independent shadow masks.
#[derive(Default)]
pub struct ShadowMesh {
    /// Counterclockwise triangles representing shadow coverage.
    pub triangles: Vec<[Vec2; 3]>,
    /// Temporary projected polygon.
    polygon: Vec<Vec3>,
    /// Temporary clipping buffer.
    scratch: Vec<Vec3>,
}

impl ShadowMesh {
    /// Clear the generated triangles while retaining capacity.
    pub fn clear(&mut self) {
        self.triangles.clear();
    }

    /// Trace the boundary of a projected convex volume.
    ///
    /// The facing callback determines which rim supplies each edge of the projected silhouette.
    fn trace_outline(&mut self, points: &[Vec2], facing: impl Fn(Vec2, Vec2) -> bool, project: impl Fn(Vec2, bool) -> Vec3) {
        self.polygon.clear();

        let n = points.len();

        let mut previous = facing(points[n - 1], points[0]);

        for i in 0..n {
            let p = points[i];

            let near = facing(p, points[(i + 1) % n]);

            // At a silhouette corner we need both
            // the lower and upper rim.
            if previous != near {
                self.polygon.push(project(p, previous));
            }

            self.polygon.push(project(p, near));

            previous = near;
        }
    }

    /// Triangulate the projected convex polygon.
    fn append_fan(&mut self, xy: impl Fn(Vec3) -> Vec2) {
        if self.polygon.len() < 3 {
            return;
        }

        let a = xy(self.polygon[0]);
        let mut b = xy(self.polygon[1]);

        for &v in &self.polygon[2..] {
            let c = xy(v);

            let area = (b - a).perp_dot(c - a);

            if area.is_finite() && area > 0.0 {
                self.triangles.push([a, b, c]);
            }

            b = c;
        }
    }

    /// Append the ground shadow of a single prism under parallel rays.
    pub fn directional(&mut self, fp: &ShadowFootprint, sun: &DirectionalLight, cap: f32) {
        if !sun.azimuth.is_finite() || !sun.elevation.is_finite() || sun.elevation <= 0.0 || !cap.is_finite() || cap <= 0.0 {
            return;
        }

        let start = sun.shadow_offset(fp.base, f32::MAX);

        if start.length() >= cap {
            return;
        }

        let end = sun.shadow_offset(fp.top, cap);

        self.trace_outline(
            &fp.points,
            |a, b| (b - a).perp_dot(end - start) >= 0.0,
            |p, near| (p + if near { start } else { end }).extend(1.0),
        );

        self.append_fan(Vec3::truncate);
    }

    /// Clip a homogeneous polygon against a single plane.
    fn clip_to_plane(&mut self, plane: Vec3) {
        let Some(&last) = self.polygon.last() else {
            return;
        };

        self.scratch.clear();

        let mut a = last;
        let mut da = plane.dot(a);

        for &b in &self.polygon {
            let db = plane.dot(b);

            // The edge crosses the clipping plane.
            if (da < 0.0 && db > 0.0) || (da > 0.0 && db < 0.0) {
                self.scratch.push((a * db - b * da) / (db - da));
            }

            // Keep vertices inside the plane.
            if db >= 0.0 {
                self.scratch.push(b);
            }

            a = b;
            da = db;
        }

        mem::swap(&mut self.polygon, &mut self.scratch);
    }

    /// Append a perspective shadow clipped to the square enclosing the light disk.
    pub fn point(&mut self, fp: &ShadowFootprint, light: &PointLight, pos: Vec2) {
        let radius = light.radius;
        let height = light.height;

        if !light.shadows
            || !pos.is_finite()
            || !height.is_finite()
            || height <= fp.base
            || !radius.is_finite()
            || radius <= 0.0
            || radius > PointLight::MAX_RADIUS
        {
            return;
        }

        let facing = |a: Vec2, b: Vec2| (a - pos).perp_dot(b - pos) < 0.0;

        let pts = &fp.points;

        // A light embedded inside a solid cannot illuminate the surrounding floor.
        if height <= fp.top && !(0..pts.len()).any(|i| facing(pts[i], pts[(i + 1) % pts.len()])) {
            let dx = Vec2::X * radius;
            let dy = Vec2::Y * radius;

            let (a, b, c, d) = (pos - dx - dy, pos + dx - dy, pos + dx + dy, pos - dx + dy);

            self.triangles.extend([[a, b, c], [a, c, d]]);

            return;
        }

        // Keep directions at infinity (w = 0) until after clipping.
        let low = 1.0 - fp.base / height;
        let high = (1.0 - fp.top / height).max(0.0);

        self.trace_outline(pts, facing, |p, near| (p - pos).extend(if near { low } else { high }));

        // Clip against all four sides of the square containing the light.
        for axis in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
            self.clip_to_plane(axis.extend(radius));
        }

        if self.polygon.iter().any(|v| !v.is_finite() || v.z <= 0.0) {
            return;
        }

        let limit = Vec2::splat(radius);

        self.append_fan(|v| pos + (v.truncate() / v.z).clamp(-limit, limit));
    }
}
