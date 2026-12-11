// StonebridgeCraft — Hardware-accelerated Canvas Blit & 60 FPS GPU Preview Shader (WGSL)
// Zero-lag GPU blit with Mirror, Flip, Color Blindness Simulation, and Selection/Quick-Mask Overlay.

struct ViewportUniforms {
    // [canvas_width, canvas_height, doc_width, doc_height]
    dims: vec4<f32>,
    // [pan_x, pan_y, zoom, rotation_rad]
    camera: vec4<f32>,
    // [checker_size_px, bg_r, bg_g, bg_b]
    style: vec4<f32>,
    // [mirror_mode (0..4), mirror_axis, flip_x, flip_y]
    preview: vec4<f32>,
    // [color_blindness_mode (0=off, 1=protanopia, 2=deuteranopia), 0.0, 0.0, 0.0]
    preview_flags: vec4<f32>,
    // [has_selection (0/1), sel_tex_w, sel_tex_h, is_quick_mask (0/1)]
    sel_info: vec4<f32>,
    // [origin_u, origin_v, span_u, span_v] for GPU viewport windowing on giant docs (> max_dim)
    doc_tex_window: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> u: ViewportUniforms;

@group(0) @binding(1)
var doc_tex: texture_2d<f32>;

@group(0) @binding(2)
var doc_sampler: sampler;

@group(0) @binding(3)
var sel_tex: texture_2d<f32>;

struct VertexOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) screen_px: vec2<f32>,
};

