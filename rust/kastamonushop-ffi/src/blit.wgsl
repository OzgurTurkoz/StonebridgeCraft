// StonebridgeCraft — Hardware-accelerated Canvas Blit & 60 FPS GPU Preview Shader (WGSL)
// Zero-lag GPU blit with 4-level Mipmap LOD, Impasto Sobel Emboss, Display-P3, and IGN Dither.

struct ViewportUniforms {
    // [canvas_width, canvas_height, doc_width, doc_height]
    dims: vec4<f32>,
    // [pan_x, pan_y, zoom, rotation_rad]
    camera: vec4<f32>,
    // [checker_size_px, bg_r, bg_g, bg_b]
    style: vec4<f32>,
    // [unused, unused, flip_x, flip_y]
    preview: vec4<f32>,
    // [color_blindness_mode (0=off, 1=protanopia, 2=deuteranopia), has_overview (0/1), impasto_tex_w, impasto_tex_h]
    preview_flags: vec4<f32>,
    // [has_selection (0/1), sel_tex_w, sel_tex_h, is_quick_mask (0/1)]
    sel_info: vec4<f32>,
    // [origin_u, origin_v, span_u, span_v] for GPU viewport windowing on giant docs (> max_dim)
    doc_tex_window: vec4<f32>,
    // [color_space_mode (0=sRGB, 1=Display-P3), max_mip_level, 0u, 0u]
    color_space_flags: vec4<u32>,
    // [impasto_strength, impasto_gloss, light_dx, light_dy]
    impasto_info: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> u: ViewportUniforms;

@group(0) @binding(1)
var doc_tex: texture_2d<f32>;

@group(0) @binding(2)
var doc_sampler: sampler;

@group(0) @binding(3)
var sel_tex: texture_2d<f32>;

@group(0) @binding(4)
var overview_tex: texture_2d<f32>;

@group(0) @binding(5)
var impasto_tex: texture_2d<f32>;

struct VertexOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) screen_px: vec2<f32>,
};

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

fn ign_noise(px: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(px, vec2<f32>(0.06711056, 0.00583715))));
}

fn srgb_to_lin_vec3(c: vec3<f32>) -> vec3<f32> {
    let cl = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec3<f32>(
        select(pow((cl.r + 0.055) / 1.055, 2.4), cl.r / 12.92, cl.r <= 0.04045),
        select(pow((cl.g + 0.055) / 1.055, 2.4), cl.g / 12.92, cl.g <= 0.04045),
        select(pow((cl.b + 0.055) / 1.055, 2.4), cl.b / 12.92, cl.b <= 0.04045),
    );
}

fn lin_to_srgb_vec3(c: vec3<f32>) -> vec3<f32> {
    let cl = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec3<f32>(
        select(1.055 * pow(cl.r, 1.0 / 2.4) - 0.055, cl.r * 12.92, cl.r <= 0.0031308),
        select(1.055 * pow(cl.g, 1.0 / 2.4) - 0.055, cl.g * 12.92, cl.g <= 0.0031308),
        select(1.055 * pow(cl.b, 1.0 / 2.4) - 0.055, cl.b * 12.92, cl.b <= 0.0031308),
    );
}

