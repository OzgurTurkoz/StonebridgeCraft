// Graphite-inspired analytical brush scatter pass (wgpu 30 / WGSL).
// Renders each stroke segment as an oriented quad and outputs (density, stamp)
// into an Rgba16Float accumulation buffer with additive blending.

struct ScatterUniforms {
    canvas_size: vec2<f32>,
    lut_v_max: f32,
    lut_t_max: f32,
    support_radius: f32,
    radius_scale: f32,
    exponent: f32,
    _pad: f32,
};

struct Segment {
    a: vec2<f32>,
    b: vec2<f32>,
    sigma: f32,
    weight: f32,
    _pad: vec2<f32>,
};

@group(0) @binding(0) var<uniform> u: ScatterUniforms;
@group(0) @binding(1) var<storage, read> segments: array<Segment>;
@group(0) @binding(2) var lut_tex: texture_2d<f32>;
@group(0) @binding(3) var lut_sampler: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) local_uv: vec2<f32>,
    @location(1) seg_len_norm: f32,
    @location(2) weight: f32,
    @location(3) p_eff: f32,
};

@vertex
fn vs_main(
    @builtin(vertex_index) vid: u32,
    @builtin(instance_index) iid: u32,
) -> VsOut {
    let seg = segments[iid];
    let delta = seg.b - seg.a;
    let seg_len = length(delta);
    let dir = select(vec2<f32>(1.0, 0.0), delta / max(seg_len, 1e-5), seg_len > 1e-4);
    let perp = vec2<f32>(-dir.y, dir.x);

    let r_nom = seg.sigma * 2.0;
    let r_floor = 0.65;
    let r_eff = max(r_nom, r_floor);
    let sigma_eff = r_eff * 0.5;
    let nyquist_weight = select(1.0, clamp(r_nom / r_floor, 0.15, 1.0), r_nom < r_floor);
    let p_eff = select(
        u.exponent,
        min(u.exponent, 2.0 + 10.0 * max(r_nom * 2.0 - 1.0, 0.0)),
        r_nom < r_floor,
    );

    let inv_scale = max(sigma_eff / max(u.radius_scale, 1e-4), 0.25);
    let pad = inv_scale * u.support_radius + 2.0;

    // 2 triangles (6 vertices) covering oriented bounding box
    var corner = vec2<f32>(0.0, 0.0);
    switch vid {
        case 0u: { corner = vec2<f32>(-pad, -pad); }
        case 1u: { corner = vec2<f32>(seg_len + pad, -pad); }
        case 2u: { corner = vec2<f32>(seg_len + pad, pad); }
        case 3u: { corner = vec2<f32>(-pad, -pad); }
        case 4u: { corner = vec2<f32>(seg_len + pad, pad); }
        default: { corner = vec2<f32>(-pad, pad); }
    }

    let world = seg.a + dir * corner.x + perp * corner.y;
    let ndc_x = (world.x / max(u.canvas_size.x, 1.0)) * 2.0 - 1.0;
    let ndc_y = 1.0 - (world.y / max(u.canvas_size.y, 1.0)) * 2.0;

    var out: VsOut;
    out.pos = vec4<f32>(ndc_x, ndc_y, 0.0, 1.0);
    out.local_uv = vec2<f32>(corner.x / inv_scale, corner.y / inv_scale);
    out.seg_len_norm = seg_len / inv_scale;
    out.weight = seg.weight * nyquist_weight;
    out.p_eff = p_eff;
    return out;
}

fn sample_lut(v_abs: f32, t_pos: f32) -> f32 {
    if t_pos <= 0.0 || v_abs >= u.lut_v_max {
        return 0.0;
    }
    let u_coord = clamp(v_abs / u.lut_v_max, 0.0, 1.0);
    let v_coord = clamp(t_pos / u.lut_t_max, 0.0, 1.0);
    return textureSampleLevel(lut_tex, lut_sampler, vec2<f32>(u_coord, v_coord), 0.0).r;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let u_coord = in.local_uv.x;
    let v_abs = abs(in.local_uv.y);
    let len = in.seg_len_norm;

    // Analytical line integral over segment [0, len] via signed LUT lookup
    var density = 0.0;
    if len > 1e-4 {
        let t0 = -u_coord;
        let t1 = len - u_coord;
        let i1 = select(-sample_lut(v_abs, -t1), sample_lut(v_abs, t1), t1 >= 0.0);
        let i0 = select(-sample_lut(v_abs, -t0), sample_lut(v_abs, t0), t0 >= 0.0);
        density = max(i1 - i0, 0.0);
    }

    // Endcap circular stamp for zero-length dabs and smooth joints
    let dist_end = vec2<f32>(u_coord - clamp(u_coord, 0.0, len), v_abs);
    let r2_half = 0.5 * dot(dist_end, dist_end);
    let stamp = exp(-pow(max(r2_half, 0.0), in.p_eff));

    return vec4<f32>(density * in.weight, 0.0, 0.0, stamp * in.weight);
}