fn ping_pong_01(v: f32) -> f32 {
    let period = 2.0;
    let m = v - period * floor(v / period);
    return select(period - m, m, m <= 1.0);
}

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VertexOut {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(-1.0,  1.0),
        vec2<f32>( 3.0,  1.0),
    );
    let ndc = pos[idx];
    var out: VertexOut;
    out.clip_pos = vec4<f32>(ndc, 0.0, 1.0);
    let uv = vec2<f32>((ndc.x + 1.0) * 0.5, (1.0 - ndc.y) * 0.5);
    out.screen_px = uv * u.dims.xy;
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let canvas_center = u.dims.xy * 0.5;
    let doc_size = u.dims.zw;
    let pan = u.camera.xy;
    let zoom = max(u.camera.z, 0.01);
    let rot = u.camera.w;

    let p = in.screen_px - canvas_center - pan;
    let c = cos(-rot);
    let s = sin(-rot);
    let rotated = vec2<f32>(p.x * c - p.y * s, p.x * s + p.y * c);
    let doc_px = rotated / zoom + doc_size * 0.5;

    if (doc_px.x < 0.0 || doc_px.y < 0.0 || doc_px.x > doc_size.x || doc_px.y > doc_size.y) {
        let dx_out = max(max(-doc_px.x, doc_px.x - doc_size.x), 0.0) * zoom;
        let dy_out = max(max(-doc_px.y, doc_px.y - doc_size.y), 0.0) * zoom;
        let dist_px = max(dx_out, dy_out);
        let bg = vec3<f32>(u.style.y, u.style.z, u.style.w);
        if (dist_px <= 1.25) {
            return vec4<f32>(mix(bg, vec3<f32>(0.26, 0.28, 0.33), 0.85), 1.0);
        }
        if (dist_px <= 10.0) {
            let shadow_t = 1.0 - (dist_px - 1.25) / 8.75;
            return vec4<f32>(bg * (1.0 - 0.36 * shadow_t * shadow_t), 1.0);
        }
        return vec4<f32>(bg, 1.0);
    }

    let cell = floor(in.screen_px / max(u.style.x, 4.0));
    let is_light = ((i32(cell.x) + i32(cell.y)) & 1) == 0;
    let checker = select(vec3<f32>(0.76, 0.76, 0.76), vec3<f32>(0.90, 0.90, 0.90), is_light);

    var doc_uv = doc_px / doc_size;

    // 60 FPS GPU Flip preview
    if (u.preview.z > 0.5) {
        doc_uv.x = 1.0 - doc_uv.x;
    }
    if (u.preview.w > 0.5) {
        doc_uv.y = 1.0 - doc_uv.y;
    }

    // 60 FPS Smart GPU Mirror preview
    let mirror_mode = i32(round(u.preview.x));
    let axis = clamp(u.preview.y, 0.05, 0.95);
    if (mirror_mode == 1) {
        if (axis >= 0.5 && doc_uv.x > axis) {
            doc_uv.x = ping_pong_01(2.0 * axis - doc_uv.x);
        } else if (axis < 0.5 && doc_uv.x < axis) {
            doc_uv.x = ping_pong_01(2.0 * axis - doc_uv.x);
        }
    } else if (mirror_mode == 2) {
        if (axis >= 0.5 && doc_uv.x < axis) {
            doc_uv.x = ping_pong_01(2.0 * axis - doc_uv.x);
        } else if (axis < 0.5 && doc_uv.x > axis) {
            doc_uv.x = ping_pong_01(2.0 * axis - doc_uv.x);
        }
    } else if (mirror_mode == 3) {
        if (axis >= 0.5 && doc_uv.y > axis) {
            doc_uv.y = ping_pong_01(2.0 * axis - doc_uv.y);
        } else if (axis < 0.5 && doc_uv.y < axis) {
            doc_uv.y = ping_pong_01(2.0 * axis - doc_uv.y);
        }
    } else if (mirror_mode == 4) {
        if (axis >= 0.5 && doc_uv.y < axis) {
            doc_uv.y = ping_pong_01(2.0 * axis - doc_uv.y);
        } else if (axis < 0.5 && doc_uv.y > axis) {
            doc_uv.y = ping_pong_01(2.0 * axis - doc_uv.y);
        }
    }

    let win_span = max(u.doc_tex_window.zw, vec2<f32>(1e-6, 1e-6));
    let raw_uv = (doc_uv - u.doc_tex_window.xy) / win_span;
    let in_window = raw_uv.x >= 0.0 && raw_uv.y >= 0.0 && raw_uv.x <= 1.0 && raw_uv.y <= 1.0;
    let tex_uv = clamp(raw_uv, vec2<f32>(0.0), vec2<f32>(1.0));
    let sampled = select(vec4<f32>(0.0, 0.0, 0.0, 0.0), textureSampleLevel(doc_tex, doc_sampler, tex_uv, 0.0), in_window);

    var col = sampled.rgb;

    // 120 FPS GPU Color Blindness Simulation (Viénot et al. 1999, exact match to upstream proof_sim::dichromat)
    if (u.preview_flags.x > 0.5) {
        let lin = vec3<f32>(
            select(pow((col.r + 0.055) / 1.055, 2.4), col.r / 12.92, col.r <= 0.04045),
            select(pow((col.g + 0.055) / 1.055, 2.4), col.g / 12.92, col.g <= 0.04045),
            select(pow((col.b + 0.055) / 1.055, 2.4), col.b / 12.92, col.b <= 0.04045)
        );
        let v = lin * 0.992052 + vec3<f32>(0.003974);
        let l = 17.8824 * v.r + 43.5161 * v.g + 4.11935 * v.b;
        let m = 3.45565 * v.r + 27.1554 * v.g + 3.86714 * v.b;
        let s = 0.0299566 * v.r + 0.184309 * v.g + 1.46709 * v.b;
        var l2 = l;
        var m2 = m;
        if (u.preview_flags.x < 1.5) {
            // Protanopia (L-cone deficiency)
            l2 = 2.02344 * m - 2.52581 * s;
        } else {
            // Deuteranopia (M-cone deficiency)
            m2 = 0.494207 * l + 1.24827 * s;
        }
        let sim_lin = clamp(vec3<f32>(
            0.08094445 * l2 - 0.13050441 * m2 + 0.11672107 * s,
            -0.010248533 * l2 + 0.054019327 * m2 - 0.11361471 * s,
            -0.000365297 * l2 - 0.0041216147 * m2 + 0.6935114 * s
        ), vec3<f32>(0.0), vec3<f32>(1.0));
        col = vec3<f32>(
            select(1.055 * pow(sim_lin.r, 1.0 / 2.4) - 0.055, sim_lin.r * 12.92, sim_lin.r <= 0.0031308),
            select(1.055 * pow(sim_lin.g, 1.0 / 2.4) - 0.055, sim_lin.g * 12.92, sim_lin.g <= 0.0031308),
            select(1.055 * pow(sim_lin.b, 1.0 / 2.4) - 0.055, sim_lin.b * 12.92, sim_lin.b <= 0.0031308)
        );
    }

    var rgb = mix(checker, col, sampled.a);

    // 60 FPS GPU-native pixel-exact Selection Mask Overlay + Quick Mask Rubylith Overlay
    if (u.sel_info.x > 0.5) {
        let sel_m = textureSampleLevel(sel_tex, doc_sampler, doc_uv, 0.0).r;
        if (u.sel_info.w > 0.5) {
            // Quick Mask Mode: Photoshop-style rubylith red overlay over masked areas
            let mask_cov = clamp(1.0 - sel_m, 0.0, 1.0);
            if (mask_cov > 0.02) {
                rgb = mix(rgb, vec3<f32>(0.96, 0.14, 0.24), 0.48 * mask_cov);
            }
        } else {
            let sel_step = vec2<f32>(1.0, 1.0) / max(u.sel_info.yz, vec2<f32>(1.0, 1.0));
            let m_l = textureSampleLevel(sel_tex, doc_sampler, clamp(doc_uv - vec2<f32>(sel_step.x, 0.0), vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).r;
            let m_r = textureSampleLevel(sel_tex, doc_sampler, clamp(doc_uv + vec2<f32>(sel_step.x, 0.0), vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).r;
            let m_u = textureSampleLevel(sel_tex, doc_sampler, clamp(doc_uv - vec2<f32>(0.0, sel_step.y), vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).r;
            let m_d = textureSampleLevel(sel_tex, doc_sampler, clamp(doc_uv + vec2<f32>(0.0, sel_step.y), vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).r;
            let is_in = sel_m > 0.35;
            let is_edge = is_in && (m_l <= 0.35 || m_r <= 0.35 || m_u <= 0.35 || m_d <= 0.35);
            if (is_edge) {
                let stripe = (i32(floor(in.screen_px.x + in.screen_px.y)) / 5) & 1;
                rgb = select(vec3<f32>(0.05, 0.08, 0.14), vec3<f32>(1.0, 1.0, 1.0), stripe == 0);
            } else if (is_in) {
                rgb = mix(rgb, vec3<f32>(0.22, 0.62, 1.0), 0.30 * sel_m);
            }
        }
    }

    return vec4<f32>(rgb, 1.0);
}
