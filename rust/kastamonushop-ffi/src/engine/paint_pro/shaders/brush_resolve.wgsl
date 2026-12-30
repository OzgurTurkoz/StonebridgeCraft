// Graphite-inspired analytical brush resolve pass (wgpu 30 / WGSL).
// Converts accumulated (density, stamp) into premultiplied RGBA with ridge compensation.

struct ResolveUniforms {
    color: vec4<f32>,
    ridge_gain: f32,
    ridge_norm: f32,
    alpha_lock: f32,
    _pad: f32,
};

@group(0) @binding(0) var<uniform> u: ResolveUniforms;
@group(0) @binding(1) var accum_tex: texture_2d<f32>;
@group(0) @binding(2) var accum_sampler: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    var p = vec2<f32>(-1.0, -1.0);
    if vid == 1u {
        p = vec2<f32>(3.0, -1.0);
    } else if vid == 2u {
        p = vec2<f32>(-1.0, 3.0);
    }
    var out: VsOut;
    out.pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>((p.x + 1.0) * 0.5, (1.0 - p.y) * 0.5);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let accum = textureSampleLevel(accum_tex, accum_sampler, in.uv, 0.0);
    let field = max(accum.r, accum.g);
    let raw_alpha = (1.0 - exp(-field * u.ridge_gain)) * u.ridge_norm;
    let alpha = clamp(raw_alpha, 0.0, 1.0) * u.color.a;
    return vec4<f32>(u.color.rgb * alpha, alpha);
}