fn linear_srgb_to_display_p3(rgb: vec3<f32>) -> vec3<f32> {
    let r = 0.8224621 * rgb.r + 0.1775380 * rgb.g;
    let g = 0.0331941 * rgb.r + 0.9668058 * rgb.g;
    let b = 0.0170827 * rgb.r + 0.0723974 * rgb.g + 0.9105199 * rgb.b;
    return clamp(vec3<f32>(r, g, b), vec3<f32>(0.0), vec3<f32>(1.0));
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

    let win_span = max(u.doc_tex_window.zw, vec2<f32>(1e-6, 1e-6));
    let raw_uv = (doc_uv - u.doc_tex_window.xy) / win_span;
    let in_window = raw_uv.x >= 0.0 && raw_uv.y >= 0.0 && raw_uv.x <= 1.0 && raw_uv.y <= 1.0;
    let tex_uv = clamp(raw_uv, vec2<f32>(0.0), vec2<f32>(1.0));
    let max_mip = f32(u.color_space_flags.y);
    let lod = select(0.0, clamp(-log2(zoom), 0.0, max_mip), zoom < 0.85 && max_mip > 0.0);
    let fallback_col = select(vec4<f32>(0.0, 0.0, 0.0, 0.0), textureSampleLevel(overview_tex, doc_sampler, doc_uv, 0.0), u.preview_flags.y > 0.5);
    let sampled = select(fallback_col, textureSampleLevel(doc_tex, doc_sampler, tex_uv, lod), in_window);

    var col = sampled.rgb;

    // Multi-Channel Impasto 3x3 Sobel normal embossing when active
    if (u.impasto_info.x > 0.001 && u.preview_flags.z > 1.0 && u.preview_flags.w > 1.0) {
        let step_uv = vec2<f32>(1.0, 1.0) / vec2<f32>(u.preview_flags.z, u.preview_flags.w);
        let h_tl = textureSampleLevel(impasto_tex, doc_sampler, clamp(doc_uv + vec2<f32>(-step_uv.x, -step_uv.y), vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).r;
        let h_t  = textureSampleLevel(impasto_tex, doc_sampler, clamp(doc_uv + vec2<f32>(0.0,        -step_uv.y), vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).r;
        let h_tr = textureSampleLevel(impasto_tex, doc_sampler, clamp(doc_uv + vec2<f32>( step_uv.x, -step_uv.y), vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).r;
        let h_l  = textureSampleLevel(impasto_tex, doc_sampler, clamp(doc_uv + vec2<f32>(-step_uv.x,  0.0),       vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).r;
        let h_r  = textureSampleLevel(impasto_tex, doc_sampler, clamp(doc_uv + vec2<f32>( step_uv.x,  0.0),       vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).r;
        let h_bl = textureSampleLevel(impasto_tex, doc_sampler, clamp(doc_uv + vec2<f32>(-step_uv.x,  step_uv.y), vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).r;
        let h_b  = textureSampleLevel(impasto_tex, doc_sampler, clamp(doc_uv + vec2<f32>(0.0,         step_uv.y), vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).r;
        let h_br = textureSampleLevel(impasto_tex, doc_sampler, clamp(doc_uv + vec2<f32>( step_uv.x,  step_uv.y), vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).r;
        let gx = (h_tr + 2.0 * h_r + h_br) - (h_tl + 2.0 * h_l + h_bl);
        let gy = (h_bl + 2.0 * h_b + h_br) - (h_tl + 2.0 * h_t + h_tr);
        let strength = u.impasto_info.x * 4.5;
        let nrm = normalize(vec3<f32>(-gx * strength, -gy * strength, 1.0));
        let light_dir = normalize(vec3<f32>(u.impasto_info.z, u.impasto_info.w, 0.72));
        let ndotl = clamp(dot(nrm, light_dir), 0.25, 1.25);
        let half_v = normalize(light_dir + vec3<f32>(0.0, 0.0, 1.0));
        let spec = pow(max(dot(nrm, half_v), 0.0), 28.0) * u.impasto_info.y * 0.35;
        col = clamp(col * mix(1.0, ndotl, 0.45) + vec3<f32>(spec), vec3<f32>(0.0), vec3<f32>(1.0));
    }

    // 120 FPS GPU Color Blindness Simulation (Viénot et al. 1999, exact match to upstream proof_sim::dichromat)
    if (u.preview_flags.x > 0.5) {
        let lin = srgb_to_lin_vec3(col);
        let v = lin * 0.992052 + vec3<f32>(0.003974);
        let l = 17.8824 * v.r + 43.5161 * v.g + 4.11935 * v.b;
        let m = 3.45565 * v.r + 27.1554 * v.g + 3.86714 * v.b;
        let s = 0.0299566 * v.r + 0.184309 * v.g + 1.46709 * v.b;
        var l2 = l;
        var m2 = m;
        if (u.preview_flags.x < 1.5) {
            l2 = 2.02344 * m - 2.52581 * s;
        } else {
            m2 = 0.494207 * l + 1.24827 * s;
        }
        let sim_lin = clamp(vec3<f32>(
            0.08094445 * l2 - 0.13050441 * m2 + 0.11672107 * s,
            -0.010248533 * l2 + 0.054019327 * m2 - 0.11361471 * s,
            -0.000365297 * l2 - 0.0041216147 * m2 + 0.6935114 * s
        ), vec3<f32>(0.0), vec3<f32>(1.0));
        col = lin_to_srgb_vec3(sim_lin);
    }

    var rgb = mix(checker, col, sampled.a);

    // 60 FPS GPU-native pixel-exact Selection Mask Overlay + Quick Mask Rubylith Overlay
    if (u.sel_info.x > 0.5) {
        let sel_m = textureSampleLevel(sel_tex, doc_sampler, doc_uv, 0.0).r;
        if (u.sel_info.w > 0.5) {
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

    // Display-P3 wide color gamut live conversion (when surface supports wide gamut)
    if (u.color_space_flags.x == 1u) {
        rgb = lin_to_srgb_vec3(linear_srgb_to_display_p3(srgb_to_lin_vec3(rgb)));
    }

    let n1 = ign_noise(in.screen_px.xy);
    let n2 = ign_noise(in.screen_px.xy + vec2<f32>(17.0, 31.0));
    let dither = (n1 + n2 - 1.0) / 255.0;
    let dithered_rgb = clamp(rgb + vec3<f32>(dither), vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(dithered_rgb, 1.0);
}
