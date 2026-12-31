// ------------------------------------------------------------
// Shared shadow mask rendering
// ------------------------------------------------------------

struct MaskVertex {
    @builtin(position) position: vec4f,
    @location(0) opacity: f32,
}

@vertex
fn mask_vertex(@location(0) v: vec3f) -> MaskVertex {
    return MaskVertex(vec4f(v.xy, 0, 1), v.z);
}

@fragment
fn mask_fragment(v: MaskVertex) -> @location(0) f32 {
    return v.opacity;
}

// ------------------------------------------------------------
// Point lights
// ------------------------------------------------------------

@group(0) @binding(4)
var atlas: texture_2d<f32>;

@group(0) @binding(5)
var linear_sampler: sampler;

struct PointVertex {
    @builtin(position) position: vec4f,

    @location(0) local: vec2f,

    @location(1) rgb: vec3f,

    @interpolate(flat)
    @location(2) tile: vec3f,
}

@vertex
fn point_vertex(
    @builtin(vertex_index) i: u32,
    @location(0) center: vec2f,
    @location(1) axis_x: vec2f,
    @location(2) axis_y: vec2f,
    @location(3) rgb: vec3f,
    @location(4) tile: vec3f,
) -> PointVertex {
    let corners = array(
            vec2f(-1, -1),
            vec2f(1, -1),
            vec2f(1, 1),
            vec2f(-1, -1),
            vec2f(1, 1),
            vec2f(-1, 1),
        );

    let uv = corners[i];

    let pos = center + axis_x * uv.x + axis_y * uv.y;

    return PointVertex(vec4f(pos, 0, 1), uv, rgb, tile);
}

@fragment
fn point_fragment(v: PointVertex) -> @location(0) vec4f {
    let q = dot(v.local, v.local);

    // Outside the light's circular area.
    if q >= 1.0 {
        discard;
    }

    var visibility = 1.0;

    let side = v.tile.z;

    // A zero-width tile means the light has no shadow mask.
    if side > 0.0 {
        // Match the CPU's light-local to texture mapping.
        let uv = v.local * vec2f(0.5, -0.5) + vec2f(0.5);

        // Prevent linear filtering across tile boundaries.
        let pixel = clamp(uv * side, vec2f(0.5), vec2f(side - 0.5));

        let coord = (v.tile.xy + pixel) / vec2f(textureDimensions(atlas));

        let opacity = textureSampleLevel(atlas, linear_sampler, coord, 0.0).r;

        visibility = 1.0 - opacity;
    }

    let weight = (1.0 - q) * (1.0 - q) / (1.0 + 3.2 * q);

    return vec4f(v.rgb * weight * visibility, 0.0);
}

// ------------------------------------------------------------
// Lighting composition
// ------------------------------------------------------------

struct Sun {
    ambient: vec4f,
    direct: vec4f,
    indoor: vec4f,
}

@group(0) @binding(0)
var scene: texture_2d<f32>;

@group(0) @binding(1)
var mask: texture_2d<f32>;

@group(0) @binding(2)
var<uniform> sun: Sun;

@group(0) @binding(3)
var points: texture_2d<f32>;

@vertex
fn fullscreen(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let corners = array(vec2f(-1, -1), vec2f(3, -1), vec2f(-1, 3));

    return vec4f(corners[i], 0, 1);
}

// Roof triangles reuse mask_vertex, but write only to the alpha of the point map.
@fragment
fn roof_fragment(v: MaskVertex) -> @location(0) vec4f {
    return vec4f(0.0, 0.0, 0.0, v.opacity);
}

fn ambient_light(roof: f32) -> vec3f {
    return mix(sun.ambient.rgb, sun.indoor.rgb, roof);
}

fn ground_light(pixel: vec2i, local: vec4f) -> vec3f {
    let blocked = textureLoad(mask, pixel, 0).r;
    let sun_visibility = (1.0 - local.a) * (1.0 - blocked);
    return ambient_light(local.a) + sun_visibility * sun.direct.rgb + local.rgb;
}

@fragment
fn composite(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let pixel = vec2i(pos.xy);
    if sun.ambient.w > 0.5 {
        return vec4f(vec3f(textureLoad(mask, pixel, 0).r), 1.0);
    }
    let base = textureLoad(scene, pixel, 0);
    let local = textureLoad(points, pixel, 0);
    return vec4f(base.rgb * ground_light(pixel, local), base.a);
}

@group(0) @binding(10)
var correction: texture_2d<f32>;

@fragment
fn corrected(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let pixel = vec2i(pos.xy);
    let base = textureLoad(scene, pixel, 0);
    let local = textureLoad(points, pixel, 0);
    let delta = textureLoad(correction, pixel, 0).rgb;
    let colour = base.rgb * ground_light(pixel, local) + delta;
    return vec4f(max(colour, vec3f(0.0)), base.a);
}
