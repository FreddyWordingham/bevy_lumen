// The directional and point shadow passes share the same opacity mask format.
struct MaskVertex {
    @builtin(position) position: vec4f,
    @location(0) opacity: f32,
}

@vertex
fn mask_vertex(@location(0) position_and_opacity: vec3f) -> MaskVertex {
    return MaskVertex(vec4f(position_and_opacity.xy, 0, 1), position_and_opacity.z);
}

@fragment
fn mask_fragment(vertex: MaskVertex) -> @location(0) f32 {
    return vertex.opacity;
}

@group(0) @binding(4)
var shadow_atlas: texture_2d<f32>;

@group(0) @binding(5)
var linear_sampler: sampler;

struct PointVertex {
    @builtin(position) position: vec4f,
    @location(0) light_local_position: vec2f,
    @location(1) radiance: vec3f,
    @interpolate(flat) @location(2) atlas_tile: vec3f,
}

@vertex
fn point_vertex(
    @builtin(vertex_index) vertex_index: u32,
    @location(0) clip_centre: vec2f,
    @location(1) clip_axis_x: vec2f,
    @location(2) clip_axis_y: vec2f,
    @location(3) radiance: vec3f,
    @location(4) atlas_tile: vec3f,
) -> PointVertex {
    let corners = array(
        vec2f(-1, -1),
        vec2f(1, -1),
        vec2f(1, 1),
        vec2f(-1, -1),
        vec2f(1, 1),
        vec2f(-1, 1),
    );

    let corner = corners[vertex_index];
    let clip_position = clip_centre + clip_axis_x * corner.x + clip_axis_y * corner.y;
    return PointVertex(vec4f(clip_position, 0, 1), corner, radiance, atlas_tile);
}

@fragment
fn point_fragment(vertex: PointVertex) -> @location(0) vec4f {
    // The light occupies a unit disk inside the quad.
    let distance_squared = dot(vertex.light_local_position, vertex.light_local_position);
    if distance_squared >= 1.0 {
        discard;
    }

    // A zero-width tile means the light has no shadow mask.
    var visibility = 1.0;
    let tile_size = vertex.atlas_tile.z;
    if tile_size > 0.0 {
        // Match the CPU mapping and keep linear filtering inside this tile.
        let tile_uv = vertex.light_local_position * vec2f(0.5, -0.5) + vec2f(0.5);
        let tile_pixel = clamp(tile_uv * tile_size, vec2f(0.5), vec2f(tile_size - 0.5));
        let atlas_uv = (vertex.atlas_tile.xy + tile_pixel) / vec2f(textureDimensions(shadow_atlas));
        let opacity = textureSampleLevel(shadow_atlas, linear_sampler, atlas_uv, 0.0).r;
        visibility = 1.0 - opacity;
    }

    let attenuation = (1.0 - distance_squared) * (1.0 - distance_squared) / (1.0 + 3.2 * distance_squared);
    return vec4f(vertex.radiance * attenuation * visibility, 0.0);
}

struct Sun {
    outdoor_ambient: vec4f,
    direct: vec4f,
    indoor_ambient: vec4f,
}

@group(0) @binding(0)
var scene: texture_2d<f32>;

@group(0) @binding(1)
var sun_mask: texture_2d<f32>;

@group(0) @binding(2)
var<uniform> sun: Sun;

@group(0) @binding(3)
var point_map: texture_2d<f32>;

@vertex
fn fullscreen(@builtin(vertex_index) vertex_index: u32) -> @builtin(position) vec4f {
    let corners = array(vec2f(-1, -1), vec2f(3, -1), vec2f(-1, 3));
    return vec4f(corners[vertex_index], 0, 1);
}

// Roof triangles reuse mask_vertex and write coverage to the alpha channel of the point map.
@fragment
fn roof_fragment(vertex: MaskVertex) -> @location(0) vec4f {
    return vec4f(0.0, 0.0, 0.0, vertex.opacity);
}

fn ambient_light(roof_coverage: f32) -> vec3f {
    return mix(sun.outdoor_ambient.rgb, sun.indoor_ambient.rgb, roof_coverage);
}

fn ground_light(pixel: vec2i, point_sample: vec4f) -> vec3f {
    let shadow_opacity = textureLoad(sun_mask, pixel, 0).r;
    let sun_visibility = (1.0 - point_sample.a) * (1.0 - shadow_opacity);
    return ambient_light(point_sample.a) + sun_visibility * sun.direct.rgb + point_sample.rgb;
}

@fragment
fn composite(@builtin(position) screen_position: vec4f) -> @location(0) vec4f {
    let pixel = vec2i(screen_position.xy);

    // The fourth outdoor ambient component carries the camera's mask preview flag.
    if sun.outdoor_ambient.w > 0.5 {
        return vec4f(vec3f(textureLoad(sun_mask, pixel, 0).r), 1.0);
    }

    let scene_colour = textureLoad(scene, pixel, 0);
    let point_sample = textureLoad(point_map, pixel, 0);
    return vec4f(scene_colour.rgb * ground_light(pixel, point_sample), scene_colour.a);
}

@group(0) @binding(10)
var sprite_corrections: texture_2d<f32>;

@fragment
fn corrected(@builtin(position) screen_position: vec4f) -> @location(0) vec4f {
    let pixel = vec2i(screen_position.xy);
    let scene_colour = textureLoad(scene, pixel, 0);
    let point_sample = textureLoad(point_map, pixel, 0);
    let correction = textureLoad(sprite_corrections, pixel, 0).rgb;

    let lit_colour = scene_colour.rgb * ground_light(pixel, point_sample) + correction;
    return vec4f(max(lit_colour, vec3f(0.0)), scene_colour.a);
}
