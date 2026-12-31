struct MaskVertex {
    @builtin(position) position: vec4<f32>,
    @location(0) opacity: f32,
}

@vertex
fn mask_vertex(@location(0) v: vec3<f32>) -> MaskVertex {
    return MaskVertex(vec4<f32>(v.xy, 0.0, 1.0), v.z);
}

@fragment
fn mask_fragment(in: MaskVertex) -> @location(0) f32 {
    return in.opacity;
}

struct Sun {
    ambient: vec4<f32>,
    direct: vec4<f32>,
}

@group(0) @binding(0)
var scene: texture_2d<f32>;

@group(0) @binding(1)
var mask: texture_2d<f32>;

@group(0) @binding(2)
var<uniform> sun: Sun;

@vertex
fn fullscreen(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let corners = array(vec2f(-1, -1), vec2f(3, -1), vec2f(-1, 3));

    return vec4f(corners[i], 0, 1);
}

@fragment
fn composite(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let pixel = vec2i(pos.xy);

    let blocked = textureLoad(mask, pixel, 0).r;

    if sun.ambient.w > 0.5 {
        return vec4f(vec3f(blocked), 1);
    }

    let base = textureLoad(scene, pixel, 0);

    let light = sun.ambient.rgb + (1.0 - blocked) * sun.direct.rgb;

    return vec4f(base.rgb * light, base.a);
}
