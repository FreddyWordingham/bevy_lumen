use std::mem;

use bevy::prelude::*;

use crate::{
    components::PointLight,
    types::{DirectionalLight, ShadowFootprint},
};

/// Accumulate shadow triangles in world metres.
///
/// Clear the mesh between independent shadow masks.
#[derive(Default)]
pub struct ShadowMesh {
    /// These counterclockwise triangles represent shadow coverage.
    pub triangles: Vec<[Vec2; 3]>,
    projected_outline: Vec<Vec3>,
    clipping_buffer: Vec<Vec3>,
}

impl ShadowMesh {
    /// Clear the generated triangles while retaining capacity.
    pub fn clear(&mut self) {
        self.triangles.clear();
    }

    /// Trace the boundary of a projected convex volume.
    ///
    /// The facing test selects the lower or upper rim for each edge of the silhouette.
    fn trace_outline(
        &mut self,
        vertices: &[Vec2],
        faces_light: impl Fn(Vec2, Vec2) -> bool,
        project: impl Fn(Vec2, bool) -> Vec3,
    ) {
        self.projected_outline.clear();
        let vertex_count = vertices.len();
        let mut previous_edge_faces_light = faces_light(vertices[vertex_count - 1], vertices[0]);

        for index in 0..vertex_count {
            let vertex = vertices[index];
            let edge_faces_light = faces_light(vertex, vertices[(index + 1) % vertex_count]);

            // Include both rims where the silhouette changes from one to the other.
            if previous_edge_faces_light != edge_faces_light {
                self.projected_outline.push(project(vertex, previous_edge_faces_light));
            }
            self.projected_outline.push(project(vertex, edge_faces_light));
            previous_edge_faces_light = edge_faces_light;
        }
    }

    /// Triangulate the projected convex polygon.
    fn append_fan(&mut self, to_world_xy: impl Fn(Vec3) -> Vec2) {
        if self.projected_outline.len() < 3 {
            return;
        }

        let anchor = to_world_xy(self.projected_outline[0]);
        let mut previous = to_world_xy(self.projected_outline[1]);
        for &vertex in &self.projected_outline[2..] {
            let current = to_world_xy(vertex);
            let twice_signed_area = (previous - anchor).perp_dot(current - anchor);
            if twice_signed_area.is_finite() && twice_signed_area > 0.0 {
                self.triangles.push([anchor, previous, current]);
            }
            previous = current;
        }
    }

    /// Append the ground shadow of a single prism under parallel rays.
    pub fn directional(&mut self, footprint: &ShadowFootprint, sun: &DirectionalLight, max_shadow_length: f32) {
        if !sun.azimuth.is_finite()
            || !sun.elevation.is_finite()
            || sun.elevation <= 0.0
            || !max_shadow_length.is_finite()
            || max_shadow_length <= 0.0
        {
            return;
        }

        let base_offset = sun.shadow_offset(footprint.base_height, f32::MAX);
        if base_offset.length() >= max_shadow_length {
            return;
        }

        let top_offset = sun.shadow_offset(footprint.top_height, max_shadow_length);
        self.trace_outline(
            &footprint.vertices,
            |start, end| (end - start).perp_dot(top_offset - base_offset) >= 0.0,
            |vertex, use_base| (vertex + if use_base { base_offset } else { top_offset }).extend(1.0),
        );
        self.append_fan(Vec3::truncate);
    }

    /// Clip a homogeneous polygon against a single plane.
    fn clip_to_plane(&mut self, plane: Vec3) {
        let Some(&last_vertex) = self.projected_outline.last() else {
            return;
        };

        self.clipping_buffer.clear();
        let mut start = last_vertex;
        let mut start_distance = plane.dot(start);

        for &end in &self.projected_outline {
            let end_distance = plane.dot(end);

            // Insert the intersection when the edge crosses the plane.
            if (start_distance < 0.0 && end_distance > 0.0) || (start_distance > 0.0 && end_distance < 0.0) {
                self.clipping_buffer
                    .push((start * end_distance - end * start_distance) / (end_distance - start_distance));
            }
            if end_distance >= 0.0 {
                self.clipping_buffer.push(end);
            }

            start = end;
            start_distance = end_distance;
        }

        mem::swap(&mut self.projected_outline, &mut self.clipping_buffer);
    }

    /// Append a perspective shadow clipped to the square enclosing the light disk.
    pub fn point(&mut self, footprint: &ShadowFootprint, light: &PointLight, light_position: Vec2) {
        let radius = light.radius;
        let height = light.height;
        if !light.shadows
            || !light_position.is_finite()
            || !height.is_finite()
            || height <= footprint.base_height
            || !radius.is_finite()
            || radius <= 0.0
            || radius > PointLight::MAX_RADIUS
        {
            return;
        }

        let faces_light = |start: Vec2, end: Vec2| (start - light_position).perp_dot(end - light_position) < 0.0;
        let vertices = &footprint.vertices;

        // A light embedded inside a solid cannot illuminate the surrounding floor.
        if height <= footprint.top_height
            && !(0..vertices.len()).any(|index| faces_light(vertices[index], vertices[(index + 1) % vertices.len()]))
        {
            let horizontal = Vec2::X * radius;
            let vertical = Vec2::Y * radius;
            let bottom_left = light_position - horizontal - vertical;
            let bottom_right = light_position + horizontal - vertical;
            let top_right = light_position + horizontal + vertical;
            let top_left = light_position - horizontal + vertical;
            self.triangles
                .extend([[bottom_left, bottom_right, top_right], [bottom_left, top_right, top_left]]);
            return;
        }

        // Preserve directions at infinity with a zero homogeneous weight until clipping finishes.
        let base_weight = 1.0 - footprint.base_height / height;
        let top_weight = (1.0 - footprint.top_height / height).max(0.0);
        self.trace_outline(vertices, faces_light, |vertex, use_base| {
            (vertex - light_position).extend(if use_base { base_weight } else { top_weight })
        });

        // Clip against all four sides of the square containing the light.
        for axis in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
            self.clip_to_plane(axis.extend(radius));
        }
        if self
            .projected_outline
            .iter()
            .any(|vertex| !vertex.is_finite() || vertex.z <= 0.0)
        {
            return;
        }

        let half_extent = Vec2::splat(radius);
        self.append_fan(|vertex| light_position + (vertex.truncate() / vertex.z).clamp(-half_extent, half_extent));
    }
}
