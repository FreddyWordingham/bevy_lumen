@group(0) @binding(6)
var artwork: texture_2d<f32>;

@group(0) @binding(7)
var artwork_sampler: sampler;

@group(0) @binding(8)
var<storage, read> light_records: array<vec4f>;

@group(0) @binding(9)
var<storage, read> caster_planes: array<vec4f>;

// Clip the segment from the receiver to the light against an upright convex prism.
fn hits(ray_origin: vec3f, ray_delta: vec3f, caster: vec4f) -> bool {
    var entry_fraction = 0.0;
    var exit_fraction = 1.0;

    // The first two components give the caster's absolute base and top heights.
    if ray_delta.z == 0.0 {
        if ray_origin.z < caster.x || ray_origin.z > caster.y {
            return false;
        }
    } else {
        let height_fractions = (caster.xy - ray_origin.z) / ray_delta.z;
        entry_fraction = max(entry_fraction, min(height_fractions.x, height_fractions.y));
        exit_fraction = min(exit_fraction, max(height_fractions.x, height_fractions.y));

        if exit_fraction <= entry_fraction {
            return false;
        }
    }

    // Each footprint starts with its edge count, followed by an inward normal and a point per edge.
    let outline_start = u32(caster.w);
    let outline_end = outline_start + 1u + u32(caster_planes[outline_start].x);

    for (var edge_index = outline_start + 1u; edge_index < outline_end; edge_index++) {
        let edge = caster_planes[edge_index];
        let origin_distance = dot(edge.xy, ray_origin.xy - edge.zw);
        let normal_component = dot(edge.xy, ray_delta.xy);

        if normal_component > 0.0 {
            entry_fraction = max(entry_fraction, -origin_distance / normal_component);
        } else if normal_component < 0.0 {
            exit_fraction = min(exit_fraction, -origin_distance / normal_component);
        } else if origin_distance < 0.0 {
            return false;
        }

        if exit_fraction <= entry_fraction {
            return false;
        }
    }

    return true;
}

fn irradiance(sample_position: vec3f, record_range: vec2u, roof_coverage: f32) -> vec3f {
    var direct_light = vec3f(0.0);
    var light_index = record_range.x;

    // Each light occupies two rows followed by the casters that can block it.
    while light_index < record_range.y {
        let position_and_radius = light_records[light_index];
        let radiance_and_end = light_records[light_index + 1u];
        let next_light = u32(radiance_and_end.w);
        var ray_delta = position_and_radius.xyz;
        var attenuation = 1.0;

        // A positive radius identifies a point light.
        if position_and_radius.w > 0.0 {
            ray_delta -= sample_position;
            let distance_squared = dot(ray_delta.xy, ray_delta.xy) / (position_and_radius.w * position_and_radius.w);
            if distance_squared >= 1.0 {
                light_index = next_light;
                continue;
            }

            // Match the ground lighting curve in point_fragment.
            attenuation = (1.0 - distance_squared) * (1.0 - distance_squared) / (1.0 + 3.2 * distance_squared);
        } else {
            // Only the sun is attenuated by roof coverage.
            if roof_coverage >= 1.0 {
                light_index = next_light;
                continue;
            }
            attenuation = 1.0 - roof_coverage;
        }

        var shadow_opacity = 0.0;
        for (var caster_index = light_index + 2u; caster_index < next_light; caster_index++) {
            let caster = light_records[caster_index];
            if caster.z > shadow_opacity && hits(sample_position, ray_delta, caster) {
                shadow_opacity = caster.z;

                // Overlapping shadows use the greatest opacity.
                if shadow_opacity >= 1.0 {
                    break;
                }
            }
        }

        direct_light += radiance_and_end.xyz * (attenuation * (1.0 - shadow_opacity));
        light_index = next_light;
    }

    return ambient_light(roof_coverage) + direct_light;
}

struct ReceiverVertex {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) world_position: vec3f,
    @interpolate(flat) @location(2) record_range: vec2u,
    @interpolate(flat) @location(3) coverage_settings: vec3f,
    @interpolate(flat) @location(4) anchor_light: vec3f,
    @interpolate(flat) @location(5) tint_and_emission: vec4f,
}

@vertex
fn receiver_vertex(
    @builtin(vertex_index) vertex_index: u32,
    @location(0) centre_and_axis_x: vec4f,
    @location(1) axis_y_and_sample: vec4f,
    @location(2) world_axes: vec4f,
    @location(3) uv_rect: vec4f,
    @location(4) lighting_data: vec4f,
    @location(5) cutoff_and_roof: vec2f,
    @location(6) tint_and_emission: vec4f,
) -> ReceiverVertex {
    let corner = array(
        vec2f(-1, -1),
        vec2f(1, -1),
        vec2f(1, 1),
        vec2f(-1, -1),
        vec2f(1, 1),
        vec2f(-1, 1),
    )[vertex_index];

    let clip_position = centre_and_axis_x.xy + corner.x * centre_and_axis_x.zw + corner.y * axis_y_and_sample.xy;
    let uv = uv_rect.xy + (corner * vec2f(0.5, -0.5) + 0.5) * uv_rect.zw;
    let world_position = vec3f(axis_y_and_sample.zw + corner.x * world_axes.xy + corner.y * world_axes.zw, lighting_data.z);
    let record_range = vec2u(lighting_data.xy);

    // Anchors store one plus the roof coverage so zero can select per-pixel lighting.
    var anchor_light = vec3f(0.0);
    if cutoff_and_roof.y > 0.0 {
        anchor_light = irradiance(world_position, record_range, cutoff_and_roof.y - 1.0);
    }

    return ReceiverVertex(
        vec4f(clip_position, 0, 1),
        uv,
        world_position,
        record_range,
        vec3f(lighting_data.w, cutoff_and_roof),
        anchor_light,
        tint_and_emission,
    );
}

fn coverage(texture_alpha: f32, coverage_settings: vec3f) -> f32 {
    let tinted_alpha = texture_alpha * coverage_settings.x;
    let alpha_cutoff = coverage_settings.y;

    // The CPU encodes opaque sprites with -2 and blended sprites with -1.
    if alpha_cutoff < -1.5 {
        return 1.0;
    }
    if alpha_cutoff >= 0.0 {
        return select(0.0, 1.0, tinted_alpha >= alpha_cutoff);
    }

    return clamp(tinted_alpha, 0.0, 1.0);
}

@fragment
fn mixed_fragment(vertex: ReceiverVertex) -> @location(0) vec4f {
    let texel = textureSample(artwork, artwork_sampler, vertex.uv);
    let sprite_alpha = coverage(texel.a, vertex.coverage_settings);
    if sprite_alpha <= 0.0 {
        discard;
    }

    let pixel = vec2i(vertex.position.xy);
    let point_sample = textureLoad(point_map, pixel, 0);

    // Negative emission selects lighting from the scene.
    var sprite_light = vec3f(vertex.tint_and_emission.w);
    if vertex.tint_and_emission.w < 0.0 {
        if vertex.coverage_settings.z > 0.0 {
            sprite_light = vertex.anchor_light;
        } else {
            sprite_light = irradiance(vertex.world_position, vertex.record_range, point_sample.a);
        }
    }

    // Always correct against the background at this pixel, even for anchored sprites.
    let albedo = texel.rgb * vertex.tint_and_emission.rgb;
    let correction = albedo * (sprite_light - ground_light(pixel, point_sample));
    return vec4f(correction, sprite_alpha);
}
