@group(0) @binding(6)
var artwork: texture_2d<f32>;

@group(0) @binding(7)
var artwork_sampler: sampler;

@group(0) @binding(8)
var<storage, read> rays: array<vec4f>;

@group(0) @binding(9)
var<storage, read> planes: array<vec4f>;

// Clip a segment P + tD, 0 <= t <= 1,
// to a convex upright prism.
fn hits(p: vec3f, d: vec3f, block: vec4f) -> bool {
    var lo = 0.0;
    var hi = 1.0;

    // Clip against the lower and upper heights.
    if d.z == 0.0 {
        if p.z < block.x || p.z > block.y {
            return false;
        }
    } else {
        let z = (block.xy - p.z) / d.z;

        lo = max(lo, min(z.x, z.y));
        hi = min(hi, max(z.x, z.y));

        if hi <= lo {
            return false;
        }
    }

    // Clip against the convex footprint.
    let first = u32(block.w);

    let end = first + 1u + u32(planes[first].x);

    for(var i = first + 1u; i < end; i++) {
        let edge = planes[i];

        let a = dot(edge.xy, p.xy - edge.zw);

        let b = dot(edge.xy, d.xy);

        if b > 0.0 {
            lo = max(lo, -a / b);
        } else if b < 0.0 {
            hi = min(hi, -a / b);
        } else if a < 0.0 {
            return false;
        }

        if hi <= lo {
            return false;
        }
    }

    return true;
}

fn irradiance(p: vec3f, limits: vec2u, roof: f32) -> vec3f {
    var result = vec3f(0.0);

    var i = limits.x;

    while i < limits.y {
        let source = rays[i];
        let energy = rays[i + 1u];

        let end = u32(energy.w);

        var d = source.xyz;

        var weight = 1.0;

        // A positive radius identifies a point light.
        if source.w > 0.0 {
            d -= p;

            let q = dot(d.xy, d.xy) / (source.w * source.w);

            if q >= 1.0 {
                i = end;
                continue;
            }

            // Match Stage 6A's attenuation curve.
            weight = (1.0 - q) * (1.0 - q) / (1.0 + 3.2 * q);
        } else {
            // Only the sun has a zero radius.
            if roof >= 1.0 {
                i = end;
                continue;
            }
            weight = 1.0 - roof;
        }

        var opacity = 0.0;

        for(var j = i + 2u; j < end; j++) {
            let block = rays[j];

            if block.z > opacity && hits(p, d, block) {
                opacity = block.z;

                // Nothing behind a fully opaque
                // blocker can increase its opacity.
                if opacity >= 1.0 {
                    break;
                }
            }
        }

        result += energy.xyz * (weight * (1.0 - opacity));

        i = end;
    }

    return ambient_light(roof) + result;
}

struct ReceiverVertex {
    @builtin(position) position: vec4f,

    @location(0) uv: vec2f,

    @location(1) world: vec3f,

    @interpolate(flat)
    @location(2) limits: vec2u,

    @interpolate(flat)
    @location(3) options: vec3f,

    @interpolate(flat)
    @location(4) fixed_light: vec3f,

    @interpolate(flat)
    @location(5) material: vec4f,
}

@vertex
fn receiver_vertex(
    @builtin(vertex_index) i: u32,
    @location(0) clip: vec4f,
    @location(1) basis: vec4f,
    @location(2) axes: vec4f,
    @location(3) rect: vec4f,
    @location(4) data: vec4f,
    @location(5) flags: vec2f,
    @location(6) material: vec4f,
) -> ReceiverVertex {
    let q = array(
            vec2f(-1, -1),
            vec2f(1, -1),
            vec2f(1, 1),
            vec2f(-1, -1),
            vec2f(1, 1),
            vec2f(-1, 1),
        )[i];

    let xy = clip.xy + q.x * clip.zw + q.y * basis.xy;

    let uv = rect.xy + (q * vec2f(0.5, -0.5) + 0.5) * rect.zw;

    let p = vec3f(basis.zw + q.x * axes.xy + q.y * axes.zw, data.z);

    let limits = vec2u(data.xy);

    var fixed_light = vec3f(0.0);

    if flags.y > 0.0 {
        fixed_light = irradiance(p, limits, flags.y - 1.0);
    }

    return ReceiverVertex(
            vec4f(xy, 0, 1),
            uv,
            p,
            limits,
            vec3f(data.w, flags),
            fixed_light,
            material,
        );
}

fn coverage(alpha: f32, options: vec3f) -> f32 {
    let a = alpha * options.x;

    let cutoff = options.y;

    // Opaque.
    if cutoff < -1.5 {
        return 1.0;
    }

    // Alpha mask.
    if cutoff >= 0.0 {
        return select(0.0, 1.0, a >= cutoff);
    }

    // Ordinary alpha blending.
    return clamp(a, 0.0, 1.0);
}

@fragment
fn mixed_fragment(v: ReceiverVertex) -> @location(0) vec4f {
    let texel = textureSample(artwork, artwork_sampler, v.uv);
    let a = coverage(texel.a, v.options);
    if a <= 0.0 {
        discard;
    }

    let pixel = vec2i(v.position.xy);
    let local = textureLoad(points, pixel, 0);
    var desired = vec3f(v.material.w);

    if v.material.w < 0.0 {
        if v.options.z > 0.0 {
            desired = v.fixed_light;
        } else {
            desired = irradiance(v.world, v.limits, local.a);
        }
    }

    // Always correct against the background at this pixel, even for anchored sprites.
    let albedo = texel.rgb * v.material.rgb;
    let delta = albedo * (desired - ground_light(pixel, local));
    return vec4f(delta, a);
}
