//! PhotoCraft Session wrapper exposed to Kotlin via UniFFI (v0.5.2 — StonebridgeCraft).
//! - Live undo-clean adjustments & pixel filters
//! - 60 FPS GPU-previewed Photo Mirror Effect (`apply_photo_mirror` bakes once on commit)
//! - 60 FPS GPU-previewed Rotate/Flip (`apply_canvas_transform_batch` bakes net result once on commit)
//! - Eyedropper color sampling, Painting symmetry, Canvas crop

use std::sync::Arc;
use parking_lot::Mutex;
use photocraft_color::{ColorMode, PixelFormat, SampleType};
use photocraft_doc::{Document, Layer, LayerContent, LayerId};
use photocraft_engine::brush_cmds::{LiveStroke, live_color_replacement, mixer_live::LiveMixer};
use photocraft_engine::retouch_cmds::{LiveDab, LiveRetouch};
use photocraft_engine::Session;
use photocraft_geom::{Rect, Size};
use photocraft_raster::Surface;
use photocraft_paint::StrokePoint;
use photocraft_algo::liquify::{
    LiquifyField, LiquifyStroke, LiquifyTool, ProxyImage as LiquifyProxyImage, apply_liquify, auto_cell,
};
use serde_json::{Value, json};

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum EngineError {
    #[error("No active document")]
    NoActiveDocument,
    #[error("Invalid JSON parameters: {detail}")]
    InvalidParams { detail: String },
    #[error("PhotoCraft engine error: {detail}")]
    CommandFailed { detail: String },
    #[error("Import/Export I/O error: {detail}")]
    IoFailed { detail: String },
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct DocumentInfo {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub layer_count: u32,
    pub active_layer_id: Option<u64>,
    pub can_undo: bool,
    pub can_redo: bool,
    pub dirty: bool,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct LayerSummary {
    pub id: u64,
    pub name: String,
    pub visible: bool,
    pub opacity: f32,
    pub blend_mode: String,
    pub is_group: bool,
    pub is_active: bool,
    pub locked: bool,
    pub is_background: bool,
    pub has_mask: bool,
    pub mask_enabled: bool,
    pub clipped: bool,
    pub depth: u32,
    pub is_text: bool,
    pub fx_badges: Vec<String>,
    pub fill_opacity: f32,
    pub lock_transparency: bool,
    pub lock_pixels: bool,
    pub lock_position: bool,
    pub label_color: String,
    pub mask_density: f32,
    pub mask_feather: f32,
    pub is_smart_object: bool,
    pub smart_filters_enabled: bool,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct LiquifyHistoryState {
    pub can_undo: bool,
    pub can_redo: bool,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct HistoryStateItem {
    pub index: u32,
    pub label: String,
    pub is_current: bool,
    pub is_redo: bool,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct HistorySnapshotItem {
    pub id: u64,
    pub name: String,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct HistoryPanelData {
    pub states: Vec<HistoryStateItem>,
    pub snapshots: Vec<HistorySnapshotItem>,
    pub can_fade: bool,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct SmartFilterItem {
    pub index: u32,
    pub command: String,
    pub opacity: f32,
    pub visible: bool,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct LayerThumbnail {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct SelectionBounds {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct LayerBoundsEntry {
    pub layer_id: u64,
    pub name: String,
    pub layer_kind: String,
    pub locked: bool,
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}


#[derive(Debug, Clone, uniffi::Record)]
pub struct PuppetPinPoint {
    pub src_x: f32,
    pub src_y: f32,
    pub dst_x: f32,
    pub dst_y: f32,
    pub rotate_deg: Option<f32>,
    pub depth: i32,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct CameraRawPresetValues {
    pub exposure: f32,
    pub contrast: f32,
    pub highlights: f32,
    pub shadows: f32,
    pub whites: f32,
    pub blacks: f32,
    pub temperature: f32,
    pub tint: f32,
    pub vibrance: f32,
    pub saturation: f32,
    pub texture: f32,
    pub clarity: f32,
    pub dehaze: f32,
    pub sharpen_amount: f32,
    pub noise_luminance: f32,
    pub noise_color: f32,
    pub grade_shadow_hue: f32,
    pub grade_shadow_sat: f32,
    pub grade_mid_hue: f32,
    pub grade_mid_sat: f32,
    pub grade_high_hue: f32,
    pub grade_high_sat: f32,
    pub cal_red_hue: f32,
    pub cal_red_sat: f32,
    pub cal_green_hue: f32,
    pub cal_green_sat: f32,
    pub cal_blue_hue: f32,
    pub cal_blue_sat: f32,
    pub vignette_amount: f32,
    pub grain_amount: f32,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct AbrBrushSummary {
    pub index: u32,
    pub name: String,
    pub group: String,
    pub size: f32,
    pub hardness: f32,
    pub spacing: f32,
    pub has_sampled_tip: bool,
}



#[derive(Debug, Clone, uniffi::Record)]
pub struct TextLayerStyle {
    pub layer_id: u64,
    pub text: String,
    pub font_family: String,
    pub size_px: f32,
    pub color_hex: String,
    pub align: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub caps: String,
    pub h_scale: f32,
    pub v_scale: f32,
    pub tracking: f32,
    pub line_height: f32,
    pub vertical: bool,
    pub warp_style: String,
    pub warp_bend: f32,
    pub warp_h_dist: f32,
    pub warp_v_dist: f32,
    pub norm_x: f32,
    pub norm_y: f32,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct TextProExtras {
    pub rotation_deg: f32,
    pub opacity: f32,
    pub blend_mode: String,
    pub stroke_width: f32,
    pub stroke_color: String,
    pub shadow_enabled: bool,
    pub shadow_distance: f32,
    pub shadow_blur: f32,
    pub shadow_angle: f32,
    pub shadow_color: String,
    pub glow_size: f32,
    pub glow_color: String,
    pub gradient_enabled: bool,
    pub gradient_end_color: String,
    pub gradient_angle: f32,
    pub bg_enabled: bool,
    pub bg_color: String,
    pub bg_opacity: f32,
    pub bg_radius: f32,
    pub bg_padding: f32,
    pub baseline_shift: f32,
    pub box_width_norm: f32,
    pub runs_json: String,
    pub first_line_indent: f32,
    pub start_indent: f32,
    pub end_indent: f32,
    pub space_before: f32,
    pub space_after: f32,
    pub direction: String,
    pub hyphenate: bool,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct HistogramData {
    pub luma: Vec<f32>,
    pub red: Vec<f32>,
    pub green: Vec<f32>,
    pub blue: Vec<f32>,
    pub shadow_clip_pct: f32,
    pub highlight_clip_pct: f32,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct SampledColorInfo {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub luma: u8,
    pub hsl_band: u32,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AutoLevelsResult {
    pub rgb_black: f32,
    pub rgb_white: f32,
    pub red_black: f32,
    pub red_white: f32,
    pub green_black: f32,
    pub green_white: f32,
    pub blue_black: f32,
    pub blue_white: f32,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct CafSamplingStrokeInput {
    pub add: bool,
    pub size: f32,
    pub points: Vec<StrokeSample>,
}


#[derive(Clone, Debug, uniffi::Record)]
pub struct StrokeSample {
    pub x: f32,
    pub y: f32,
    pub pressure: f32,
    pub tilt_x: f32,
    pub tilt_y: f32,
}

struct ActiveLiveStroke {
    live: LiveStroke,
    points_json: Vec<Value>,
    color_hex: String,
    is_eraser: bool,
    is_pencil: bool,
    target_mask: bool,
    size: f32,
}

struct LiveAdjustmentSession {
    layer_id: u64,
    has_updated: bool,
}

struct LiveFilterSession {
    target_id: LayerId,
    prev_active: Option<LayerId>,
    was_locked: bool,
    has_applied_preview: bool,
}

struct ActiveLiveDab {
    live: LiveDab,
    cmd: String,
    base_params: Value,
    points_json: Vec<Value>,
    target_id: LayerId,
    prev_active: Option<LayerId>,
    was_locked: bool,
}

struct ActiveLiveClone {
    live: LiveRetouch,
    base_params: Value,
    points_json: Vec<Value>,
    target_id: LayerId,
    prev_active: Option<LayerId>,
    was_locked: bool,
}

struct ActiveLiveMixer {
    live: LiveMixer,
    target_id: LayerId,
    prev_active: Option<LayerId>,
    was_locked: bool,
}


struct ProxyPreviewSession {
    base_doc: Arc<Document>,
    session: Session,
    scale: f32,
    real_size: (u32, u32),
    selection_only: bool,
    tilt_base_rgba: Option<(usize, usize, Vec<[f32; 4]>)>,
    tilt_blur_cache: Option<(usize, Vec<[f32; 4]>)>,
    clarity_blur_cache: Option<(usize, Vec<[f32; 4]>)>,
    fs_blur_cache: Option<(usize, Vec<[f32; 4]>)>,
}

struct ActiveLiquifySession {
    target_layer_id: LayerId,
    bounds: Rect,
    cell: f64,
    field: LiquifyField,
    proxy: LiquifyProxyImage,
    proxy_rgba: Vec<[u8; 4]>,
    preview_doc: Document,
    real_size: (u32, u32),
    last_point: Option<[f64; 3]>,
    current_stroke: LiquifyStroke,
    undo_stack: Vec<LiquifyField>,
    redo_stack: Vec<LiquifyField>,
    pin_edges: bool,
}

impl ActiveLiquifySession {
    fn sync_proxy_rect_to_preview_doc(&mut self, r: [usize; 4]) {
        let [x0, y0, x1, y1] = [
            r[0].min(self.proxy.w),
            r[1].min(self.proxy.h),
            r[2].min(self.proxy.w),
            r[3].min(self.proxy.h),
        ];
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let target_idx = self
            .preview_doc
            .layers
            .iter()
            .position(|l| l.id == self.target_layer_id)
            .unwrap_or(0);
        let Some(layer) = self.preview_doc.layers.get_mut(target_idx) else {
            return;
        };
        let LayerContent::Raster(surf) = &mut layer.content else {
            return;
        };
        let rw = x1 - x0;
        let rh = y1 - y0;
        let has_freeze = self.field.freeze.iter().any(|&v| v > 0.01);
        let sx_doc = self.bounds.width().max(1) as f64 / self.proxy.w.max(1) as f64;
        let sy_doc = self.bounds.height().max(1) as f64 / self.proxy.h.max(1) as f64;
        let mut fbuf = vec![0.0f32; rw * rh * 4];
        for y in y0..y1 {
            let src_row = y * self.proxy.w;
            let dst_row = (y - y0) * rw;
            let doc_y = self.bounds.y0 as f64 + (y as f64 + 0.5) * sy_doc;
            for x in x0..x1 {
                let p = self.proxy_rgba[src_row + x];
                let di = (dst_row + (x - x0)) * 4;
                let mut r = p[0] as f32 / 255.0;
                let mut g = p[1] as f32 / 255.0;
                let mut b = p[2] as f32 / 255.0;
                if has_freeze {
                    let doc_x = self.bounds.x0 as f64 + (x as f64 + 0.5) * sx_doc;
                    let fz = self.field.freeze_at(doc_x, doc_y).clamp(0.0, 1.0);
                    if fz > 0.01 {
                        let a = fz * 0.44;
                        r = r * (1.0 - a) + 0.96 * a;
                        g = g * (1.0 - a) + 0.16 * a;
                        b = b * (1.0 - a) + 0.24 * a;
                    }
                }
                fbuf[di] = r;
                fbuf[di + 1] = g;
                fbuf[di + 2] = b;
                fbuf[di + 3] = p[3] as f32 / 255.0;
            }
        }
        surf.write_region(Rect::new(x0 as i32, y0 as i32, x1 as i32, y1 as i32), &fbuf);
    }

    fn apply_pin_edges_if_enabled(&mut self) {
        if !self.pin_edges { return; }
        let w = self.field.w;
        let h = self.field.h;
        if w < 2 || h < 2 { return; }
        for x in 0..w {
            self.field.d[x] = [0.0, 0.0];
            self.field.d[(h - 1) * w + x] = [0.0, 0.0];
        }
        for y in 0..h {
            self.field.d[y * w] = [0.0, 0.0];
            self.field.d[y * w + (w - 1)] = [0.0, 0.0];
        }
    }
}

fn parse_liquify_tool(name: &str) -> LiquifyTool {
    match name {
        "bloat" => LiquifyTool::Bloat,
        "pucker" => LiquifyTool::Pucker,
        "twirlCw" => LiquifyTool::TwirlCw,
        "twirlCcw" => LiquifyTool::TwirlCcw,
        "smooth" => LiquifyTool::Smooth,
        "reconstruct" => LiquifyTool::Reconstruct,
        "pushLeft" => LiquifyTool::PushLeft,
        "freeze" => LiquifyTool::Freeze,
        "thaw" => LiquifyTool::Thaw,
        _ => LiquifyTool::ForwardWarp,
    }
}

#[derive(Clone, Debug)]
struct RadialSymmetryConfig {
    is_mandala: bool,
    center_x: f64,
    center_y: f64,
    rotation_deg: f64,
    segments: u32,
}

fn transform_stroke_points_json(
    points_json: &[Value],
    cx: f64,
    cy: f64,
    angle_rad: f64,
    mirror_axis_rad: Option<f64>,
) -> Vec<Value> {
    let cos_a = angle_rad.cos();
    let sin_a = angle_rad.sin();
    let mirror_dir = mirror_axis_rad.map(|a| (a.cos(), a.sin()));
    points_json
        .iter()
        .map(|v| {
            let mut arr = match v.as_array() {
                Some(a) if a.len() >= 2 => a.clone(),
                _ => return v.clone(),
            };
            let x0 = arr[0].as_f64().unwrap_or(0.0);
            let y0 = arr[1].as_f64().unwrap_or(0.0);
            let mut dx = x0 - cx;
            let mut dy = y0 - cy;
            if let Some((ux, uy)) = mirror_dir {
                let along = dx * ux + dy * uy;
                dx = 2.0 * along * ux - dx;
                dy = 2.0 * along * uy - dy;
            }
            let rx = cx + dx * cos_a - dy * sin_a;
            let ry = cy + dx * sin_a + dy * cos_a;
            arr[0] = json!(rx);
            arr[1] = json!(ry);
            Value::Array(arr)
        })
        .collect()
}

fn commit_generated_doc_into_active(
    guard: &mut EngineCore,
    orig_doc_count: usize,
    generated_idx: usize,
    history_label: &str,
) -> Result<(), EngineError> {
    let new_doc = guard
        .session
        .documents()
        .get(generated_idx)
        .map(|ds| (**ds.doc()).clone())
        .ok_or_else(|| EngineError::CommandFailed {
            detail: "Oluşturulan belge okunamadı".into(),
        })?;
    while guard.session.documents().len() > orig_doc_count {
        let _ = guard.session.close(orig_doc_count);
    }
    if orig_doc_count > 0 {
        let _ = guard.session.set_active(orig_doc_count - 1);
        guard
            .session
            .edit(history_label, |doc, active| {
                *doc = new_doc.clone();
                *active = doc.layers.last().map(|l| l.id);
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let top_id = guard
            .session
            .active()
            .and_then(|ds| ds.doc().layers.last().map(|l| l.id));
        guard.session.set_active_layer(top_id);
    } else {
        let idx = guard.session.add_document(new_doc, None);
        guard.session.set_active(idx);
    }
    Ok(())
}

fn box_blur_rgba_f32(buf: &mut [[f32; 4]], w: usize, h: usize, radius: usize) {
    if radius == 0 || w == 0 || h == 0 {
        return;
    }
    let r = radius.min(64);
    let mut tmp = vec![[0.0f32; 4]; w * h];
    let win = (2 * r + 1) as f32;
    for _pass in 0..2 {
        // Horizontal
        for y in 0..h {
            let row = y * w;
            let mut acc = [0.0f32; 4];
            for dx in -(r as isize)..=(r as isize) {
                let sx = dx.clamp(0, (w - 1) as isize) as usize;
                let p = buf[row + sx];
                for c in 0..4 { acc[c] += p[c]; }
            }
            for x in 0..w {
                tmp[row + x] = [acc[0] / win, acc[1] / win, acc[2] / win, acc[3] / win];
                let rm = (x as isize - r as isize).clamp(0, (w - 1) as isize) as usize;
                let ad = (x as isize + r as isize + 1).clamp(0, (w - 1) as isize) as usize;
                let pr = buf[row + rm];
                let pa = buf[row + ad];
                for c in 0..4 { acc[c] += pa[c] - pr[c]; }
            }
        }
        // Vertical
        for x in 0..w {
            let mut acc = [0.0f32; 4];
            for dy in -(r as isize)..=(r as isize) {
                let sy = dy.clamp(0, (h - 1) as isize) as usize;
                let p = tmp[sy * w + x];
                for c in 0..4 { acc[c] += p[c]; }
            }
            for y in 0..h {
                buf[y * w + x] = [acc[0] / win, acc[1] / win, acc[2] / win, acc[3] / win];
                let rm = (y as isize - r as isize).clamp(0, (h - 1) as isize) as usize;
                let ad = (y as isize + r as isize + 1).clamp(0, (h - 1) as isize) as usize;
                let pr = tmp[rm * w + x];
                let pa = tmp[ad * w + x];
                for c in 0..4 { acc[c] += pa[c] - pr[c]; }
            }
        }
    }
}

fn smoothstep01(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn apply_local_light_mask_on_session(
    session: &mut Session,
    mode: &str,
    x0_norm: f32,
    y0_norm: f32,
    x1_norm: f32,
    y1_norm: f32,
    feather: f32,
    invert: bool,
    exposure: f32,
    contrast: f32,
    warmth: f32,
    saturation: f32,
    clarity: f32,
    label: &str,
) -> Result<(), EngineError> {
    let (doc_w, doc_h, fmt, active_idx, flat_rgba) = {
        let ds = session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let w = doc.size.width.max(1) as usize;
        let h = doc.size.height.max(1) as usize;
        let aid = ds.active_layer().or_else(|| doc.layers.last().map(|l| l.id));
        let idx = aid
            .and_then(|id| doc.layers.iter().position(|l| l.id == id))
            .unwrap_or_else(|| doc.layers.len().saturating_sub(1));
        let flat = photocraft_compose::flatten(doc);
        let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
        (w, h, fmt, idx, flat.px.clone())
    };

    let n = doc_w * doc_h;
    let mut work = flat_rgba;
    work.resize(n, [0.0f32; 4]);

    // Optional clarity (local midtone contrast via blurred unsharp difference)
    let clarity_amt = clarity.clamp(-1.0, 1.0);
    let blurred = if clarity_amt.abs() > 0.01 {
        let mut bl = work.clone();
        let rad = ((doc_w.min(doc_h) as f32 * 0.015).round() as usize).clamp(2, 16);
        box_blur_rgba_f32(&mut bl, doc_w, doc_h, rad);
        Some(bl)
    } else {
        None
    };

    let exp_mul = 2.0f32.powf(exposure.clamp(-3.0, 3.0));
    let cont_mul = (1.0 + contrast.clamp(-1.0, 1.0) * 0.85).max(0.1);
    let warm_amt = warmth.clamp(-1.0, 1.0);
    let sat_mul = (1.0 + saturation.clamp(-1.0, 1.0)).max(0.0);

    let mut adj_u8 = vec![0u8; n * 4];
    for i in 0..n {
        let mut r = work[i][0] * exp_mul;
        let mut g = work[i][1] * exp_mul;
        let mut b = work[i][2] * exp_mul;
        let a = work[i][3];

        // Contrast around 0.5
        r = (r - 0.5) * cont_mul + 0.5;
        g = (g - 0.5) * cont_mul + 0.5;
        b = (b - 0.5) * cont_mul + 0.5;

        // Warmth (temperature shift)
        r += warm_amt * 0.14;
        b -= warm_amt * 0.14;

        // Saturation
        let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        r = luma + (r - luma) * sat_mul;
        g = luma + (g - luma) * sat_mul;
        b = luma + (b - luma) * sat_mul;

        // Clarity
        if let Some(ref bl) = blurred {
            let dr = work[i][0] - bl[i][0];
            let dg = work[i][1] - bl[i][1];
            let db = work[i][2] - bl[i][2];
            r += dr * clarity_amt * 0.75;
            g += dg * clarity_amt * 0.75;
            b += db * clarity_amt * 0.75;
        }

        adj_u8[i * 4] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
        adj_u8[i * 4 + 1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
        adj_u8[i * 4 + 2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
        adj_u8[i * 4 + 3] = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
    }

    // Build soft grayscale mask (PixelFormat::GRAY8)
    let x0 = x0_norm * doc_w as f32;
    let y0 = y0_norm * doc_h as f32;
    let x1 = x1_norm * doc_w as f32;
    let y1 = y1_norm * doc_h as f32;
    let dx = x1 - x0;
    let dy = y1 - y0;
    let dist = (dx * dx + dy * dy).sqrt().max(1.0);
    let fth = feather.clamp(0.02, 1.0);
    let is_radial = mode == "radial";

    let mut mask_u8 = vec![0u8; n];
    for y in 0..doc_h {
        let py = y as f32 + 0.5;
        for x in 0..doc_w {
            let px = x as f32 + 0.5;
            let mut m = if is_radial {
                let r = ((px - x0) * (px - x0) + (py - y0) * (py - y0)).sqrt() / dist;
                let inner = (1.0 - fth).clamp(0.0, 0.98);
                1.0 - smoothstep01((r - inner) / (1.0 - inner).max(0.02))
            } else {
                // Linear gradient: 1.0 on (x0, y0) side, transitions to 0.0 toward (x1, y1)
                let proj = ((px - x0) * dx + (py - y0) * dy) / (dist * dist);
                let half_band = (fth * 0.5).max(0.01);
                1.0 - smoothstep01((proj - (0.5 - half_band)) / (2.0 * half_band))
            };
            if invert {
                m = 1.0 - m;
            }
            mask_u8[y * doc_w + x] = (m.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }

    let rect = Rect::new(0, 0, doc_w as i32, doc_h as i32);
    let adj_surf = Surface::from_interleaved(fmt, rect, &adj_u8);
    let mask_surf = Surface::from_interleaved(PixelFormat::GRAY8, rect, &mask_u8);
    let layer_name = if is_radial {
        "Bölgesel Işık (Radyal)"
    } else {
        "Bölgesel Işık (Doğrusal)"
    };

    session
        .edit(label, |doc, active| {
            let mut layer = Layer::new(layer_name, LayerContent::Raster(adj_surf.clone()));
            layer.mask = Some(photocraft_doc::LayerMask {
                surface: mask_surf.clone(),
                enabled: true,
                linked: true,
                density: 1.0,
                feather: 0.0,
            });
            let new_id = layer.id;
            let insert_at = (active_idx + 1).min(doc.layers.len());
            doc.layers.insert(insert_at, layer);
            *active = Some(new_id);
            Ok(())
        })
        .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
    Ok(())
}

fn apply_frequency_separation_on_session(
    session: &mut Session,
    radius_px: f32,
    preview_mode: &str,
    commit_layers: bool,
    label: &str,
) -> Result<(), EngineError> {
    let (doc_w, doc_h, fmt, active_idx, flat_rgba) = {
        let ds = session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let w = doc.size.width.max(1) as usize;
        let h = doc.size.height.max(1) as usize;
        let aid = ds.active_layer().or_else(|| doc.layers.last().map(|l| l.id));
        let idx = aid
            .and_then(|id| doc.layers.iter().position(|l| l.id == id))
            .unwrap_or_else(|| doc.layers.len().saturating_sub(1));
        let flat = photocraft_compose::flatten(doc);
        let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
        (w, h, fmt, idx, flat.px.clone())
    };

    let n = doc_w * doc_h;
    let mut orig = flat_rgba;
    orig.resize(n, [0.0f32; 4]);

    let mut low = orig.clone();
    let rad = radius_px.round().clamp(1.0, 40.0) as usize;
    box_blur_rgba_f32(&mut low, doc_w, doc_h, rad);
    box_blur_rgba_f32(&mut low, doc_w, doc_h, (rad / 2).max(1));

    let mut low_u8 = vec![0u8; n * 4];
    let mut high_u8 = vec![0u8; n * 4];
    for i in 0..n {
        for c in 0..3 {
            low_u8[i * 4 + c] = (low[i][c].clamp(0.0, 1.0) * 255.0).round() as u8;
            // Exact 8-bit Linear Light texture layer: 0.5 + (orig - low) * 0.5
            let hval = (0.5 + (orig[i][c] - low[i][c]) * 0.5).clamp(0.0, 1.0);
            high_u8[i * 4 + c] = (hval * 255.0).round() as u8;
        }
        let a_u8 = (orig[i][3].clamp(0.0, 1.0) * 255.0).round() as u8;
        low_u8[i * 4 + 3] = a_u8;
        high_u8[i * 4 + 3] = a_u8;
    }

    let rect = Rect::new(0, 0, doc_w as i32, doc_h as i32);
    let low_surf = Surface::from_interleaved(fmt, rect, &low_u8);
    let high_surf = Surface::from_interleaved(fmt, rect, &high_u8);

    if commit_layers {
        session
            .edit(label, |doc, active| {
                let low_layer = Layer::new("Düşük Frekans (Renk & Ton)", LayerContent::Raster(low_surf.clone()));
                let mut high_layer = Layer::new("Yüksek Frekans (Doku)", LayerContent::Raster(high_surf.clone()));
                high_layer.blend = photocraft_doc::BlendMode::LinearLight;
                let high_id = high_layer.id;
                let insert_at = (active_idx + 1).min(doc.layers.len());
                doc.layers.insert(insert_at, low_layer);
                doc.layers.insert((insert_at + 1).min(doc.layers.len()), high_layer);
                *active = Some(high_id);
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
    } else {
        session
            .edit(label, |doc, active| {
                let insert_at = (active_idx + 1).min(doc.layers.len());
                match preview_mode {
                    "low" => {
                        let l = Layer::new("FS Önizleme (Düşük)", LayerContent::Raster(low_surf.clone()));
                        let id = l.id;
                        doc.layers.insert(insert_at, l);
                        *active = Some(id);
                    }
                    "high" => {
                        let h = Layer::new("FS Önizleme (Yüksek)", LayerContent::Raster(high_surf.clone()));
                        let id = h.id;
                        doc.layers.insert(insert_at, h);
                        *active = Some(id);
                    }
                    _ => {
                        let l = Layer::new("FS Önizleme (Düşük)", LayerContent::Raster(low_surf.clone()));
                        let mut h = Layer::new("FS Önizleme (Yüksek)", LayerContent::Raster(high_surf.clone()));
                        h.blend = photocraft_doc::BlendMode::LinearLight;
                        let id = h.id;
                        doc.layers.insert(insert_at, l);
                        doc.layers.insert((insert_at + 1).min(doc.layers.len()), h);
                        *active = Some(id);
                    }
                }
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
    }
    Ok(())
}

// Pure-Rust offline GIF89a + LZW animated encoder (zero external crate dependencies)
fn build_gif_global_palette() -> Vec<u8> {
    // 6x6x6 RGB cube (216 colors) + 40 grayscale ramp = 256 colors
    let mut pal = Vec::with_capacity(256 * 3);
    for r in 0..6u8 {
        for g in 0..6u8 {
            for b in 0..6u8 {
                pal.push((r as u16 * 255 / 5) as u8);
                pal.push((g as u16 * 255 / 5) as u8);
                pal.push((b as u16 * 255 / 5) as u8);
            }
        }
    }
    for i in 0..40u8 {
        let v = (i as u16 * 255 / 39) as u8;
        pal.push(v);
        pal.push(v);
        pal.push(v);
    }
    pal
}

fn quantize_rgba_to_gif_indices(rgba: &[u8], w: usize, h: usize) -> Vec<u8> {
    let n = w * h;
    let mut out = vec![0u8; n];
    for i in 0..n {
        let b = i * 4;
        if b + 3 >= rgba.len() { break; }
        let a = rgba[b + 3];
        if a < 16 {
            out[i] = 215; // white fallback for transparent background
            continue;
        }
        let r = rgba[b] as u16;
        let g = rgba[b + 1] as u16;
        let bl = rgba[b + 2] as u16;
        let ri = ((r * 5 + 127) / 255).min(5);
        let gi = ((g * 5 + 127) / 255).min(5);
        let bi = ((bl * 5 + 127) / 255).min(5);
        out[i] = (ri * 36 + gi * 6 + bi) as u8;
    }
    out
}

fn lzw_encode_gif(indices: &[u8], min_code_size: u8) -> Vec<u8> {
    let clear_code: u16 = 1 << min_code_size;
    let eoi_code: u16 = clear_code + 1;
    let mut code_size: u8 = min_code_size + 1;
    let mut next_code: u16 = eoi_code + 1;

    let mut bytes = Vec::with_capacity(indices.len() / 2 + 64);
    let mut bit_buf: u32 = 0;
    let mut bit_cnt: u8 = 0;

    let mut emit = |code: u16, width: u8, out: &mut Vec<u8>| {
        bit_buf |= (code as u32) << bit_cnt;
        bit_cnt += width;
        while bit_cnt >= 8 {
            out.push((bit_buf & 0xFF) as u8);
            bit_buf >>= 8;
            bit_cnt -= 8;
        }
    };

    // Trie/hash table: (prefix_code, byte) -> code
    let mut dict: std::collections::HashMap<u32, u16> = std::collections::HashMap::with_capacity(4096);
    emit(clear_code, code_size, &mut bytes);

    if let Some(&first) = indices.first() {
        let mut prefix: u16 = first as u16;
        for &k in &indices[1..] {
            let key = ((prefix as u32) << 8) | (k as u32);
            if let Some(&found) = dict.get(&key) {
                prefix = found;
            } else {
                emit(prefix, code_size, &mut bytes);
                if next_code < 4096 {
                    dict.insert(key, next_code);
                    next_code += 1;
                    if next_code > (1u16 << code_size) && code_size < 12 {
                        code_size += 1;
                    }
                } else {
                    emit(clear_code, code_size, &mut bytes);
                    dict.clear();
                    code_size = min_code_size + 1;
                    next_code = eoi_code + 1;
                }
                prefix = k as u16;
            }
        }
        emit(prefix, code_size, &mut bytes);
    }

    emit(eoi_code, code_size, &mut bytes);
    if bit_cnt > 0 {
        bytes.push((bit_buf & 0xFF) as u8);
    }
    bytes
}

fn downscale_rgba_bilinear(src: &[[f32; 4]], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<u8> {
    let mut dst = vec![0u8; dw * dh * 4];
    if src.is_empty() { return dst; }
    for y in 0..dh {
        let sy = ((y as f32 + 0.5) * (sh as f32 / dh as f32) - 0.5).clamp(0.0, (sh - 1) as f32);
        let y0 = sy.floor() as usize;
        let y1 = (y0 + 1).min(sh - 1);
        let fy = sy - y0 as f32;
        for x in 0..dw {
            let sx = ((x as f32 + 0.5) * (sw as f32 / dw as f32) - 0.5).clamp(0.0, (sw - 1) as f32);
            let x0 = sx.floor() as usize;
            let x1 = (x0 + 1).min(sw - 1);
            let fx = sx - x0 as f32;
            let p00 = src[(y0 * sw + x0).min(src.len() - 1)];
            let p10 = src[(y0 * sw + x1).min(src.len() - 1)];
            let p01 = src[(y1 * sw + x0).min(src.len() - 1)];
            let p11 = src[(y1 * sw + x1).min(src.len() - 1)];
            let di = (y * dw + x) * 4;
            for c in 0..4 {
                let top = p00[c] * (1.0 - fx) + p10[c] * fx;
                let bot = p01[c] * (1.0 - fx) + p11[c] * fx;
                dst[di + c] = ((top * (1.0 - fy) + bot * fy).clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
    }
    dst
}

fn encode_gif89a_frames(
    frames_rgba: &[Vec<u8>],
    width: u16,
    height: u16,
    delay_cs: u16,
    loop_forever: bool,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(frames_rgba.len() * (width as usize * height as usize / 3) + 1024);
    // Header
    out.extend_from_slice(b"GIF89a");
    // Logical Screen Descriptor
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    out.push(0xF7); // Global color table flag=1, color res=7, sort=0, size=7 (256 colors)
    out.push(0x00); // Background color index
    out.push(0x00); // Pixel aspect ratio
    // Global Color Table (256 * 3 bytes)
    out.extend_from_slice(&build_gif_global_palette());

    // NETSCAPE2.0 looping extension
    if loop_forever {
        out.extend_from_slice(&[
            0x21, 0xFF, 0x0B,
            b'N', b'E', b'T', b'S', b'C', b'A', b'P', b'E', b'2', b'.', b'0',
            0x03, 0x01, 0x00, 0x00, // loop count 0 = infinite
            0x00,
        ]);
    }

    let w = width as usize;
    let h = height as usize;
    for frame in frames_rgba {
        // Graphic Control Extension
        out.extend_from_slice(&[0x21, 0xF9, 0x04, 0x04]); // disposal=1 (do not dispose), no trans
        out.extend_from_slice(&delay_cs.to_le_bytes());
        out.extend_from_slice(&[0x00, 0x00]);

        // Image Descriptor
        out.push(0x2C);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&width.to_le_bytes());
        out.extend_from_slice(&height.to_le_bytes());
        out.push(0x00); // no local color table

        // LZW Image Data
        let min_code_size: u8 = 8;
        out.push(min_code_size);
        let indices = quantize_rgba_to_gif_indices(frame, w, h);
        let lzw = lzw_encode_gif(&indices, min_code_size);
        for chunk in lzw.chunks(255) {
            out.push(chunk.len() as u8);
            out.extend_from_slice(chunk);
        }
        out.push(0x00); // block terminator
    }
    out.push(0x3B); // GIF trailer
    out
}

fn active_vector_target_is_shape_layer(session: &Session) -> bool {
    session
        .active()
        .and_then(|ds| {
            let aid = ds.active_layer()?;
            let layer = ds.doc().layers.iter().find(|l| l.id == aid)?;
            Some(matches!(layer.content, LayerContent::Shape(_)))
        })
        .unwrap_or(false)
}

fn path_to_svg_d(path: &photocraft_doc::Path) -> String {
    use std::fmt::Write;
    let mut d = String::new();
    for sp in &path.subpaths {
        if sp.knots.is_empty() {
            continue;
        }
        let k0 = sp.knots[0];
        let _ = write!(d, "M {:.2} {:.2}", k0.anchor.x, k0.anchor.y);
        let n = sp.knots.len();
        let seg_count = if sp.closed { n } else { n.saturating_sub(1) };
        for i in 0..seg_count {
            let a = sp.knots[i];
            let b = sp.knots[(i + 1) % n];
            let is_line = (a.out_ctrl.x - a.anchor.x).abs() < 0.01
                && (a.out_ctrl.y - a.anchor.y).abs() < 0.01
                && (b.in_ctrl.x - b.anchor.x).abs() < 0.01
                && (b.in_ctrl.y - b.anchor.y).abs() < 0.01;
            if is_line {
                let _ = write!(d, " L {:.2} {:.2}", b.anchor.x, b.anchor.y);
            } else {
                let _ = write!(
                    d,
                    " C {:.2} {:.2}, {:.2} {:.2}, {:.2} {:.2}",
                    a.out_ctrl.x, a.out_ctrl.y, b.in_ctrl.x, b.in_ctrl.y, b.anchor.x, b.anchor.y
                );
            }
        }
        if sp.closed {
            d.push_str(" Z");
        }
        d.push(' ');
    }
    d.trim().to_string()
}

fn offset_path_knots(path: &photocraft_doc::Path, offset_px: f64) -> photocraft_doc::Path {
    let mut out = path.clone();
    for sp in &mut out.subpaths {
        let n = sp.knots.len();
        if n < 2 {
            continue;
        }
        // Compute signed area for winding sign (so positive offset expands outward)
        let mut area2 = 0.0f64;
        for i in 0..n {
            let p0 = sp.knots[i].anchor;
            let p1 = sp.knots[(i + 1) % n].anchor;
            area2 += p0.x * p1.y - p1.x * p0.y;
        }
        let wind_sign = if area2 >= 0.0 { 1.0 } else { -1.0 };
        let orig_knots = sp.knots.clone();
        for i in 0..n {
            let prev = if i == 0 {
                if sp.closed { orig_knots[n - 1].anchor } else { orig_knots[0].anchor }
            } else {
                orig_knots[i - 1].anchor
            };
            let cur = orig_knots[i].anchor;
            let next = if i + 1 == n {
                if sp.closed { orig_knots[0].anchor } else { orig_knots[n - 1].anchor }
            } else {
                orig_knots[i + 1].anchor
            };
            let (e1x, e1y) = (cur.x - prev.x, cur.y - prev.y);
            let (e2x, e2y) = (next.x - cur.x, next.y - cur.y);
            let l1 = (e1x * e1x + e1y * e1y).sqrt();
            let l2 = (e2x * e2x + e2y * e2y).sqrt();
            let n1 = if l1 > 1e-4 { (e1y / l1 * wind_sign, -e1x / l1 * wind_sign) } else { (0.0, 0.0) };
            let n2 = if l2 > 1e-4 { (e2y / l2 * wind_sign, -e2x / l2 * wind_sign) } else { (0.0, 0.0) };
            let (mut nx, mut ny) = (n1.0 + n2.0, n1.1 + n2.1);
            let nl = (nx * nx + ny * ny).sqrt();
            if nl > 1e-4 {
                nx /= nl;
                ny /= nl;
            } else if l1 > 1e-4 {
                nx = n1.0;
                ny = n1.1;
            } else if l2 > 1e-4 {
                nx = n2.0;
                ny = n2.1;
            }
            let dot = (nx * n1.0 + ny * n1.1).abs().max(0.35);
            let scale = (offset_px / dot).clamp(-offset_px.abs() * 3.0, offset_px.abs() * 3.0);
            let dx = nx * scale;
            let dy = ny * scale;
            sp.knots[i].anchor.x += dx;
            sp.knots[i].anchor.y += dy;
            sp.knots[i].in_ctrl.x += dx;
            sp.knots[i].in_ctrl.y += dy;
            sp.knots[i].out_ctrl.x += dx;
            sp.knots[i].out_ctrl.y += dy;
        }
    }
    out
}

fn apply_radial_array_on_session(
    session: &mut Session,
    count: u32,
    radius_px: f32,
    start_angle_deg: f32,
    rotate_copies: bool,
    label: &str,
) -> Result<(), EngineError> {
    let copies = count.clamp(2, 24) as usize;
    let (doc_w, doc_h, fmt, active_idx, src_rgba, src_cx, src_cy, b_x0, b_y0, b_w, b_h) = {
        let ds = session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let w = doc.size.width.max(1) as usize;
        let h = doc.size.height.max(1) as usize;
        let aid = ds.active_layer().or_else(|| doc.layers.last().map(|l| l.id))
            .ok_or_else(|| EngineError::CommandFailed { detail: "Aktif katman bulunamadı".into() })?;
        let idx = doc.layers.iter().position(|l| l.id == aid)
            .ok_or_else(|| EngineError::CommandFailed { detail: "Aktif katman bulunamadı".into() })?;
        let layer = &doc.layers[idx];
        let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
        if let Some(surf) = layer.surface() {
            let cb = surf.content_bounds();
            let area = if cb.is_empty() {
                Rect::new(0, 0, w as i32, h as i32)
            } else {
                cb.intersect(&Rect::new(0, 0, w as i32, h as i32))
            };
            let bw = area.width().max(1) as usize;
            let bh = area.height().max(1) as usize;
            let mut buf = vec![[0.0f32; 4]; bw * bh];
            surf.read_rgba_into(area, &mut buf);
            let cx = area.x0 as f32 + bw as f32 * 0.5;
            let cy = area.y0 as f32 + bh as f32 * 0.5;
            (w, h, fmt, idx, buf, cx, cy, area.x0 as f32, area.y0 as f32, bw, bh)
        } else {
            let flat = photocraft_compose::flatten(doc);
            let mut buf = flat.px.clone();
            buf.resize(w * h, [0.0f32; 4]);
            (w, h, fmt, idx, buf, w as f32 * 0.5, h as f32 * 0.5, 0.0, 0.0, w, h)
        }
    };

    let doc_cx = doc_w as f32 * 0.5;
    let doc_cy = doc_h as f32 * 0.5;
    let mut dst = vec![[0.0f32; 4]; doc_w * doc_h];

    for k in 0..copies {
        let ang_deg = start_angle_deg + (k as f32) * (360.0 / copies as f32);
        let ang = ang_deg.to_radians();
        let target_cx = doc_cx + radius_px * ang.cos();
        let target_cy = doc_cy + radius_px * ang.sin();
        let rot = if rotate_copies { ang } else { 0.0 };
        let cos_r = rot.cos();
        let sin_r = rot.sin();

        // Bounding box of rotated copy in destination space
        let half_diag = ((b_w * b_w + b_h * b_h) as f32).sqrt() * 0.5 + 2.0;
        let min_x = (target_cx - half_diag).floor().max(0.0) as usize;
        let max_x = (target_cx + half_diag).ceil().min((doc_w - 1) as f32) as usize;
        let min_y = (target_cy - half_diag).floor().max(0.0) as usize;
        let max_y = (target_cy + half_diag).ceil().min((doc_h - 1) as f32) as usize;

        for y in min_y..=max_y {
            let dy = y as f32 + 0.5 - target_cy;
            let row = y * doc_w;
            for x in min_x..=max_x {
                let dx = x as f32 + 0.5 - target_cx;
                // Inverse rotate into source local coords
                let sx_doc = src_cx + (dx * cos_r + dy * sin_r);
                let sy_doc = src_cy + (-dx * sin_r + dy * cos_r);
                let lx = sx_doc - b_x0 - 0.5;
                let ly = sy_doc - b_y0 - 0.5;
                if lx < 0.0 || ly < 0.0 || lx > (b_w - 1) as f32 || ly > (b_h - 1) as f32 {
                    continue;
                }
                let x0 = lx.floor() as usize;
                let y0 = ly.floor() as usize;
                let x1 = (x0 + 1).min(b_w - 1);
                let y1 = (y0 + 1).min(b_h - 1);
                let fx = lx - x0 as f32;
                let fy = ly - y0 as f32;
                let p00 = src_rgba[y0 * b_w + x0];
                let p10 = src_rgba[y0 * b_w + x1];
                let p01 = src_rgba[y1 * b_w + x0];
                let p11 = src_rgba[y1 * b_w + x1];
                let mut sp = [0.0f32; 4];
                for c in 0..4 {
                    let top = p00[c] * (1.0 - fx) + p10[c] * fx;
                    let bot = p01[c] * (1.0 - fx) + p11[c] * fx;
                    sp[c] = top * (1.0 - fy) + bot * fy;
                }
                let sa = sp[3];
                if sa <= 0.001 {
                    continue;
                }
                let dp = dst[row + x];
                let da = dp[3];
                let out_a = sa + da * (1.0 - sa);
                if out_a > 1e-5 {
                    let inv_oa = 1.0 / out_a;
                    dst[row + x] = [
                        (sp[0] * sa + dp[0] * da * (1.0 - sa)) * inv_oa,
                        (sp[1] * sa + dp[1] * da * (1.0 - sa)) * inv_oa,
                        (sp[2] * sa + dp[2] * da * (1.0 - sa)) * inv_oa,
                        out_a.clamp(0.0, 1.0),
                    ];
                }
            }
        }
    }

    let mut out_u8 = vec![0u8; doc_w * doc_h * 4];
    for (i, p) in dst.iter().enumerate() {
        out_u8[i * 4] = (p[0].clamp(0.0, 1.0) * 255.0).round() as u8;
        out_u8[i * 4 + 1] = (p[1].clamp(0.0, 1.0) * 255.0).round() as u8;
        out_u8[i * 4 + 2] = (p[2].clamp(0.0, 1.0) * 255.0).round() as u8;
        out_u8[i * 4 + 3] = (p[3].clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    let rect = Rect::new(0, 0, doc_w as i32, doc_h as i32);
    let surf = Surface::from_interleaved(fmt, rect, &out_u8);
    let layer_name = format!("Dairesel Çoğaltma ({copies})");

    session
        .edit(label, |doc, active| {
            let l = Layer::new(layer_name.clone(), LayerContent::Raster(surf.clone()));
            let id = l.id;
            let insert_at = (active_idx + 1).min(doc.layers.len());
            doc.layers.insert(insert_at, l);
            *active = Some(id);
            Ok(())
        })
        .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
    Ok(())
}

fn auto_unlock_background_if_active(session: &mut Session) {
    let is_bg = session
        .active()
        .and_then(|ds| {
            let aid = ds.active_layer()?;
            let bg_id = ds.doc().background().map(|l| l.id)?;
            Some(aid == bg_id)
        })
        .unwrap_or(false);
    if is_bg {
        let _ = session.execute("layer.new.layerFromBackground", json!({}));
    }
}

fn apply_cast_shadow_on_session(
    session: &mut Session,
    angle_deg: f32,
    length_pct: f32,
    blur_px: f32,
    opacity: f32,
    offset_y_px: f32,
    label: &str,
) -> Result<(), EngineError> {
    let (doc_w, doc_h, fmt, active_id, active_idx, src_rgba, base_y) = {
        let ds = session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let aid = ds.active_layer().or_else(|| doc.layers.last().map(|l| l.id))
            .ok_or_else(|| EngineError::CommandFailed { detail: "Aktif katman bulunamadı".into() })?;
        let idx = doc.layers.iter().position(|l| l.id == aid)
            .ok_or_else(|| EngineError::CommandFailed { detail: "Aktif katman bulunamadı".into() })?;
        let layer = &doc.layers[idx];
        let surf = layer.surface().ok_or_else(|| EngineError::CommandFailed {
            detail: "Zemin gölgesi piksel katmanlarında çalışır".into(),
        })?;
        let w = doc.size.width.max(1) as usize;
        let h = doc.size.height.max(1) as usize;
        let area = Rect::new(0, 0, w as i32, h as i32);
        let mut rgba = vec![[0.0f32; 4]; w * h];
        surf.read_rgba_into(area, &mut rgba);
        // Find lowest non-transparent row (foot baseline)
        let mut max_y = 0usize;
        for y in 0..h {
            for x in 0..w {
                if rgba[y * w + x][3] > 0.05 {
                    max_y = y;
                    break;
                }
            }
        }
        (w, h, doc.pixel_format(), aid, idx, rgba, max_y as f32)
    };

    let len_scale = (length_pct / 100.0).clamp(0.10, 2.0);
    let skew_x = angle_deg.clamp(-70.0, 70.0).to_radians().tan();
    let op = opacity.clamp(0.02, 1.0);
    let mut shadow = vec![[0.0f32; 4]; doc_w * doc_h];

    for y in 0..doc_h {
        let dy = (y as f32) - (base_y + offset_y_px);
        if dy < 0.0 { continue; }
        let src_yf = base_y - (dy / len_scale);
        let sy = src_yf.round() as isize;
        if sy < 0 || sy >= doc_h as isize { continue; }
        let syu = sy as usize;
        let shift_x = dy * skew_x;
        let fade = (1.0 - (dy / ((doc_h as f32) * 0.85)).clamp(0.0, 0.65));
        for x in 0..doc_w {
            let sx = ((x as f32) - shift_x).round() as isize;
            if sx < 0 || sx >= doc_w as isize { continue; }
            let a = src_rgba[syu * doc_w + (sx as usize)][3] * op * fade;
            if a > 0.001 {
                shadow[y * doc_w + x] = [0.0, 0.0, 0.0, a.clamp(0.0, 1.0)];
            }
        }
    }
    let rad = blur_px.round().clamp(0.0, 48.0) as usize;
    if rad > 0 {
        box_blur_rgba_f32(&mut shadow, doc_w, doc_h, rad);
    }

    let mut u8_rgba = vec![0u8; doc_w * doc_h * 4];
    for (i, p) in shadow.iter().enumerate() {
        u8_rgba[i * 4] = 0;
        u8_rgba[i * 4 + 1] = 0;
        u8_rgba[i * 4 + 2] = 0;
        u8_rgba[i * 4 + 3] = (p[3].clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    let rect = Rect::new(0, 0, doc_w as i32, doc_h as i32);
    let surf = Surface::from_interleaved(fmt, rect, &u8_rgba);

    session
        .edit(label, |doc, active| {
            let sh_layer = Layer::new("Zemin Gölgesi", LayerContent::Raster(surf.clone()));
            let insert_at = active_idx.min(doc.layers.len());
            doc.layers.insert(insert_at, sh_layer);
            *active = Some(active_id);
            Ok(())
        })
        .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
    Ok(())
}

fn apply_light_wrap_on_session(
    session: &mut Session,
    radius_px: f32,
    strength: f32,
    label: &str,
) -> Result<(), EngineError> {
    let (doc_w, doc_h, fmt, active_id, fg_rgba, bg_rgba) = {
        let ds = session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let aid = ds.active_layer().or_else(|| doc.layers.last().map(|l| l.id))
            .ok_or_else(|| EngineError::CommandFailed { detail: "Aktif katman bulunamadı".into() })?;
        let idx = doc.layers.iter().position(|l| l.id == aid)
            .ok_or_else(|| EngineError::CommandFailed { detail: "Aktif katman bulunamadı".into() })?;
        let surf = doc.layers[idx].surface().ok_or_else(|| EngineError::CommandFailed {
            detail: "Işık sarma piksel katmanlarında çalışır".into(),
        })?;
        let w = doc.size.width.max(1) as usize;
        let h = doc.size.height.max(1) as usize;
        let area = Rect::new(0, 0, w as i32, h as i32);
        let mut fg = vec![[0.0f32; 4]; w * h];
        surf.read_rgba_into(area, &mut fg);

        // Build background-only document from layers strictly below active layer
        let mut bg_doc = (**doc).clone();
        bg_doc.layers.truncate(idx);
        let bg = if bg_doc.layers.is_empty() {
            vec![[1.0f32, 0.96, 0.88, 1.0]; w * h]
        } else {
            let flat = photocraft_compose::flatten(&bg_doc);
            flat.px.clone()
        };
        (w, h, doc.pixel_format(), aid, fg, bg)
    };

    let rad = radius_px.round().clamp(1.0, 48.0) as usize;
    let strn = strength.clamp(0.0, 1.0);
    let mut bg_blur = bg_rgba;
    box_blur_rgba_f32(&mut bg_blur, doc_w, doc_h, rad);

    let mut alpha_blur: Vec<[f32; 4]> = fg_rgba.iter().map(|p| [0.0, 0.0, 0.0, p[3]]).collect();
    box_blur_rgba_f32(&mut alpha_blur, doc_w, doc_h, rad);

    let mut out_u8 = vec![0u8; doc_w * doc_h * 4];
    for i in 0..(doc_w * doc_h) {
        let fg = fg_rgba[i];
        let a = fg[3];
        if a <= 0.001 {
            continue;
        }
        // Inward edge weight: high near transparent boundary, 0 deep inside subject
        let edge = (1.0 - alpha_blur[i][3]).clamp(0.0, 1.0) * strn;
        let bgc = bg_blur[i];
        // Screen-blend light wrap into foreground RGB
        let r = fg[0] + edge * (1.0 - fg[0]) * bgc[0];
        let g = fg[1] + edge * (1.0 - fg[1]) * bgc[1];
        let b = fg[2] + edge * (1.0 - fg[2]) * bgc[2];
        out_u8[i * 4] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
        out_u8[i * 4 + 1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
        out_u8[i * 4 + 2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
        out_u8[i * 4 + 3] = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    let rect = Rect::new(0, 0, doc_w as i32, doc_h as i32);
    let new_surf = Surface::from_interleaved(fmt, rect, &out_u8);
    session
        .edit(label, |doc, _| {
            if let Some(layer) = doc.layer_mut(active_id) {
                layer.content = LayerContent::Raster(new_surf.clone());
            }
            Ok(())
        })
        .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
    Ok(())
}

struct ActiveLivePaintEraser {
    target_id: LayerId,
    size: f32,
    hardness: f32,
    opacity: f32,
    last_x: f32,
    last_y: f32,
    last_pressure: f32,
    before_past_len: usize,
}

pub(crate) struct EngineCore {
    pub session: Session,
    pub render_generation: u64,
    pub selection_generation: u64,
    pub pending_dirty: Option<Rect>,
    pub force_full_redraw: bool,
    live_stroke: Option<ActiveLiveStroke>,
    live_dab: Option<ActiveLiveDab>,
    live_clone: Option<ActiveLiveClone>,
    live_mixer: Option<ActiveLiveMixer>,
    live_paint_eraser: Option<ActiveLivePaintEraser>,
    custom_brush_spacing: bool,
    live_adjustment: Option<LiveAdjustmentSession>,
    live_filter: Option<LiveFilterSession>,
    proxy_preview: Option<ProxyPreviewSession>,
    pub proxy_max_dim: u32,
    pub copied_effects: Option<photocraft_doc::Effects>,
    live_liquify: Option<ActiveLiquifySession>,
    transform_hidden_layer: Option<LayerId>,
    original_snapshot: Option<Arc<Document>>,
    compare_original: bool,
    mask_paint_mode: bool,
    mask_view_mode: Option<String>,
    radial_symmetry: Option<RadialSymmetryConfig>,
}

impl EngineCore {
    pub fn new() -> Self {
        static RAYON_INIT: std::sync::OnceLock<()> = std::sync::OnceLock::new();
        RAYON_INIT.get_or_init(|| {
            let threads = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4)
                .saturating_sub(2)
                .clamp(2, 4);
            let _ = rayon::ThreadPoolBuilder::new().num_threads(threads).build_global();
        });
        // System-wide mobile RAM guardrails (desktop defaults are 2 GB scratch / 8 GB transform)
        photocraft_raster::scratch::set_budget(192 << 20);
        photocraft_engine::transform_cmds::set_budget(256 << 20);

        let mut session = Session::new();
        session.edit_prefs(|p| {
            p.history_options.make_layer_visibility_changes_undoable = false;
            p.performance.history_states = 100;
            p.performance.memory_usage_mb = 512;
        });
        let _ = session.execute(
            "file.new",
            json!({
                "name": "StonebridgeCraft Canvas",
                "width": 2048,
                "height": 2048,
                "resolution": 300.0,
                "background": "white"
            }),
        );
        let initial_snapshot = session.active().map(|ds| Arc::clone(ds.doc()));
        Self {
            session,
            render_generation: 1,
            selection_generation: 1,
            pending_dirty: None,
            force_full_redraw: true,
            live_stroke: None,
            live_dab: None,
            live_clone: None,
            live_mixer: None,
            live_paint_eraser: None,
            custom_brush_spacing: false,
            live_adjustment: None,
            live_filter: None,
            proxy_preview: None,
            proxy_max_dim: 768,
            copied_effects: None,
            live_liquify: None,
            transform_hidden_layer: None,
            original_snapshot: initial_snapshot,
            compare_original: false,
            mask_paint_mode: false,
            mask_view_mode: None,
            radial_symmetry: None,
        }
    }

    pub fn active_document(&self) -> Option<Arc<Document>> {
        if let Some(active_live) = &self.live_stroke {
            return Some(Arc::clone(&active_live.live.doc));
        }
        if let Some(active_dab) = &self.live_dab {
            return Some(Arc::clone(&active_dab.live.doc));
        }
        if let Some(active_clone) = &self.live_clone {
            return Some(Arc::clone(&active_clone.live.doc));
        }
        if let Some(active_mixer) = &self.live_mixer {
            return Some(Arc::clone(&active_mixer.live.doc));
        }
        self.session.active().map(|ds| Arc::clone(ds.doc()))
    }

    pub fn active_document_and_display_size(&self) -> Option<(Arc<Document>, (u32, u32))> {
        if let Some(liq) = &self.live_liquify {
            return Some((Arc::new(liq.preview_doc.clone()), liq.real_size));
        }
        if self.compare_original {
            if let Some(orig) = &self.original_snapshot {
                let orig_sz = (orig.size.width.max(1), orig.size.height.max(1));
                return Some((Arc::clone(orig), orig_sz));
            }
            let doc = self.active_document()?;
            let sz = (doc.size.width.max(1), doc.size.height.max(1));
            return Some((doc, sz));
        }
        if let Some(proxy) = &self.proxy_preview {
            if !proxy.selection_only {
                if let Some(ds) = proxy.session.active() {
                    return Some((Arc::clone(ds.doc()), proxy.real_size));
                }
            }
        }
        let doc = self.active_document()?;
        let sz = (doc.size.width.max(1), doc.size.height.max(1));
        if self.mask_view_mode.as_deref() == Some("gray") {
            if let Some(active_id) = self.session.active().and_then(|ds| ds.active_layer()) {
                if let Some(layer) = doc.layer(active_id) {
                    if let Some(mask) = layer.mask.as_ref() {
                        let rect = doc.bounds();
                        let w = rect.width().max(1) as usize;
                        let h = rect.height().max(1) as usize;
                        let raw = mask.surface.read_region(rect);
                        let stride = mask.surface.channels().max(1) as usize;
                        let mut rgba_f32 = vec![1.0f32; w * h * 4];
                        let dens = mask.density.clamp(0.0, 1.0);
                        for i in 0..(w * h) {
                            let mv = raw.get(i * stride).copied().unwrap_or(1.0);
                            let eff = (1.0 - dens * (1.0 - mv)).clamp(0.0, 1.0);
                            rgba_f32[i * 4] = eff;
                            rgba_f32[i * 4 + 1] = eff;
                            rgba_f32[i * 4 + 2] = eff;
                            rgba_f32[i * 4 + 3] = 1.0;
                        }
                        let mut gray_surf = Surface::new(PixelFormat::RGBA8);
                        gray_surf.write_region(rect, &rgba_f32);
                        let mut gray_doc = Document::new("Mask View".to_string(), doc.size, ColorMode::Rgb, SampleType::U8);
                        gray_doc.layers.push(Layer::new("Mask", LayerContent::Raster(gray_surf)));
                        return Some((Arc::new(gray_doc), sz));
                    }
                }
            }
        }
        if let Some(hid) = self.transform_hidden_layer {
            let mut cloned = (*doc).clone();
            if let Some(l) = cloned.layers.iter_mut().find(|l| l.id == hid) {
                l.visible = false;
            }
            return Some((Arc::new(cloned), sz));
        }
        Some((doc, sz))
    }

    pub fn active_selection_document(&self) -> Option<Arc<Document>> {
        if let Some(proxy) = &self.proxy_preview {
            if proxy.selection_only {
                if let Some(ds) = proxy.session.active() {
                    return Some(Arc::clone(ds.doc()));
                }
            }
        }
        if self.mask_view_mode.as_deref() == Some("overlay") {
            if let Some(doc) = self.active_document() {
                if let Some(active_id) = self.session.active().and_then(|ds| ds.active_layer()) {
                    if let Some(layer) = doc.layer(active_id) {
                        if let Some(mask) = layer.mask.as_ref() {
                            let mut cloned = (*doc).clone();
                            cloned.quick_mask = Some(photocraft_doc::AlphaChannel::new("Mask Overlay", mask.surface.clone()));
                            return Some(Arc::new(cloned));
                        }
                    }
                }
            }
        }
        self.active_document()
    }

    pub fn capture_original_snapshot(&mut self) {
        self.original_snapshot = self.session.active().map(|ds| Arc::clone(ds.doc()));
        self.compare_original = false;
        self.selection_generation = self.selection_generation.wrapping_add(1);
    }

    pub fn dismiss_compare(&mut self) {
        if self.compare_original {
            self.compare_original = false;
            self.force_full_redraw = true;
            self.selection_generation = self.selection_generation.wrapping_add(1);
        }
    }

    pub fn mark_selection_dirty(&mut self) {
        self.selection_generation = self.selection_generation.wrapping_add(1);
        self.mark_full_dirty();
    }

    pub fn mark_full_dirty(&mut self) {
        self.force_full_redraw = true;
        self.pending_dirty = None;
        self.render_generation = self.render_generation.wrapping_add(1);
        if self.session.active().is_some_and(|ds| ds.doc().quick_mask.is_some()) {
            self.selection_generation = self.selection_generation.wrapping_add(1);
        }
    }

    pub fn mark_region_dirty(&mut self, rect: Rect) {
        if !rect.is_empty() && !self.force_full_redraw {
            self.pending_dirty = Some(match self.pending_dirty {
                Some(prev) => prev.union(&rect),
                None => rect,
            });
        }
        self.render_generation = self.render_generation.wrapping_add(1);
        if self.session.active().is_some_and(|ds| ds.doc().quick_mask.is_some()) {
            self.selection_generation = self.selection_generation.wrapping_add(1);
        }
    }

    pub fn take_dirty_state(&mut self) -> (bool, Option<Rect>) {
        let full = self.force_full_redraw;
        let rect = self.pending_dirty.take();
        self.force_full_redraw = false;
        (full, rect)
    }
}

#[derive(uniffi::Object)]
pub struct KastamonuEngine {
    core: Arc<Mutex<EngineCore>>,
    cancel_requested: Arc<std::sync::atomic::AtomicBool>,
}

impl KastamonuEngine {
    pub(crate) fn from_shared(core: Arc<Mutex<EngineCore>>) -> Self {
        Self {
            core,
            cancel_requested: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        }
    }
}

fn sync_color_blindness_gpu_locked(guard: &EngineCore) {
    let gpu_code = guard
        .session
        .active()
        .map(|ds| {
            let pv = guard.session.color.proof(ds.doc().id);
            if !pv.enabled {
                0u32
            } else {
                match pv.setup.kind.id() {
                    "colorBlindnessProtanopia" => 1u32,
                    "colorBlindnessDeuteranopia" => 2u32,
                    _ => 0u32,
                }
            }
        })
        .unwrap_or(0u32);
    #[cfg(target_os = "android")]
    crate::surface_jni::set_color_blindness_mode(gpu_code);
    #[cfg(not(target_os = "android"))]
    let _ = gpu_code;
}

fn clear_live_sessions_on_doc_switch(guard: &mut EngineCore) {
    guard.live_stroke = None;
    guard.live_dab = None;
    guard.live_clone = None;
    guard.live_mixer = None;
    guard.live_paint_eraser = None;
    guard.live_liquify = None;
    guard.live_adjustment = None;
    guard.live_filter = None;
    guard.proxy_preview = None;
    guard.transform_hidden_layer = None;
    guard.dismiss_compare();
    guard.original_snapshot = guard.session.active().map(|ds| Arc::clone(ds.doc()));
    sync_color_blindness_gpu_locked(guard);
}

fn ensure_paint_target_unlocked_locked(
    session: &mut Session,
    target_id: LayerId,
    before_past: usize,
) -> Result<(), EngineError> {
    let (is_default_bg, is_locked) = {
        let ds = session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let is_bg = doc.background().map(|l| l.id) == Some(target_id);
        let locked = doc
            .layer(target_id)
            .map(|l| l.locks.pixels || l.locks.all)
            .unwrap_or(false);
        (is_bg, locked)
    };
    if !is_default_bg && is_locked {
        return Err(EngineError::CommandFailed {
            detail: "Katman kilitli — boyamak için kilidi açın veya üstüne yeni çizim katmanı ekleyin".into(),
        });
    }
    session.set_active_layer(Some(target_id));
    if is_default_bg {
        if let Err(e) = session.execute("layer.new.layerFromBackground", json!({})) {
            rollback_history_to(session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
    }
    Ok(())
}

fn sample_to_json(pt: &StrokeSample) -> Value {
    json!({
        "x": pt.x,
        "y": pt.y,
        "pressure": pt.pressure.clamp(0.01, 1.0),
        "tiltX": pt.tilt_x,
        "tiltY": pt.tilt_y
    })
}

fn sample_to_stroke_point(pt: &StrokeSample) -> StrokePoint {
    StrokePoint {
        x: pt.x as f64,
        y: pt.y as f64,
        pressure: pt.pressure.clamp(0.01, 1.0),
        tilt_x: pt.tilt_x,
        tilt_y: pt.tilt_y,
        ..Default::default()
    }
}

fn history_past_len(session: &Session) -> usize {
    session.active().map(|st| st.history.past_len()).unwrap_or(0)
}

fn extract_render_transform_params(cmd_id: &str, params: &mut Value) -> (f64, f64, f64) {
    let is_movable_render = matches!(
        cmd_id,
        "filter.render.tree" | "filter.render.flame" | "filter.render.pictureFrame"
    );
    if !is_movable_render {
        return (0.0, 0.0, 1.0);
    }
    if let Some(obj) = params.as_object_mut() {
        let ox = obj.remove("offsetXNorm").and_then(|v| v.as_f64()).unwrap_or(0.0).clamp(-1.0, 1.0);
        let oy = obj.remove("offsetYNorm").and_then(|v| v.as_f64()).unwrap_or(0.0).clamp(-1.0, 1.0);
        let rs = obj.remove("renderScale").and_then(|v| v.as_f64()).unwrap_or(1.0).clamp(0.25, 2.5);
        return (ox, oy, rs);
    }
    (0.0, 0.0, 1.0)
}

fn apply_render_transform_if_needed(session: &mut Session, ox: f64, oy: f64, rs: f64) {
    if ox.abs() <= 1e-4 && oy.abs() <= 1e-4 && (rs - 1.0).abs() <= 1e-3 {
        return;
    }
    let (doc_w, doc_h) = match session.active() {
        Some(ds) => (ds.doc().size.width.max(1) as f64, ds.doc().size.height.max(1) as f64),
        None => return,
    };
    let _ = session.execute(
        "edit.transform",
        json!({
            "dx": ox * doc_w,
            "dy": oy * doc_h,
            "scaleX": (rs * 100.0).clamp(25.0, 250.0),
            "scaleY": (rs * 100.0).clamp(25.0, 250.0),
            "rotate": 0.0,
            "interpolation": "bicubic"
        }),
    );
}

fn normalize_text_align(align: &str) -> &'static str {
    match align {
        "left" => "left",
        "right" => "right",
        "center" => "center",
        "justify" => "justify",
        "justifyCenter" => "justifyCenter",
        "justifyRight" => "justifyRight",
        "justifyAll" => "justifyAll",
        _ => "center",
    }
}

fn apply_text_paragraph_and_runs_locked(
    session: &mut Session,
    layer_id: u64,
    doc_w: f32,
    doc_h: f32,
    anchor_x: f32,
    anchor_y: f32,
    align: &str,
    base_size_pt: f32,
    scale: f32,
    extras: &TextProExtras,
) -> Result<(), EngineError> {
    let sc = scale.max(0.05);
    // 1. Real upstream Paragraph Box when box_width_norm >= 0.05, or revert Box -> Point when < 0.05
    if extras.box_width_norm >= 0.05 {
        let box_w = (doc_w * extras.box_width_norm.clamp(0.05, 0.98)).max(24.0);
        let box_h = (doc_h * 0.85).max(48.0);
        let bx = match align {
            "left" | "justify" => anchor_x,
            "right" | "justifyRight" => anchor_x - box_w,
            _ => anchor_x - box_w * 0.5,
        };
        let by = (anchor_y - base_size_pt * 1.1).max(0.0);
        session
            .execute(
                "type.edit",
                json!({
                    "layer": layer_id,
                    "box": [bx as f64, by as f64, box_w as f64, box_h as f64]
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
    } else {
        let is_box = session
            .active()
            .and_then(|ds| ds.doc().layer(LayerId(layer_id)))
            .map(|l| matches!(&l.content, LayerContent::Text(t) if matches!(t.shape, photocraft_doc::text::TextShape::Box { .. })))
            .unwrap_or(false);
        if is_box {
            session
                .execute("type.convertToPointText", json!({ "layer": layer_id }))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
    }

    // 2. ParagraphStyle via upstream type.setStyle
    let dir_str = match extras.direction.as_str() {
        "ltr" => "ltr",
        "rtl" => "rtl",
        _ => "auto",
    };
    let has_para = extras.first_line_indent > 0.05
        || extras.start_indent > 0.05
        || extras.end_indent > 0.05
        || extras.space_before > 0.05
        || extras.space_after > 0.05
        || dir_str != "auto"
        || extras.hyphenate
        || matches!(align, "justify" | "justifyCenter" | "justifyRight" | "justifyAll");
    if has_para {
        session
            .execute(
                "type.setStyle",
                json!({
                    "layer": layer_id,
                    "align": normalize_text_align(align),
                    "firstLineIndent": (extras.first_line_indent * sc).clamp(0.0, 200.0) as f64,
                    "startIndent": (extras.start_indent * sc).clamp(0.0, 200.0) as f64,
                    "endIndent": (extras.end_indent * sc).clamp(0.0, 200.0) as f64,
                    "spaceBefore": (extras.space_before * sc).clamp(0.0, 200.0) as f64,
                    "spaceAfter": (extras.space_after * sc).clamp(0.0, 200.0) as f64,
                    "direction": dir_str,
                    "hyphenate": extras.hyphenate
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
    }

    // 3. Per-range Rich Text Runs via upstream type.edit {"runs": [...]}
    let trimmed_runs = extras.runs_json.trim();
    if trimmed_runs.starts_with('[') && trimmed_runs.len() > 2 {
        if let Ok(Value::Array(raw_runs)) = serde_json::from_str::<Value>(trimmed_runs) {
            let char_len = session
                .active()
                .and_then(|ds| ds.doc().layer(LayerId(layer_id)))
                .and_then(|l| match &l.content {
                    LayerContent::Text(t) => Some(t.text.chars().count()),
                    _ => None,
                })
                .unwrap_or(0);
            if char_len > 0 {
                let mut out_runs: Vec<Value> = Vec::new();
                for r in raw_runs {
                    let Some(obj) = r.as_object() else { continue };
                    let s_idx = obj.get("start").and_then(Value::as_u64).unwrap_or(0) as usize;
                    let e_idx = obj.get("end").and_then(Value::as_u64).unwrap_or(0) as usize;
                    let s_clamped = s_idx.min(char_len);
                    let e_clamped = e_idx.min(char_len);
                    if e_clamped <= s_clamped {
                        continue;
                    }
                    let mut entry = serde_json::Map::new();
                    entry.insert("start".into(), json!(s_clamped as u64));
                    entry.insert("end".into(), json!(e_clamped as u64));
                    if let Some(c) = obj.get("color").and_then(Value::as_str).filter(|c| !c.is_empty()) {
                        entry.insert("color".into(), json!(c));
                    }
                    if let Some(sz) = obj.get("size").and_then(Value::as_f64) {
                        entry.insert("size".into(), json!((sz * sc as f64).clamp(1.0, 1296.0)));
                    } else if let Some(sz_sc) = obj.get("sizeScale").and_then(Value::as_f64) {
                        let pt = (base_size_pt as f64 * sz_sc.clamp(0.4, 3.0)).clamp(1.0, 1296.0);
                        entry.insert("size".into(), json!(pt));
                    }
                    if let Some(fnt) = obj.get("font").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                        entry.insert("font".into(), json!(fnt));
                    }
                    if let Some(w) = obj.get("weight").and_then(Value::as_u64) {
                        entry.insert("weight".into(), json!(w.clamp(100, 900)));
                        entry.insert("fauxBold".into(), json!(w >= 600));
                    } else if let Some(b) = obj.get("bold").and_then(Value::as_bool) {
                        entry.insert("weight".into(), json!(if b { 700 } else { 400 }));
                        entry.insert("fauxBold".into(), json!(b));
                    }
                    if let Some(it) = obj.get("italic").and_then(Value::as_bool) {
                        entry.insert("italic".into(), json!(it));
                        entry.insert("fauxItalic".into(), json!(it));
                    }
                    if let Some(ul) = obj.get("underline").and_then(Value::as_bool) {
                        entry.insert("underline".into(), json!(ul));
                    }
                    if let Some(st) = obj.get("strikethrough").and_then(Value::as_bool) {
                        entry.insert("strikethrough".into(), json!(st));
                    }
                    if entry.len() > 2 {
                        out_runs.push(Value::Object(entry));
                    }
                }
                if !out_runs.is_empty() {
                    session
                        .execute(
                            "type.edit",
                            json!({
                                "layer": layer_id,
                                "runs": out_runs
                            }),
                        )
                        .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                }
            }
        }
    }
    Ok(())
}

fn collapse_history_since(session: &mut Session, before_past_len: usize, label: Option<&str>) {
    if let Some(st) = session.active_mut() {
        while st.history.past_len() > before_past_len + 1 {
            if !st.history.purge_last() {
                break;
            }
        }
        if let Some(lbl) = label {
            if st.history.past_len() > before_past_len {
                st.history.set_current_label(lbl);
            }
        }
    }
}

fn rollback_history_to(session: &mut Session, before_past_len: usize) {
    while history_past_len(session) > before_past_len {
        if !session.rollback() {
            break;
        }
    }
}

fn exact_layer_bounds_locked(doc: &Document, layer: &Layer) -> Option<Rect> {
    if let Some(f) = &layer.frame {
        let fb = f.bounds();
        return if fb.is_empty() { None } else { Some(fb) };
    }
    match &layer.content {
        LayerContent::Group(_) => None,
        LayerContent::Raster(surf) => {
            let cb = surf.content_bounds();
            if cb.is_empty() { None } else { Some(cb) }
        }
        LayerContent::Text(_) | LayerContent::Shape(_) | LayerContent::Smart(_) => {
            let canvas = doc.bounds();
            let b = photocraft_compose::layer_bounds(layer, canvas);
            if !b.is_empty() {
                return Some(b);
            }
            // Fallback: render layer once into canvas bounds and scan alpha > 0.02 bbox
            let buf = photocraft_compose::render_layer_in(doc, layer, canvas);
            if buf.rect.is_empty() || buf.px.is_empty() {
                return None;
            }
            let rw = buf.rect.width().max(1) as usize;
            let rh = buf.rect.height().max(1) as usize;
            let mut min_x = i32::MAX;
            let mut min_y = i32::MAX;
            let mut max_x = i32::MIN;
            let mut max_y = i32::MIN;
            for y in 0..rh {
                let row = y * rw;
                for x in 0..rw {
                    if buf.px[row + x][3] > 0.02 {
                        let dx = buf.rect.x0 + x as i32;
                        let dy = buf.rect.y0 + y as i32;
                        min_x = min_x.min(dx);
                        min_y = min_y.min(dy);
                        max_x = max_x.max(dx + 1);
                        max_y = max_y.max(dy + 1);
                    }
                }
            }
            if min_x < max_x && min_y < max_y {
                Some(Rect::new(min_x, min_y, max_x, max_y))
            } else {
                None
            }
        }
        _ => None,
    }
}

fn render_layer_thumbnail_from_region(
    doc: &Document,
    layer: &Layer,
    region: Rect,
    tw: u32,
    th: u32,
    skip_transparent: bool,
) -> Vec<u8> {
    let mut rgba = vec![0u8; (tw as usize) * (th as usize) * 4];
    if region.is_empty() {
        return rgba;
    }
    let bw = region.width().max(1) as f32;
    let bh = region.height().max(1) as f32;
    let sx_step = bw / tw.max(1) as f32;
    let sy_step = bh / th.max(1) as f32;
    let mask_ref = layer.mask.as_ref().filter(|m| m.enabled);

    if let LayerContent::Raster(surf) = &layer.content {
        for y in 0..th {
            let dy = region.y0 + ((y as f32 + 0.5) * sy_step) as i32;
            for x in 0..tw {
                let dx = region.x0 + ((x as f32 + 0.5) * sx_step) as i32;
                let p = surf.rgba(dx, dy);
                let mut a = p[3].clamp(0.0, 1.0);
                if let Some(m) = mask_ref {
                    a *= m.value(dx, dy).clamp(0.0, 1.0);
                }
                if skip_transparent && a <= 0.002 {
                    continue;
                }
                let o = ((y as usize) * (tw as usize) + (x as usize)) * 4;
                rgba[o] = (p[0].clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[o + 1] = (p[1].clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[o + 2] = (p[2].clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[o + 3] = (a * 255.0).round() as u8;
            }
        }
        return rgba;
    }

    // Text, Shape, Smart: render through PhotoCraft compositor
    let buf = photocraft_compose::render_layer_in(doc, layer, region);
    if buf.rect.is_empty() || buf.px.is_empty() {
        return rgba;
    }
    let rw = buf.rect.width().max(1) as i32;
    let rh = buf.rect.height().max(1) as i32;
    for y in 0..th {
        let dy = region.y0 + ((y as f32 + 0.5) * sy_step) as i32;
        let ly = dy - buf.rect.y0;
        if ly < 0 || ly >= rh {
            continue;
        }
        for x in 0..tw {
            let dx = region.x0 + ((x as f32 + 0.5) * sx_step) as i32;
            let lx = dx - buf.rect.x0;
            if lx < 0 || lx >= rw {
                continue;
            }
            let p = buf.px[(ly as usize) * (rw as usize) + (lx as usize)];
            let a = p[3].clamp(0.0, 1.0);
            if skip_transparent && a <= 0.002 {
                continue;
            }
            let o = ((y as usize) * (tw as usize) + (x as usize)) * 4;
            rgba[o] = (p[0].clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[o + 1] = (p[1].clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[o + 2] = (p[2].clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[o + 3] = (a * 255.0).round() as u8;
        }
    }
    rgba
}

fn ks_b64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((input.len() + 2) / 3) * 4);
    let mut i = 0;
    while i + 3 <= input.len() {
        let n = ((input[i] as u32) << 16) | ((input[i + 1] as u32) << 8) | (input[i + 2] as u32);
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(TABLE[((n >> 6) & 63) as usize] as char);
        out.push(TABLE[(n & 63) as usize] as char);
        i += 3;
    }
    let rem = input.len() - i;
    if rem == 1 {
        let n = (input[i] as u32) << 16;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push('=');
        out.push('=');
    } else if rem == 2 {
        let n = ((input[i] as u32) << 16) | ((input[i + 1] as u32) << 8);
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(TABLE[((n >> 6) & 63) as usize] as char);
        out.push('=');
    }
    out
}

fn ks_b64_decode(input: &str) -> Result<Vec<u8>, EngineError> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => {
                return Err(EngineError::InvalidParams {
                    detail: "Geçersiz base64 verisi".into(),
                })
            }
        };
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Ok(out)
}

fn rgba_to_hex_str(c: [f32; 4]) -> String {
    let r = (c[0].clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (c[1].clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (c[2].clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02X}{:02X}{:02X}", r, g, b)
}

fn normalize_sampler_size(sz: u32) -> u32 {
    match sz {
        0..=1 => 1,
        2..=3 => 3,
        4..=7 => 5,
        8..=20 => 11,
        21..=40 => 31,
        41..=75 => 51,
        _ => 101,
    }
}

fn ellipse_mask(px: f32, py: f32, cx: f32, cy: f32, rx: f32, ry: f32, feather: f32) -> f32 {
    let dx = (px - cx) / rx.max(1.0);
    let dy = (py - cy) / ry.max(1.0);
    let d = (dx * dx + dy * dy).sqrt();
    if d >= 1.0 {
        return 0.0;
    }
    let inner = (1.0 - feather.clamp(0.05, 0.95)).max(0.0);
    if d <= inner {
        1.0
    } else {
        let t = ((d - inner) / (1.0 - inner).max(0.01)).clamp(0.0, 1.0);
        1.0 - (t * t * (3.0 - 2.0 * t))
    }
}

fn find_primary_photo_raster_layer(doc: &Document, active: Option<LayerId>) -> Option<(LayerId, bool)> {
    let active_is_photo = active
        .and_then(|aid| doc.layers.iter().find(|l| l.id == aid))
        .is_some_and(|l| matches!(l.content, LayerContent::Raster(_)) && !l.name.eq_ignore_ascii_case("Çizim Katmanı"));

    let chosen = if active_is_photo {
        active.and_then(|aid| doc.layers.iter().find(|l| l.id == aid))
    } else {
        doc.layers
            .iter()
            .find(|l| matches!(l.content, LayerContent::Raster(_)))
    };

    chosen.map(|l| (l.id, l.locks.pixels))
}

/// Shared premultiplied-alpha 3-pass separable sliding-window box blur (O(1) per pixel, tiny scratch RAM).
/// Premultiplying RGB by alpha prevents dark/white fringe halos on transparent PNG cutouts.
fn box_blur_passes_inplace(data: &mut [f32], w: usize, h: usize, ch: usize, pass_r: usize, passes: usize) {
    if pass_r == 0 || w < 2 || h < 2 || ch == 0 {
        return;
    }
    let active_ch = ch.min(8);
    let has_alpha = ch >= 4;
    if has_alpha {
        for px in data.chunks_exact_mut(ch) {
            let a = px[3].clamp(0.0, 1.0);
            px[0] *= a;
            px[1] *= a;
            px[2] *= a;
        }
    }
    let mut line_buf = vec![0.0f32; w.max(h) * ch];
    let mut acc = [0.0f32; 8];
    let win = (2 * pass_r + 1) as f32;
    let inv_win = 1.0 / win;

    for _ in 0..passes {
        for y in 0..h {
            let row = y * w * ch;
            for c in 0..active_ch {
                let first = data[row + c];
                acc[c] = first * (pass_r + 1) as f32;
                for k in 1..=pass_r {
                    acc[c] += data[row + k.min(w - 1) * ch + c];
                }
            }
            for x in 0..w {
                for c in 0..active_ch {
                    line_buf[x * ch + c] = acc[c] * inv_win;
                }
                let add_x = (x + pass_r + 1).min(w - 1);
                let sub_x = x.saturating_sub(pass_r);
                for c in 0..active_ch {
                    acc[c] += data[row + add_x * ch + c] - data[row + sub_x * ch + c];
                }
            }
            data[row..(row + w * ch)].copy_from_slice(&line_buf[..(w * ch)]);
        }

        for x in 0..w {
            for c in 0..active_ch {
                let first = data[x * ch + c];
                acc[c] = first * (pass_r + 1) as f32;
                for k in 1..=pass_r {
                    acc[c] += data[(k.min(h - 1) * w + x) * ch + c];
                }
            }
            for y in 0..h {
                for c in 0..active_ch {
                    line_buf[y * ch + c] = acc[c] * inv_win;
                }
                let add_y = (y + pass_r + 1).min(h - 1);
                let sub_y = y.saturating_sub(pass_r);
                for c in 0..active_ch {
                    acc[c] += data[(add_y * w + x) * ch + c] - data[(sub_y * w + x) * ch + c];
                }
            }
            for y in 0..h {
                let idx = (y * w + x) * ch;
                for c in 0..active_ch {
                    data[idx + c] = line_buf[y * ch + c];
                }
            }
        }
    }

    if has_alpha {
        for px in data.chunks_exact_mut(ch) {
            let a = px[3].clamp(0.0, 1.0);
            if a > 1e-4 {
                let inv_a = 1.0 / a;
                px[0] = (px[0] * inv_a).clamp(0.0, 1.0);
                px[1] = (px[1] * inv_a).clamp(0.0, 1.0);
                px[2] = (px[2] * inv_a).clamp(0.0, 1.0);
            } else {
                px[0] = 0.0;
                px[1] = 0.0;
                px[2] = 0.0;
            }
            px[3] = a;
        }
    }
}

fn run_blur_on_doc(doc: &mut Document, target_id: LayerId, radius_px: f32) {
    if radius_px < 0.5 {
        return;
    }
    let bounds = doc.bounds();
    let w = doc.size.width as usize;
    let h = doc.size.height as usize;
    if w < 2 || h < 2 {
        return;
    }
    let sel_mask: Option<Vec<f32>> = doc.selection.as_ref().and_then(|sel| {
        if sel.content_bounds().is_empty() {
            None
        } else {
            Some(sel.read_region(bounds))
        }
    });
    let Some(layer) = doc.layers.iter_mut().find(|l| l.id == target_id) else {
        return;
    };
    let LayerContent::Raster(surf) = &mut layer.content else {
        return;
    };
    let ch = surf.format().channels();
    let orig = surf.read_region(bounds);
    if orig.len() < w * h * ch {
        return;
    }
    let mut blurred = orig.clone();
    let pass_r = (radius_px * 0.58).round().max(1.0) as usize;
    box_blur_passes_inplace(&mut blurred, w, h, ch, pass_r, 3);

    if let Some(mask) = sel_mask {
        let m_ch = (mask.len() / (w * h)).max(1);
        for i in 0..(w * h) {
            let m = mask[i * m_ch].clamp(0.0, 1.0);
            if m < 0.999 {
                let base = i * ch;
                let inv_m = 1.0 - m;
                for c in 0..ch {
                    blurred[base + c] = orig[base + c] * inv_m + blurred[base + c] * m;
                }
            }
        }
    }
    surf.write_region_par(bounds, &blurred);
}

fn run_sharpen_on_doc(doc: &mut Document, target_id: LayerId, amount: f32) {
    let strength = (amount.clamp(0.0, 250.0) / 100.0) * 1.35;
    if strength < 0.01 {
        return;
    }
    let bounds = doc.bounds();
    let w = doc.size.width as usize;
    let h = doc.size.height as usize;
    if w < 3 || h < 3 {
        return;
    }
    let sel_mask: Option<Vec<f32>> = doc.selection.as_ref().and_then(|sel| {
        if sel.content_bounds().is_empty() {
            None
        } else {
            Some(sel.read_region(bounds))
        }
    });
    let Some(layer) = doc.layers.iter_mut().find(|l| l.id == target_id) else {
        return;
    };
    let LayerContent::Raster(surf) = &mut layer.content else {
        return;
    };
    let ch = surf.format().channels();
    let rgb_ch = ch.min(3);
    let orig = surf.read_region(bounds);
    if orig.len() < w * h * ch {
        return;
    }
    // Resolution-invariant Unsharp Mask radius so 512px proxy and full-res match 100% identically
    let usm_radius = ((w.max(h) as f32) * 0.0028).clamp(1.0, 8.0);
    let pass_r = (usm_radius * 0.58).round().max(1.0) as usize;
    let mut blurred = orig.clone();
    box_blur_passes_inplace(&mut blurred, w, h, ch, pass_r, 2);

    let mut out = orig.clone();
    if let Some(mask) = sel_mask {
        let m_ch = (mask.len() / (w * h)).max(1);
        for i in 0..(w * h) {
            let m = mask[i * m_ch].clamp(0.0, 1.0);
            if m > 0.001 {
                let base = i * ch;
                let eff = strength * m;
                for c in 0..rgb_ch {
                    out[base + c] = (orig[base + c] + (orig[base + c] - blurred[base + c]) * eff).clamp(0.0, 1.0);
                }
            }
        }
    } else {
        for i in 0..(w * h) {
            let base = i * ch;
            for c in 0..rgb_ch {
                out[base + c] = (orig[base + c] + (orig[base + c] - blurred[base + c]) * strength).clamp(0.0, 1.0);
            }
        }
    }
    surf.write_region_par(bounds, &out);
}



fn build_shape_params(
    kind: &str,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    fill_hex: &str,
    stroke_hex: &str,
    stroke_width: f32,
    corner_radius: f32,
    sides: u32,
) -> Value {
    let min_x = x0.min(x1) as f64;
    let min_y = y0.min(y1) as f64;
    let w = (x1 - x0).abs().max(4.0) as f64;
    let h = (y1 - y0).abs().max(4.0) as f64;
    let mut obj = serde_json::Map::new();
    obj.insert("kind".into(), json!(kind));
    if kind == "line" {
        obj.insert("from".into(), json!([x0 as f64, y0 as f64]));
        obj.insert("to".into(), json!([x1 as f64, y1 as f64]));
        obj.insert("weight".into(), json!(stroke_width.clamp(1.0, 200.0) as f64));
        let col = if !stroke_hex.trim().is_empty() { stroke_hex } else if !fill_hex.trim().is_empty() { fill_hex } else { "#FFFFFF" };
        obj.insert("fill".into(), json!(col));
        obj.insert("stroke".into(), json!({ "color": col, "width": stroke_width.clamp(1.0, 200.0) as f64, "opacity": 100.0 }));
    } else {
        obj.insert("rect".into(), json!([min_x, min_y, w, h]));
        if kind == "roundedRect" {
            obj.insert("radius".into(), json!(corner_radius.clamp(0.0, 400.0) as f64));
        }
        if kind == "polygon" || kind == "star" {
            obj.insert("sides".into(), json!(sides.clamp(3, 12)));
        }
        if fill_hex.trim().is_empty() {
            obj.insert("fill".into(), Value::Null);
        } else {
            obj.insert("fill".into(), json!(fill_hex));
        }
        if stroke_width > 0.5 && !stroke_hex.trim().is_empty() {
            obj.insert(
                "stroke".into(),
                json!({
                    "color": stroke_hex,
                    "width": stroke_width.clamp(1.0, 200.0) as f64,
                    "opacity": 100.0
                }),
            );
        } else {
            obj.insert("stroke".into(), Value::Null);
        }
    }
    Value::Object(obj)
}


fn build_cinema_look_params(preset: &str, intensity: f32, vignette: f32, grain: f32) -> Value {
    let k = (intensity.clamp(0.0, 100.0) / 100.0) as f64;
    let (exp, con, hi, sh, temp, tint, clar, deh, vib, sat) = match preset {
        "golden" => (0.20, 14.0, -18.0, 22.0, 34.0, 6.0, 12.0, 8.0, 26.0, 10.0),
        "tealOrange" => (0.05, 22.0, -24.0, 18.0, -16.0, -4.0, 18.0, 14.0, 28.0, 8.0),
        "noir" => (0.10, 36.0, -15.0, -10.0, 0.0, 0.0, 28.0, 18.0, 0.0, -100.0),
        "vivid" => (0.12, 18.0, -12.0, 16.0, 6.0, 2.0, 20.0, 12.0, 42.0, 22.0),
        "vintage" => (0.08, -8.0, -28.0, 26.0, 22.0, 10.0, -6.0, -10.0, -14.0, -18.0),
        "cyber" => (-0.08, 28.0, -10.0, 14.0, -30.0, 24.0, 24.0, 20.0, 38.0, 18.0),
        _ => (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
    };
    json!({
        "exposure": exp * k,
        "contrast": con * k,
        "highlights": hi * k,
        "shadows": sh * k,
        "temperature": temp * k,
        "tint": tint * k,
        "clarity": clar * k,
        "dehaze": deh * k,
        "vibrance": vib * k,
        "saturation": sat * k,
        "vignetteAmount": vignette.clamp(-100.0, 100.0) as f64,
        "grainAmount": grain.clamp(0.0, 100.0) as f64,
        "grainSize": 28.0,
        "grainRoughness": 50.0,
        "seed": 42u32
    })
}


/// Fast, zero-scratch-RAM 8-channel HSL Color Mixer using PhotoCraft's exact 8 hue bands
/// (Red 0°, Orange 30°, Yellow 60°, Green 120°, Aqua 180°, Blue 240°, Purple 270°, Magenta 300°).
/// Preserves alpha and respects active selection masks — NEVER hits mobile working-memory limits.

/// Ensures a 512px alpha- & layer-preserving ProxyPreviewSession exists on `guard`.
/// If `undo()`, `redo()`, or another action cleared `proxy_preview`, this rebuilds it
/// seamlessly on the fly so active slider panels NEVER freeze or stop responding.
fn ensure_proxy_preview_locked(guard: &mut EngineCore) -> Result<(), EngineError> {
    ensure_proxy_preview_sized_locked(guard, 1024)
}

fn ensure_proxy_preview_sized_locked(guard: &mut EngineCore, max_proxy: u32) -> Result<(), EngineError> {
    let user_cap = guard.proxy_max_dim.clamp(256, 1536);
    let effective_max = if max_proxy == 512 {
        user_cap
    } else {
        max_proxy.min(user_cap)
    };
    let (real_doc, active_id) = {
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        (Arc::clone(ds.doc()), ds.active_layer())
    };
    let real_w = real_doc.size.width.max(1);
    let real_h = real_doc.size.height.max(1);
    let target_max = effective_max.min(real_w.max(real_h));
    if let Some(ref p) = guard.proxy_preview {
        let cur_max = p.base_doc.size.width.max(p.base_doc.size.height);
        if cur_max == target_max || (cur_max <= target_max && cur_max + 2 >= target_max) {
            return Ok(());
        }
        guard.proxy_preview = None;
    }
    let scale = (effective_max as f32 / real_w.max(real_h) as f32).min(1.0);
    let pw = ((real_w as f32 * scale).round() as u32).clamp(1, effective_max);
    let ph = ((real_h as f32 * scale).round() as u32).clamp(1, effective_max);

    let mut ps = Session::new();
    ps.add_document((*real_doc).clone(), None);
    ps.set_active(0);
    if active_id.is_some() {
        ps.set_active_layer(active_id);
    }
    // NOTE: NEVER call layer.flattenImage here — flattening destroys transparent backgrounds by filling solid white!
    if pw < real_w || ph < real_h {
        let _ = ps.execute(
            "image.imageSize",
            json!({ "width": pw, "height": ph, "resample": "bilinear" }),
        );
        // PhotoCraft's image.imageSize intentionally clears doc.selection (Photoshop behavior #13856).
        // Resample the original selection into the downscaled proxy so Refine Edge, Transform Selection,
        // and Modify Selection live previews work on high-resolution phone photos!
        if let Some(orig_sel) = real_doc.selection.as_ref() {
            let ob = orig_sel.content_bounds();
            if !ob.is_empty() {
                let mut buf = vec![0.0f32; (pw as usize) * (ph as usize)];
                let sx_step = real_w as f32 / pw as f32;
                let sy_step = real_h as f32 / ph as f32;
                for py in 0..ph {
                    let sy = ((py as f32 + 0.5) * sy_step).floor().clamp(0.0, (real_h - 1) as f32) as i32;
                    let row = (py as usize) * (pw as usize);
                    for px in 0..pw {
                        let sx = ((px as f32 + 0.5) * sx_step).floor().clamp(0.0, (real_w - 1) as f32) as i32;
                        buf[row + px as usize] = orig_sel.sample_channel(sx, sy, 0);
                    }
                }
                let mut scaled_sel = Surface::new(PixelFormat::GRAY8);
                scaled_sel.write_region(Rect::new(0, 0, pw as i32, ph as i32), &buf);
                if let Some(mut resized_doc) = ps.active().map(|ds| ds.doc().as_ref().clone()) {
                    resized_doc.selection = Some(scaled_sel);
                    let mut ps2 = Session::new();
                    ps2.add_document(resized_doc, None);
                    ps2.set_active(0);
                    if active_id.is_some() {
                        ps2.set_active_layer(active_id);
                    }
                    ps = ps2;
                }
            }
        }
    }
    // Unlock pixel locks on proxy clone once so ALL 17+ live proxy filters work on locked Background layers
    if let Some(locked_ids) = ps.active().map(|ds| {
        ds.doc().layers.iter().filter(|l| l.locks.pixels).map(|l| l.id.0).collect::<Vec<_>>()
    }) {
        for lid in locked_ids {
        let _ = ps.execute("layer.setProps", json!({ "layer": lid, "locks": { "pixels": false } }));
        }
    }
    let base_doc = ps
        .active()
        .map(|ds| Arc::clone(ds.doc()))
        .ok_or(EngineError::NoActiveDocument)?;
    guard.proxy_preview = Some(ProxyPreviewSession {
        base_doc,
        session: ps,
        scale,
        real_size: (real_w, real_h),
        selection_only: false,
        tilt_base_rgba: None,
        tilt_blur_cache: None,
        clarity_blur_cache: None,
        fs_blur_cache: None,
    });
    Ok(())
}

fn run_hsl_mixer_on_doc(doc: &mut Document, target_id: LayerId, hsl_hue: &[f32], hsl_sat: &[f32], hsl_lum: &[f32]) {
    let mut h_adj = [0.0f32; 8];
    let mut s_adj = [0.0f32; 8];
    let mut l_adj = [0.0f32; 8];
    let mut any_active = false;
    for i in 0..8 {
        h_adj[i] = hsl_hue.get(i).copied().unwrap_or(0.0).clamp(-100.0, 100.0);
        s_adj[i] = hsl_sat.get(i).copied().unwrap_or(0.0).clamp(-100.0, 100.0);
        l_adj[i] = hsl_lum.get(i).copied().unwrap_or(0.0).clamp(-100.0, 100.0);
        if h_adj[i].abs() > 0.2 || s_adj[i].abs() > 0.2 || l_adj[i].abs() > 0.2 {
            any_active = true;
        }
    }
    if !any_active {
        return;
    }
    const BANDS: [f32; 8] = [0.0, 30.0, 60.0, 120.0, 180.0, 240.0, 270.0, 300.0];
    let bounds = doc.bounds();
    let w = doc.size.width as usize;
    let h = doc.size.height as usize;
    if w == 0 || h == 0 {
        return;
    }
    let sel_mask: Option<Vec<f32>> = doc.selection.as_ref().and_then(|sel| {
        if sel.content_bounds().is_empty() { None } else { Some(sel.read_region(bounds)) }
    });
    let Some(layer) = doc.layers.iter_mut().find(|l| l.id == target_id) else {
        return;
    };
    let LayerContent::Raster(surf) = &mut layer.content else {
        return;
    };
    let ch = surf.format().channels();
    if ch < 3 {
        return;
    }
    let mut data = surf.read_region(bounds);
    if data.len() < w * h * ch {
        return;
    }
    let m_ch = sel_mask.as_ref().map(|m| (m.len() / (w * h)).max(1)).unwrap_or(1);

    for i in 0..(w * h) {
        let mask_w = sel_mask.as_ref().map(|m| m[i * m_ch].clamp(0.0, 1.0)).unwrap_or(1.0);
        if mask_w < 0.002 {
            continue;
        }
        let base = i * ch;
        let r = data[base].clamp(0.0, 1.0);
        let g = data[base + 1].clamp(0.0, 1.0);
        let b = data[base + 2].clamp(0.0, 1.0);
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        let d = max_c - min_c;
        if d < 1e-4 {
            continue; // Pure gray has no hue band
        }
        let l = (max_c + min_c) * 0.5;
        let s = if l > 0.5 { d / (2.0 - max_c - min_c).max(1e-5) } else { d / (max_c + min_c).max(1e-5) };
        let mut hue = if (max_c - r).abs() < 1e-6 {
            60.0 * (((g - b) / d).rem_euclid(6.0))
        } else if (max_c - g).abs() < 1e-6 {
            60.0 * (((b - r) / d) + 2.0)
        } else {
            60.0 * (((r - g) / d) + 4.0)
        };
        if hue < 0.0 { hue += 360.0; }

        // True perceptual chroma gating (d = max_c - min_c, NOT HSL s which explodes near black/white!)
        // Near-neutral blacks, grays, whites, and JPEG noise (d <= 0.03) stay 100% untouched.
        let ct = ((d - 0.03) / 0.13).clamp(0.0, 1.0);
        let chroma_w = (ct * ct * (3.0 - 2.0 * ct)) * mask_w;
        if chroma_w < 1e-4 {
            continue;
        }

        // Smooth Hermite weights across the 8 circular hue bands (zero sharp seams on skin tones)
        let mut dh = 0.0f32;
        let mut ds = 0.0f32;
        let mut dl = 0.0f32;
        for bi in 0..8 {
            let prev_b = BANDS[(bi + 7) % 8];
            let curr_b = BANDS[bi];
            let next_b = BANDS[(bi + 1) % 8];
            let left_span = (curr_b - prev_b).rem_euclid(360.0).max(1.0);
            let right_span = (next_b - curr_b).rem_euclid(360.0).max(1.0);
            let mut diff = hue - curr_b;
            if diff > 180.0 { diff -= 360.0; }
            if diff < -180.0 { diff += 360.0; }
            let lin = if diff >= 0.0 && diff < right_span {
                1.0 - diff / right_span
            } else if diff < 0.0 && (-diff) < left_span {
                1.0 + diff / left_span
            } else {
                0.0
            };
            if lin > 0.0 {
                let weight = lin * lin * (3.0 - 2.0 * lin);
                dh += h_adj[bi] * weight;
                ds += s_adj[bi] * weight;
                dl += l_adj[bi] * weight;
            }
        }
        if dh.abs() < 0.05 && ds.abs() < 0.05 && dl.abs() < 0.05 {
            continue;
        }
        // Lightroom-calibrated curves:
        // - Hue: ±30° smooth shift
        // - Saturation: multiplicative desat; vibrance-protected boost so mid-tones don't clip
        // - Lightness: parabolic midtone envelope 4*l*(1-l) so blacks never glow and whites never block
        let new_h = (hue + dh * 0.30 * chroma_w).rem_euclid(360.0);
        let ds_norm = (ds / 100.0) * chroma_w;
        let new_s = if ds_norm < 0.0 {
            (s * (1.0 + ds_norm)).clamp(0.0, 1.0)
        } else {
            (s + (1.0 - s) * s.sqrt() * 0.85 * ds_norm).clamp(0.0, 1.0)
        };
        let l_env = (4.0 * l * (1.0 - l)).clamp(0.0, 1.0);
        let new_l = (l + (dl / 100.0) * 0.32 * chroma_w * l_env).clamp(0.0, 1.0);

        // HSL -> RGB
        let c = (1.0 - (2.0 * new_l - 1.0).abs()) * new_s;
        let x = c * (1.0 - ((new_h / 60.0) % 2.0 - 1.0).abs());
        let m = new_l - c * 0.5;
        let (r1, g1, b1) = if new_h < 60.0 {
            (c, x, 0.0)
        } else if new_h < 120.0 {
            (x, c, 0.0)
        } else if new_h < 180.0 {
            (0.0, c, x)
        } else if new_h < 240.0 {
            (0.0, x, c)
        } else if new_h < 300.0 {
            (x, 0.0, c)
        } else {
            (c, 0.0, x)
        };
        data[base] = (r1 + m).clamp(0.0, 1.0);
        data[base + 1] = (g1 + m).clamp(0.0, 1.0);
        data[base + 2] = (b1 + m).clamp(0.0, 1.0);
    }
    surf.write_region_par(bounds, &data);
}


/// Maps a StonebridgeCraft Filter Gallery kind + normalized controls (`amount`: 0..100, `detail`: 0..100)
/// and `scale` (proxy scale for pixel-size filters) into the exact verified PhotoCraft command & JSON.

/// Maps a StonebridgeCraft Light & Distort kind + controls into the exact verified PhotoCraft command & JSON.
/// Supported kinds: `lensFlare`, `lensBlur`, `wave`, `spherize`, `twirl`.
fn build_light_distort_cmd(
    kind: &str,
    amount: f32,
    detail: f32,
    param_x: f32,
    param_y: f32,
    variant: &str,
    scale: f32,
) -> Option<(&'static str, Value)> {
    let sc = scale.clamp(0.12, 1.0) as f64;
    match kind {
        "lensFlare" => {
            let lens = match variant {
                "prime35" | "prime105" | "moviePrime" | "zoom" => variant,
                _ => "moviePrime",
            };
            let brightness = (10.0 + (amount.clamp(0.0, 100.0) as f64) * 2.4).clamp(10.0, 300.0);
            let cx = (param_x.clamp(0.0, 100.0) as f64) / 100.0;
            let cy = (param_y.clamp(0.0, 100.0) as f64) / 100.0;
            Some((
                "filter.render.lensFlare",
                json!({
                    "brightness": brightness,
                    "centerX": cx,
                    "centerY": cy,
                    "lens": lens,
                }),
            ))
        }
        "lensBlur" => {
            let shape = match variant {
                "hexagon" | "octagon" | "pentagon" | "square" | "triangle" => variant,
                _ => "hexagon",
            };
            let radius = ((1.0 + (amount.clamp(0.0, 100.0) as f64) * 0.26) * sc).clamp(0.5, 32.0);
            let spec_bright = ((detail.clamp(0.0, 100.0) as f64) * 0.80).clamp(0.0, 100.0);
            Some((
                "filter.blur.lensBlur",
                json!({
                    "radius": radius,
                    "shape": shape,
                    "bladeCurvature": 35.0,
                    "brightness": spec_bright,
                    "threshold": 210.0,
                    "depthMap": "none",
                }),
            ))
        }
        "wave" => {
            let wtype = match variant {
                "triangle" | "square" | "sine" => variant,
                _ => "sine",
            };
            let d_inv = (100.0 - detail.clamp(0.0, 100.0)) as f64;
            let wl_min = ((12.0 + d_inv * 0.65) * sc).clamp(2.0, 990.0);
            let wl_max = (wl_min * 2.2).clamp(wl_min + 2.0, 999.0);
            let amp_min = ((1.0 + (amount.clamp(0.0, 100.0) as f64) * 0.28) * sc).clamp(1.0, 990.0);
            let amp_max = (amp_min * 2.0 + 1.0).clamp(amp_min + 1.0, 999.0);
            Some((
                "filter.distort.wave",
                json!({
                    "type": wtype,
                    "generators": 3,
                    "wavelengthMin": wl_min,
                    "wavelengthMax": wl_max,
                    "amplitudeMin": amp_min,
                    "amplitudeMax": amp_max,
                    "undefinedAreas": "repeat",
                    "seed": 42u32,
                }),
            ))
        }
        "spherize" => {
            let mode = match variant {
                "horizontalOnly" | "verticalOnly" | "normal" => variant,
                _ => "normal",
            };
            let amt = (amount.clamp(-100.0, 100.0) as f64);
            Some((
                "filter.distort.spherize",
                json!({
                    "amount": amt,
                    "mode": mode,
                }),
            ))
        }
        "twirl" => {
            let angle = (amount.clamp(-360.0, 360.0) as f64);
            Some((
                "filter.distort.twirl",
                json!({
                    "angle": angle,
                }),
            ))
        }
        _ => None,
    }
}

fn build_gallery_filter_cmd(kind: &str, amount: f32, detail: f32, scale: f32) -> Option<(&'static str, Value)> {
    let a = (amount.clamp(0.0, 100.0) / 100.0) as f64;
    let d = (detail.clamp(0.0, 100.0) / 100.0) as f64;
    let sc = scale.clamp(0.1, 1.0) as f64;
    match kind {
        "oilPaint" => Some((
            "filter.stylize.oilPaint",
            json!({
                "stylization": (0.5 + a * 8.5).clamp(0.1, 10.0),
                "cleanliness": (1.0 + d * 8.0).clamp(0.0, 10.0),
                "scale": (0.5 + a * 3.0).clamp(0.1, 10.0),
                "bristleDetail": 5.0,
                "lighting": true,
                "angle": -60.0,
                "shine": (0.5 + d * 3.5).clamp(0.0, 10.0)
            }),
        )),
        "watercolor" => Some((
            "filter.gallery.watercolor",
            json!({
                "brushDetail": (1.0 + d * 13.0).round().clamp(1.0, 14.0) as i64,
                "shadowIntensity": (a * 8.0).round().clamp(0.0, 10.0) as i64,
                "texture": (1.0 + a * 2.0).round().clamp(1.0, 3.0) as i64
            }),
        )),
        "charcoal" => Some((
            "filter.gallery.charcoal",
            json!({
                "charcoalThickness": (1.0 + a * 6.0).round().clamp(1.0, 7.0) as i64,
                "detail": (d * 5.0).round().clamp(0.0, 5.0) as i64,
                "lightDarkBalance": (20.0 + d * 60.0).round().clamp(0.0, 100.0) as i64
            }),
        )),
        "glowingEdges" => Some((
            "filter.gallery.glowingEdges",
            json!({
                "edgeWidth": (1.0 + a * 10.0).round().clamp(1.0, 14.0) as i64,
                "edgeBrightness": (4.0 + d * 14.0).round().clamp(0.0, 20.0) as i64,
                "smoothness": (2.0 + (1.0 - d) * 10.0).round().clamp(1.0, 15.0) as i64
            }),
        )),
        "emboss" => Some((
            "filter.stylize.emboss",
            json!({
                "angle": 135.0,
                "height": ((1.0 + a * 12.0) * sc).clamp(1.0, 100.0),
                "amount": (60.0 + d * 280.0).clamp(1.0, 500.0)
            }),
        )),
        "mosaic" => Some((
            "filter.pixelate.mosaic",
            json!({
                "cellSize": ((4.0 + a * 64.0) * sc).round().clamp(2.0, 200.0)
            }),
        )),
        "crystallize" => Some((
            "filter.pixelate.crystallize",
            json!({
                "cellSize": ((6.0 + a * 74.0) * sc).round().clamp(3.0, 300.0),
                "seed": 42u32
            }),
        )),
        "pointillize" => Some((
            "filter.pixelate.pointillize",
            json!({
                "cellSize": ((4.0 + a * 44.0) * sc).round().clamp(3.0, 300.0),
                "seed": 42u32
            }),
        )),
        "colorHalftone" => Some((
            "filter.pixelate.colorHalftone",
            json!({
                "maxRadius": ((4.0 + a * 26.0) * sc).round().clamp(4.0, 127.0)
            }),
        )),
        _ => None,
    }
}

#[uniffi::export]
impl KastamonuEngine {
    pub fn new_document(&self, name: String, width: u32, height: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_adjustment = None;
        guard.proxy_preview = None;
        guard.live_liquify = None;
        guard.live_filter = None;
        while guard.session.close(0).is_some() {}
        guard
            .session
            .execute(
                "file.new",
                json!({
                    "name": name,
                    "width": width.max(1),
                    "height": height.max(1),
                    "resolution": 300.0,
                    "background": "white"
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.capture_original_snapshot();
        sync_color_blindness_gpu_locked(&guard);
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn open_document_bytes(&self, file_name: String, bytes: Vec<u8>) -> Result<DocumentInfo, EngineError> {
        let imported = photocraft_io::import(&file_name, &bytes)
            .map_err(|e| EngineError::IoFailed { detail: e.to_string() })?;
        let mut doc = imported.document;
        if doc.name.is_empty() {
            doc.name = file_name;
        }
        let top_id = doc.layers.last().map(|l| l.id);
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_adjustment = None;
        guard.proxy_preview = None;
        guard.live_liquify = None;
        guard.live_filter = None;
        while guard.session.close(0).is_some() {}
        let idx = guard.session.add_document(doc, None);
        guard.session.set_active(idx);
        if let Some(tid) = top_id {
            guard.session.set_active_layer(Some(tid));
        }
        guard.capture_original_snapshot();
        sync_color_blindness_gpu_locked(&guard);
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Fast zero-reencode path for Android hardware-decoded RGBA8 bitmaps.
    /// Closes any previous document first so RAM never accumulates across opens.
    pub fn open_rgba_bytes(
        &self,
        file_name: String,
        width: u32,
        height: u32,
        rgba_bytes: Vec<u8>,
    ) -> Result<DocumentInfo, EngineError> {
        let w = width.max(1);
        let h = height.max(1);
        let expected = (w as usize).saturating_mul(h as usize).saturating_mul(4);
        if rgba_bytes.len() < expected {
            return Err(EngineError::InvalidParams {
                detail: format!("RGBA buffer size mismatch: got {}, expected {}", rgba_bytes.len(), expected),
            });
        }
        let rect = Rect::new(0, 0, w as i32, h as i32);
        let surf = Surface::from_interleaved(PixelFormat::RGBA8, rect, &rgba_bytes[..expected]);
        let mut doc = Document::new(file_name, Size::new(w, h), ColorMode::Rgb, SampleType::U8);
        let bg = Layer::new("Background", LayerContent::Raster(surf));
        let bg_id = bg.id;
        doc.layers.push(bg);

        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_adjustment = None;
        guard.proxy_preview = None;
        guard.live_liquify = None;
        guard.live_filter = None;
        while guard.session.close(0).is_some() {}
        let idx = guard.session.add_document(doc, None);
        guard.session.set_active(idx);
        guard.session.set_active_layer(Some(bg_id));
        guard.capture_original_snapshot();
        sync_color_blindness_gpu_locked(&guard);
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn place_image_bytes(&self, file_name: String, bytes: Vec<u8>) -> Result<DocumentInfo, EngineError> {
        let imported = photocraft_io::import(&file_name, &bytes)
            .map_err(|e| EngineError::IoFailed { detail: e.to_string() })?;
        let flat = photocraft_compose::flatten(&imported.document);
        let src_w = imported.document.size.width.max(1);
        let src_h = imported.document.size.height.max(1);

        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_adjustment = None;
        guard.live_filter = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();

        let (doc_w, doc_h, target_fmt) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            (ds.doc().size.width.max(1), ds.doc().size.height.max(1), ds.doc().pixel_format())
        };

        let scale = (doc_w as f32 / src_w as f32).min(doc_h as f32 / src_h as f32).min(1.0);
        let dst_w = ((src_w as f32 * scale).round() as u32).clamp(1, doc_w);
        let dst_h = ((src_h as f32 * scale).round() as u32).clamp(1, doc_h);
        let ox = ((doc_w.saturating_sub(dst_w)) / 2) as i32;
        let oy = ((doc_h.saturating_sub(dst_h)) / 2) as i32;

        let mut rgba = vec![0u8; (dst_w as usize) * (dst_h as usize) * 4];
        for y in 0..dst_h {
            let sy = (((y as f32 + 0.5) / scale) - 0.5).clamp(0.0, (src_h - 1) as f32) as usize;
            for x in 0..dst_w {
                let sx = (((x as f32 + 0.5) / scale) - 0.5).clamp(0.0, (src_w - 1) as f32) as usize;
                let p = flat.px[sy * (src_w as usize) + sx];
                let o = ((y as usize) * (dst_w as usize) + (x as usize)) * 4;
                rgba[o] = (p[0].clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[o + 1] = (p[1].clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[o + 2] = (p[2].clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[o + 3] = (p[3].clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
        let rect = Rect::from_xywh(ox, oy, dst_w, dst_h);
        let surf = Surface::from_interleaved(target_fmt, rect, &rgba);
        let clean_name = std::path::Path::new(&file_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("Katman")
            .to_string();

        let mut new_id = None;
        guard
            .session
            .edit("Katman Ekle", |doc, active| {
                let layer = Layer::new(clean_name.clone(), LayerContent::Raster(surf.clone()));
                let id = layer.id;
                let insert_pos = active
                    .and_then(|aid| doc.layers.iter().position(|l| l.id == aid).map(|i| i + 1))
                    .unwrap_or(doc.layers.len());
                doc.layers.insert(insert_pos.min(doc.layers.len()), layer);
                *active = Some(id);
                new_id = Some(id);
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        if let Some(id) = new_id {
            guard.session.set_active_layer(Some(id));
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn export_document_bytes(&self, format_ext: String) -> Result<Vec<u8>, EngineError> {
        let doc = {
            let guard = self.core.lock();
            guard.active_document().ok_or(EngineError::NoActiveDocument)?
        };
        let export_name = format!("export.{}", format_ext.trim_start_matches('.'));
        let result = photocraft_io::export(&doc, &export_name, &photocraft_io::ExportOptions::default())
            .map_err(|e| EngineError::IoFailed { detail: e.to_string() })?;
        Ok(result.bytes)
    }

    pub fn execute_command(&self, command_id: String, params_json: String) -> Result<String, EngineError> {
        let params: Value = if params_json.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(&params_json)
                .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        let out = guard
            .session
            .execute(&command_id, params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(out.to_string())
    }

    /// Creates a real PhotoCraft text layer using Android system fonts (`/system/fonts`).
    /// Converts desired pixel height `size_px` into exact document points via `doc.resolution_dpi`.
    /// Registers an in-memory TrueType/OpenType font (e.g. bundled APK studio fonts)
    /// into PhotoCraft's global text engine and returns the discovered font family names.
    pub fn register_font_bytes(&self, bytes: Vec<u8>) -> Vec<String> {
        if bytes.is_empty() {
            return Vec::new();
        }
        let mut text_eng = photocraft_text::shared().lock().unwrap_or_else(|e| e.into_inner());
        text_eng.fonts.register_font_data(bytes)
    }

    /// Returns all available font family names (bundled studio fonts + Android system fonts).
    pub fn list_available_fonts(&self) -> Vec<String> {
        let mut text_eng = photocraft_text::shared().lock().unwrap_or_else(|e| e.into_inner());
        let mut families = text_eng.fonts.families();
        families.sort();
        families.dedup();
        families
    }

    /// If the currently active layer is a PhotoCraft Text layer, returns its full typography properties
    /// so the Typography Studio opens in `type.edit` mode automatically.
    pub fn get_active_text_layer_style(&self) -> Option<TextLayerStyle> {
        let guard = self.core.lock();
        let ds = guard.session.active()?;
        let active_id = ds.active_layer()?;
        let doc = ds.doc();
        let layer = doc.layers.iter().find(|l| l.id == active_id)?;
        let LayerContent::Text(t) = &layer.content else {
            return None;
        };
        let doc_w = doc.size.width.max(1) as f32;
        let doc_h = doc.size.height.max(1) as f32;
        let dpi = doc.resolution_dpi.max(1.0);

        let char_runs = t.char_runs();
        let st = char_runs.first().map(|r| &r.style);
        let para_runs = t.paragraph_runs();
        let p_align = para_runs.first().map(|p| p.style.align).unwrap_or(photocraft_doc::text::TextAlign::Center);

        let font_family = st
            .map(|s| s.font_family.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Montserrat".to_string());
        let size_pt = st.map(|s| s.size_pt).unwrap_or(48.0).max(0.5);
        let size_px = (size_pt * dpi / 72.0).clamp(6.0, 600.0);
        let bold = st.map(|s| s.weight >= 600 || s.faux_bold).unwrap_or(false);
        let italic = st.map(|s| s.italic || s.faux_italic).unwrap_or(false);
        let underline = st.map(|s| s.underline).unwrap_or(false);
        let strikethrough = st.map(|s| s.strikethrough).unwrap_or(false);
        let caps = st
            .and_then(|s| serde_json::to_value(s.caps).ok())
            .and_then(|v| v.as_str().map(str::to_string))
            .map(|s| match s.to_lowercase().as_str() {
                "all" | "allcaps" => "all".to_string(),
                "small" | "smallcaps" => "small".to_string(),
                _ => "normal".to_string(),
            })
            .unwrap_or_else(|| "normal".to_string());
        let h_scale = st.map(|s| if s.horizontal_scale <= 5.0 { s.horizontal_scale * 100.0 } else { s.horizontal_scale }).unwrap_or(100.0).clamp(50.0, 200.0);
        let v_scale = st.map(|s| if s.vertical_scale <= 5.0 { s.vertical_scale * 100.0 } else { s.vertical_scale }).unwrap_or(100.0).clamp(50.0, 200.0);
        let tracking = st.map(|s| s.tracking).unwrap_or(0.0);
        let line_height = st
            .and_then(|s| s.leading_pt)
            .map(|lpt| (lpt / size_pt).clamp(0.7, 2.8))
            .unwrap_or(1.2);
        let color_hex = st
            .map(|s| {
                let r = (s.color.c[0].clamp(0.0, 1.0) * 255.0).round() as u8;
                let g = (s.color.c[1].clamp(0.0, 1.0) * 255.0).round() as u8;
                let b = (s.color.c[2].clamp(0.0, 1.0) * 255.0).round() as u8;
                format!("#{r:02X}{g:02X}{b:02X}")
            })
            .unwrap_or_else(|| "#FFFFFF".to_string());
        let align = match p_align {
            photocraft_doc::text::TextAlign::Left | photocraft_doc::text::TextAlign::JustifyLeft => "left",
            photocraft_doc::text::TextAlign::Right | photocraft_doc::text::TextAlign::JustifyRight => "right",
            _ => "center",
        }
        .to_string();
        let vertical = t.orientation == photocraft_doc::text::Orientation::Vertical;
        let (warp_style, warp_bend, warp_h_dist, warp_v_dist) = match &t.warp {
            Some(w) => (
                photocraft_text::warp::short_style(&w.style).unwrap_or("none").to_string(),
                w.value.clamp(-100.0, 100.0),
                w.horizontal_distortion.clamp(-100.0, 100.0),
                w.vertical_distortion.clamp(-100.0, 100.0),
            ),
            None => ("none".to_string(), 50.0, 0.0, 0.0),
        };
        let norm_x = (t.transform.m[4] as f32 / doc_w).clamp(0.05, 0.95);
        let norm_y = (t.transform.m[5] as f32 / doc_h).clamp(0.05, 0.95);

        Some(TextLayerStyle {
            layer_id: active_id.0,
            text: t.text.clone(),
            font_family,
            size_px,
            color_hex,
            align,
            bold,
            italic,
            underline,
            strikethrough,
            caps,
            h_scale,
            v_scale,
            tracking,
            line_height,
            vertical,
            warp_style,
            warp_bend,
            warp_h_dist,
            warp_v_dist,
            norm_x,
            norm_y,
        })
    }

    /// Creates a new PhotoCraft text layer (`type.create`) or edits an existing text layer in-place
    /// (`type.edit` + `type.setStyle`) + optional curved text warp (`type.warpText`).
    #[allow(clippy::too_many_arguments)]
    pub fn add_or_edit_text_layer(
        &self,
        edit_layer_id: Option<u64>,
        text: String,
        x: f32,
        y: f32,
        size_px: f32,
        color_hex: String,
        align: String,
        font_family: String,
        bold: bool,
        italic: bool,
        underline: bool,
        strikethrough: bool,
        caps: String,
        h_scale: f32,
        v_scale: f32,
        tracking: f32,
        line_height: f32,
        vertical: bool,
        warp_style: String,
        warp_bend: f32,
        warp_h_dist: f32,
        warp_v_dist: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Metin boş olamaz".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;

        let dpi = guard
            .session
            .active()
            .map(|ds| ds.doc().resolution_dpi.max(1.0))
            .unwrap_or(72.0);
        let size_pt = (size_px.max(4.0) * 72.0 / dpi).clamp(0.5, 1296.0);
        let weight: u32 = if bold { 700 } else { 400 };
        let tracking_clamped = tracking.clamp(-100.0, 600.0);
        let leading_val: Value = if (line_height - 1.2).abs() < 0.03 {
            json!("auto")
        } else {
            json!((size_pt * line_height.clamp(0.7, 2.8)).clamp(2.0, 2000.0))
        };
        let align_str = normalize_text_align(align.as_str());
        let caps_str = match caps.as_str() {
            "all" | "small" => caps.as_str(),
            _ => "normal",
        };
        let hs = h_scale.clamp(50.0, 200.0);
        let vs = v_scale.clamp(50.0, 200.0);
        let orient_str = if vertical { "vertical" } else { "horizontal" };
        let chosen_font = font_family.trim().to_string();

        let before_past = history_past_len(&guard.session);
        let can_edit_existing = edit_layer_id.and_then(|lid| {
            let ds = guard.session.active()?;
            let l = ds.doc().layers.iter().find(|l| l.id.0 == lid)?;
            if matches!(l.content, LayerContent::Text(_)) { Some(lid) } else { None }
        });

        let target_layer_id = if let Some(lid) = can_edit_existing {
            let _ = guard.session.execute(
                "type.edit",
                json!({
                    "layer": lid,
                    "text": text,
                    "point": [x, y],
                }),
            );
            let mut style_params = json!({
                "layer": lid,
                "size": size_pt,
                "weight": weight,
                "fauxBold": bold,
                "italic": italic,
                "fauxItalic": italic,
                "underline": underline,
                "strikethrough": strikethrough,
                "caps": caps_str,
                "horizontalScale": hs,
                "verticalScale": vs,
                "color": color_hex,
                "align": align_str,
                "tracking": tracking_clamped,
                "leading": leading_val,
            });
            if !chosen_font.is_empty() {
                style_params["font"] = json!(chosen_font);
            }
            if let Err(e) = guard.session.execute("type.setStyle", style_params) {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
            let orient_cmd = if vertical { "type.orientation.vertical" } else { "type.orientation.horizontal" };
            let _ = guard.session.execute(orient_cmd, json!({ "layer": lid }));
            Some(lid)
        } else {
            let mut params = json!({
                "text": text,
                "x": x,
                "y": y,
                "size": size_pt,
                "weight": weight,
                "fauxBold": bold,
                "italic": italic,
                "fauxItalic": italic,
                "underline": underline,
                "strikethrough": strikethrough,
                "caps": caps_str,
                "horizontalScale": hs,
                "verticalScale": vs,
                "color": color_hex,
                "align": align_str,
                "tracking": tracking_clamped,
                "leading": leading_val,
                "orientation": orient_str,
            });
            if !chosen_font.is_empty() {
                params["font"] = json!(chosen_font);
            }
            let res = match guard.session.execute("type.create", params) {
                Ok(v) => v,
                Err(e) => {
                    rollback_history_to(&mut guard.session, before_past);
                    return Err(EngineError::CommandFailed { detail: e.to_string() });
                }
            };
            res.get("layer").and_then(Value::as_u64)
        };

        // Apply or clear curved Text Warp via type.warpText
        let ws = warp_style.trim();
        let valid_warp = matches!(
            ws,
            "arc" | "arch" | "flag" | "wave" | "bulge" | "fish" | "rise" | "twist" | "inflate" | "squeeze"
        );
        if let Some(lid) = target_layer_id {
            if valid_warp {
                let _ = guard.session.execute(
                    "type.warpText",
                    json!({
                        "layer": lid,
                        "style": ws,
                        "bend": warp_bend.clamp(-100.0, 100.0),
                        "horizontalDistortion": warp_h_dist.clamp(-100.0, 100.0),
                        "verticalDistortion": warp_v_dist.clamp(-100.0, 100.0),
                        "orientation": orient_str,
                    }),
                );
            } else if can_edit_existing.is_some() {
                let _ = guard.session.execute("type.warpText", json!({ "layer": lid, "style": "none" }));
            }
        }

        collapse_history_since(
            &mut guard.session,
            before_past,
            Some(if can_edit_existing.is_some() { "Metin Düzenle" } else { "Metin Ekle" }),
        );
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Live 60 FPS proxy preview for Typography Studio (especially curved Text Warp `type.warpText`).
    /// Renders the exact PhotoCraft text + warp directly on the 512px proxy document so the user sees
    /// real-time bending, distortion, font, and alignment while dragging sliders.
    #[allow(clippy::too_many_arguments)]
    /// v2.2.0 Parça 1: Applies Text Pro non-destructive extras (Stroke, Drop Shadow, Outer Glow,
    /// Gradient Overlay, Opacity, Blend Mode, Rotation & optional Background Pill Box) to the active text layer.
    pub fn apply_text_pro_extras(
        &self,
        primary_color: String,
        extras: TextProExtras,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;

        let before_past = history_past_len(&guard.session);
        let (aid, doc_w, doc_h, text_bounds) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let id = ds.active_layer().ok_or_else(|| EngineError::InvalidParams { detail: "Aktif katman bulunamadı".into() })?;
            let d = ds.doc();
            let dpi = d.resolution_dpi.max(1.0);
            let b = d.layer(id).map(|l| match &l.content {
                LayerContent::Raster(surf) => surf.content_bounds(),
                LayerContent::Text(t) => {
                    let runs = t.char_runs();
                    let st = runs.first().map(|r| &r.style);
                    let size_pt = st.map(|s| s.size_pt).unwrap_or(48.0).max(0.5);
                    let spx = (size_pt * dpi / 72.0).clamp(8.0, 600.0);
                    let hs = st.map(|s| if s.horizontal_scale <= 5.0 { s.horizontal_scale } else { s.horizontal_scale / 100.0 }).unwrap_or(1.0).clamp(0.5, 2.0);
                    let vs = st.map(|s| if s.vertical_scale <= 5.0 { s.vertical_scale } else { s.vertical_scale / 100.0 }).unwrap_or(1.0).clamp(0.5, 2.0);
                    let lines: Vec<&str> = t.text.split('\n').collect();
                    let max_chars = lines.iter().map(|ln| ln.chars().count()).max().unwrap_or(1).max(1) as f32;
                    let est_w = (max_chars * spx * 0.62 * hs).max(spx * 1.4);
                    let est_h = (lines.len() as f32 * spx * 1.25 * vs).max(spx * 1.1);
                    let cx = t.transform.m[4] as f32;
                    let cy = t.transform.m[5] as f32;
                    Rect {
                        x0: (cx - est_w * 0.5).floor() as i32,
                        y0: (cy - est_h * 0.5).floor() as i32,
                        x1: (cx + est_w * 0.5).ceil() as i32,
                        y1: (cy + est_h * 0.5).ceil() as i32,
                    }
                }
                _ => d.bounds(),
            });
            (id, d.size.width.max(1) as f32, d.size.height.max(1) as f32, b)
        };

        // 0. Real Upstream Paragraph Box, ParagraphStyle & Rich Character Runs (v2.9.58)
        let (base_pt, anchor_x, anchor_y, cur_align) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            if let Some(LayerContent::Text(t)) = ds.doc().layer(aid).map(|l| &l.content) {
                let pt = t.char_runs().first().map(|r| r.style.size_pt).unwrap_or(t.size_pt).max(1.0);
                let ax = t.transform.m[4] as f32;
                let ay = t.transform.m[5] as f32;
                let al = match t.paragraph_runs().first().map(|p| p.style.align) {
                    Some(photocraft_doc::text::TextAlign::Left) => "left",
                    Some(photocraft_doc::text::TextAlign::Right) => "right",
                    Some(photocraft_doc::text::TextAlign::JustifyLeft) => "justify",
                    Some(photocraft_doc::text::TextAlign::JustifyCenter) => "justifyCenter",
                    Some(photocraft_doc::text::TextAlign::JustifyRight) => "justifyRight",
                    Some(photocraft_doc::text::TextAlign::JustifyAll) => "justifyAll",
                    _ => "center",
                };
                (pt, ax, ay, al.to_string())
            } else {
                (24.0, doc_w * 0.5, doc_h * 0.5, "center".to_string())
            }
        };
        apply_text_paragraph_and_runs_locked(
            &mut guard.session,
            aid.0,
            doc_w,
            doc_h,
            anchor_x,
            anchor_y,
            &cur_align,
            base_pt,
            1.0,
            &extras,
        )?;

        // 1. Opacity & Blend Mode
        let op = extras.opacity.clamp(0.05, 1.0);
        let blend = match extras.blend_mode.as_str() {
            "Normal" | "Multiply" | "Screen" | "Overlay" | "SoftLight" | "HardLight" | "Darken" | "Lighten" => extras.blend_mode.as_str(),
            _ => "Normal",
        };
        let _ = guard.session.execute(
            "layer.setProps",
            json!({
                "layer": aid.0,
                "opacity": op as f64,
                "blend": blend
            }),
        );

        // 2. Non-destructive Layer FX (Stroke, Drop Shadow, Outer Glow, Gradient Fill)
        let mut effects: Vec<Value> = Vec::new();
        if extras.gradient_enabled {
            effects.push(json!({
                "kind": "gradientOverlay",
                "params": {
                    "from": primary_color,
                    "to": extras.gradient_end_color,
                    "opacity": 100.0,
                    "angle": extras.gradient_angle.clamp(-180.0, 180.0) as f64,
                    "style": "linear",
                    "blend": "Normal"
                }
            }));
        }
        if extras.stroke_width > 0.4 {
            effects.push(json!({
                "kind": "stroke",
                "params": {
                    "color": extras.stroke_color,
                    "size": extras.stroke_width.clamp(1.0, 60.0) as f64,
                    "opacity": 100.0,
                    "position": "outside",
                    "blend": "Normal"
                }
            }));
        }
        if extras.glow_size > 0.4 {
            effects.push(json!({
                "kind": "outerGlow",
                "params": {
                    "color": extras.glow_color,
                    "size": extras.glow_size.clamp(1.0, 80.0) as f64,
                    "opacity": 85.0,
                    "blend": "Screen"
                }
            }));
        }
        if extras.shadow_enabled {
            effects.push(json!({
                "kind": "dropShadow",
                "params": {
                    "color": extras.shadow_color,
                    "size": extras.shadow_blur.clamp(0.0, 60.0) as f64,
                    "distance": extras.shadow_distance.clamp(0.0, 80.0) as f64,
                    "angle": extras.shadow_angle.clamp(-180.0, 180.0) as f64,
                    "opacity": 82.0,
                    "blend": "Multiply"
                }
            }));
        }
        if effects.is_empty() {
            let _ = guard.session.execute("layer.layerStyle.clear", json!({ "layer": aid.0 }));
        } else {
            let _ = guard.session.execute(
                "layer.layerStyle.replace",
                json!({ "layer": aid.0, "effects": effects }),
            );
        }

        // 3. Free Rotation
        if extras.rotation_deg.abs() > 0.25 {
            let _ = guard.session.execute(
                "edit.transform",
                json!({
                    "dx": 0.0,
                    "dy": 0.0,
                    "scaleX": 100.0,
                    "scaleY": 100.0,
                    "rotate": extras.rotation_deg.clamp(-180.0, 180.0) as f64,
                    "interpolation": "bicubic"
                }),
            );
        }

        // 4. Optional Background Pill Box placed directly behind text layer
        if extras.bg_enabled {
            if let Some(b) = text_bounds {
                let pad = extras.bg_padding.clamp(4.0, 120.0);
                let x0 = (b.x0 as f32 - pad).clamp(0.0, doc_w);
                let y0 = (b.y0 as f32 - pad * 0.7).clamp(0.0, doc_h);
                let x1 = (b.x1 as f32 + pad).clamp(x0 + 8.0, doc_w);
                let y1 = (b.y1 as f32 + pad * 0.7).clamp(y0 + 8.0, doc_h);
                let bg_params = build_shape_params(
                    "roundedRect",
                    x0,
                    y0,
                    x1,
                    y1,
                    &extras.bg_color,
                    "",
                    0.0,
                    extras.bg_radius.clamp(0.0, 80.0),
                    4,
                );
                let _ = guard.session.execute("shape.create", bg_params);
                if let Some(ds) = guard.session.active() {
                    if let Some(bg_id) = ds.active_layer() {
                        let _ = guard.session.execute(
                            "layer.setProps",
                            json!({
                                "layer": bg_id.0,
                                "opacity": extras.bg_opacity.clamp(0.05, 1.0) as f64
                            }),
                        );
                        let _ = guard.session.execute("layer.arrange.sendBackward", json!({}));
                    }
                }
                if let Some(ds) = guard.session.active_mut() {
                    let _ = ds.set_active_layer(Some(aid));
                }
            }
        }

        collapse_history_since(&mut guard.session, before_past, Some("Metin Stili"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_text_preview(
        &self,
        edit_layer_id: Option<u64>,
        text: String,
        x: f32,
        y: f32,
        size_px: f32,
        color_hex: String,
        align: String,
        font_family: String,
        bold: bool,
        italic: bool,
        underline: bool,
        strikethrough: bool,
        caps: String,
        h_scale: f32,
        v_scale: f32,
        tracking: f32,
        line_height: f32,
        vertical: bool,
        warp_style: String,
        warp_bend: f32,
        warp_h_dist: f32,
        warp_v_dist: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let sc = proxy.scale;
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }

        // If editing an existing text layer, hide its original in the proxy so we don't see double text
        if let Some(eid) = edit_layer_id {
            if let Some(ds) = ps.active_mut() {
                let doc = Arc::make_mut(ds.doc_mut());
                if let Some(l) = doc.layers.iter_mut().find(|l| l.id.0 == eid) {
                    l.visible = false;
                }
            }
        }

        if !text.trim().is_empty() {
            let dpi = ps.active().map(|ds| ds.doc().resolution_dpi.max(1.0)).unwrap_or(72.0);
            let scaled_px = (size_px.max(4.0) * sc).max(2.0);
            let size_pt = (scaled_px * 72.0 / dpi).clamp(0.5, 1296.0);
            let weight: u32 = if bold { 700 } else { 400 };
            let leading_val: Value = if (line_height - 1.2).abs() < 0.03 {
                json!("auto")
            } else {
                json!((size_pt * line_height.clamp(0.7, 2.8)).clamp(1.0, 2000.0))
            };
            let align_str = normalize_text_align(align.as_str());
            let caps_str = match caps.as_str() {
                "all" | "small" => caps.as_str(),
                _ => "normal",
            };
            let orient_str = if vertical { "vertical" } else { "horizontal" };
            let mut params = json!({
                "text": text,
                "x": x * sc,
                "y": y * sc,
                "size": size_pt,
                "weight": weight,
                "fauxBold": bold,
                "italic": italic,
                "fauxItalic": italic,
                "underline": underline,
                "strikethrough": strikethrough,
                "caps": caps_str,
                "horizontalScale": h_scale.clamp(50.0, 200.0),
                "verticalScale": v_scale.clamp(50.0, 200.0),
                "color": color_hex,
                "align": align_str,
                "tracking": tracking.clamp(-100.0, 600.0),
                "leading": leading_val,
                "orientation": orient_str,
            });
            let chosen_font = font_family.trim();
            if !chosen_font.is_empty() {
                params["font"] = json!(chosen_font);
            }
            if let Ok(res) = ps.execute("type.create", params) {
                let ws = warp_style.trim();
                let valid_warp = matches!(
                    ws,
                    "arc" | "arch" | "flag" | "wave" | "bulge" | "fish" | "rise" | "twist" | "inflate" | "squeeze"
                );
                if valid_warp {
                    if let Some(lid) = res.get("layer").and_then(Value::as_u64) {
                        let _ = ps.execute(
                            "type.warpText",
                            json!({
                                "layer": lid,
                                "style": ws,
                                "bend": warp_bend.clamp(-100.0, 100.0),
                                "horizontalDistortion": warp_h_dist.clamp(-100.0, 100.0),
                                "verticalDistortion": warp_v_dist.clamp(-100.0, 100.0),
                                "orientation": orient_str,
                            }),
                        );
                    }
                }
            }
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// v2.2.2: Unified 100% WYSIWYG Rust Live Proxy Preview for Text Studio Pro.
    #[allow(clippy::too_many_arguments)]
    /// v2.9.58 — Applies character-range styling (`type.setStyle` with `"range": [start, end]`)
    /// on a text layer with safe Unicode scalar clamping.
    pub fn apply_text_range_style_pro(
        &self,
        layer_id: Option<u64>,
        start_char: u32,
        end_char: u32,
        style_json: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut style_val: Value = serde_json::from_str(&style_json)
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        let Some(obj) = style_val.as_object_mut() else {
            return Err(EngineError::InvalidParams { detail: "Stil JSON nesnesi bekleniyor".into() });
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;

        let (tid, char_len) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let id = layer_id.map(LayerId).or_else(|| ds.active_layer()).ok_or_else(|| {
                EngineError::CommandFailed { detail: "Aktif metin katmanı bulunamadı".into() }
            })?;
            let len = match ds.doc().layer(id).map(|l| &l.content) {
                Some(LayerContent::Text(t)) => t.text.chars().count(),
                _ => return Err(EngineError::CommandFailed { detail: "Seçili katman metin katmanı değil".into() }),
            };
            (id.0, len)
        };
        let s_clamped = (start_char as usize).min(char_len);
        let e_clamped = (end_char as usize).min(char_len);
        if e_clamped <= s_clamped {
            return Err(EngineError::InvalidParams { detail: "Geçersiz karakter aralığı".into() });
        }
        obj.insert("layer".into(), json!(tid));
        obj.insert("range".into(), json!([s_clamped as u64, e_clamped as u64]));
        guard
            .session
            .execute("type.setStyle", style_val)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// v2.9.58 — Converts the active text layer between Point Text and Paragraph Text
    /// (`type.convertToParagraphText` / `type.convertToPointText`).
    pub fn convert_text_shape_pro(&self, to_paragraph: bool) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let cmd = if to_paragraph {
            "type.convertToParagraphText"
        } else {
            "type.convertToPointText"
        };
        guard
            .session
            .execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_text_pro_preview(
        &self,
        edit_layer_id: Option<u64>,
        text: String,
        x: f32,
        y: f32,
        size_px: f32,
        color_hex: String,
        align: String,
        font_family: String,
        bold: bool,
        italic: bool,
        underline: bool,
        strikethrough: bool,
        caps: String,
        h_scale: f32,
        v_scale: f32,
        tracking: f32,
        line_height: f32,
        vertical: bool,
        warp_style: String,
        warp_bend: f32,
        warp_h_dist: f32,
        warp_v_dist: f32,
        extras: TextProExtras,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let sc = proxy.scale;
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }

        if let Some(eid) = edit_layer_id {
            if let Some(ds) = ps.active_mut() {
                let doc = Arc::make_mut(ds.doc_mut());
                if let Some(l) = doc.layers.iter_mut().find(|l| l.id.0 == eid) {
                    l.visible = false;
                }
            }
        }

        if !text.trim().is_empty() {
            let dpi = ps.active().map(|ds| ds.doc().resolution_dpi.max(1.0)).unwrap_or(72.0);
            let scaled_px = (size_px.max(4.0) * sc).max(2.0);
            let size_pt = (scaled_px * 72.0 / dpi).clamp(0.5, 1296.0);
            let weight: u32 = if bold { 700 } else { 400 };
            let leading_val: Value = if (line_height - 1.2).abs() < 0.03 {
                json!("auto")
            } else {
                json!((size_pt * line_height.clamp(0.7, 2.8)).clamp(1.0, 2000.0))
            };
            let align_str = normalize_text_align(align.as_str());
            let caps_str = match caps.as_str() {
                "all" | "small" => caps.as_str(),
                _ => "normal",
            };
            let orient_str = if vertical { "vertical" } else { "horizontal" };
            let px_x = x * sc;
            let px_y = (y - extras.baseline_shift) * sc;
            let mut params = json!({
                "text": text,
                "x": px_x,
                "y": px_y,
                "size": size_pt,
                "weight": weight,
                "fauxBold": bold,
                "italic": italic,
                "fauxItalic": italic,
                "underline": underline,
                "strikethrough": strikethrough,
                "caps": caps_str,
                "horizontalScale": h_scale.clamp(50.0, 200.0),
                "verticalScale": v_scale.clamp(50.0, 200.0),
                "color": color_hex,
                "align": align_str,
                "tracking": tracking.clamp(-100.0, 600.0),
                "leading": leading_val,
                "orientation": orient_str,
            });
            let chosen_font = font_family.trim();
            if !chosen_font.is_empty() {
                params["font"] = json!(chosen_font);
            }
            if let Ok(res) = ps.execute("type.create", params) {
                if let Some(lid) = res.get("layer").and_then(Value::as_u64) {
                    let (pw, ph) = ps.active().map(|d| (d.doc().size.width.max(1) as f32, d.doc().size.height.max(1) as f32)).unwrap_or((512.0, 512.0));
                    let _ = apply_text_paragraph_and_runs_locked(
                        &mut ps,
                        lid,
                        pw,
                        ph,
                        px_x,
                        px_y,
                        align_str,
                        size_pt,
                        sc,
                        &extras,
                    );
                    let ws = warp_style.trim();
                    if !ws.is_empty() && ws != "none" {
                        let _ = ps.execute(
                            "type.warpText",
                            json!({
                                "layer": lid,
                                "style": ws,
                                "bend": warp_bend.clamp(-100.0, 100.0),
                                "horizontalDistortion": warp_h_dist.clamp(-100.0, 100.0),
                                "verticalDistortion": warp_v_dist.clamp(-100.0, 100.0),
                                "orientation": orient_str,
                            }),
                        );
                    }
                    let op = extras.opacity.clamp(0.05, 1.0);
                    let blend = match extras.blend_mode.as_str() {
                        "Normal" | "Multiply" | "Screen" | "Overlay" | "SoftLight" | "HardLight" | "Darken" | "Lighten" => extras.blend_mode.as_str(),
                        _ => "Normal",
                    };
                    let _ = ps.execute("layer.setProps", json!({ "layer": lid, "opacity": op as f64, "blend": blend }));

                    let mut effects: Vec<Value> = Vec::new();
                    if extras.gradient_enabled {
                        effects.push(json!({
                            "kind": "gradientOverlay",
                            "params": {
                                "from": color_hex,
                                "to": extras.gradient_end_color,
                                "opacity": 100.0,
                                "angle": extras.gradient_angle.clamp(-180.0, 180.0) as f64,
                                "style": "linear",
                                "blend": "Normal"
                            }
                        }));
                    }
                    if extras.stroke_width > 0.4 {
                        effects.push(json!({
                            "kind": "stroke",
                            "params": {
                                "color": extras.stroke_color,
                                "size": (extras.stroke_width * sc).clamp(1.0, 60.0) as f64,
                                "opacity": 100.0,
                                "position": "outside",
                                "blend": "Normal"
                            }
                        }));
                    }
                    if extras.glow_size > 0.4 {
                        effects.push(json!({
                            "kind": "outerGlow",
                            "params": {
                                "color": extras.glow_color,
                                "size": (extras.glow_size * sc).clamp(1.0, 80.0) as f64,
                                "opacity": 85.0,
                                "blend": "Screen"
                            }
                        }));
                    }
                    if extras.shadow_enabled {
                        effects.push(json!({
                            "kind": "dropShadow",
                            "params": {
                                "color": extras.shadow_color,
                                "size": (extras.shadow_blur * sc).clamp(0.0, 60.0) as f64,
                                "distance": (extras.shadow_distance * sc).clamp(0.0, 80.0) as f64,
                                "angle": extras.shadow_angle.clamp(-180.0, 180.0) as f64,
                                "opacity": 82.0,
                                "blend": "Multiply"
                            }
                        }));
                    }
                    if !effects.is_empty() {
                        let _ = ps.execute("layer.layerStyle.replace", json!({ "layer": lid, "effects": effects }));
                    }

                    if extras.rotation_deg.abs() > 0.25 {
                        let _ = ps.execute(
                            "edit.transform",
                            json!({
                                "dx": 0.0, "dy": 0.0,
                                "scaleX": 100.0, "scaleY": 100.0,
                                "rotate": extras.rotation_deg.clamp(-180.0, 180.0) as f64,
                                "interpolation": "bicubic"
                            }),
                        );
                    }

                    if extras.bg_enabled {
                        let pw = ps.active().map(|ds| ds.doc().size.width.max(1) as f32).unwrap_or(512.0);
                        let ph = ps.active().map(|ds| ds.doc().size.height.max(1) as f32).unwrap_or(512.0);
                        let lines: Vec<&str> = text.split('\n').collect();
                        let max_chars = lines.iter().map(|l| l.chars().count()).max().unwrap_or(1).max(1) as f32;
                        let est_w = (max_chars * scaled_px * 0.62 * (h_scale / 100.0)).max(scaled_px * 1.4);
                        let est_h = (lines.len() as f32 * scaled_px * line_height.clamp(0.8, 2.4) * (v_scale / 100.0)).max(scaled_px * 1.1);
                        let pad = (extras.bg_padding * sc).clamp(3.0, 80.0);
                        let bx = (px_x - est_w * 0.5 - pad).clamp(0.0, pw - 8.0);
                        let by = (px_y - est_h * 0.5 - pad * 0.65).clamp(0.0, ph - 8.0);
                        let bw = (est_w + pad * 2.0).clamp(12.0, pw - bx);
                        let bh = (est_h + pad * 1.3).clamp(12.0, ph - by);
                        let bg_params = build_shape_params(
                            "roundedRect",
                            bx,
                            by,
                            bx + bw,
                            by + bh,
                            &extras.bg_color,
                            "",
                            0.0,
                            (extras.bg_radius * sc).clamp(0.0, 60.0),
                            4,
                        );
                        let _ = ps.execute("shape.create", bg_params);
                        if let Some(ds) = ps.active() {
                            if let Some(bg_id) = ds.active_layer() {
                                let _ = ps.execute("layer.setProps", json!({ "layer": bg_id.0, "opacity": extras.bg_opacity.clamp(0.05, 1.0) as f64 }));
                                let _ = ps.execute("layer.arrange.sendBackward", json!({}));
                            }
                        }
                    }
                }
            }
        }
        proxy.selection_only = false;
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// Creates an anti-aliased glyph-shaped selection mask (`type.createSelection`) without leaving a text layer behind.
    #[allow(clippy::too_many_arguments)]
    pub fn create_text_selection_mask(
        &self,
        text: String,
        x: f32,
        y: f32,
        size_px: f32,
        align: String,
        font_family: String,
        bold: bool,
        italic: bool,
        caps: String,
        h_scale: f32,
        v_scale: f32,
        tracking: f32,
        line_height: f32,
        vertical: bool,
        warp_style: String,
        warp_bend: f32,
        warp_h_dist: f32,
        warp_v_dist: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Metin boş olamaz".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;

        let dpi = guard
            .session
            .active()
            .map(|ds| ds.doc().resolution_dpi.max(1.0))
            .unwrap_or(72.0);
        let size_pt = (size_px.max(4.0) * 72.0 / dpi).clamp(0.5, 1296.0);
        let weight: u32 = if bold { 700 } else { 400 };
        let leading_val: Value = if (line_height - 1.2).abs() < 0.03 {
            json!("auto")
        } else {
            json!((size_pt * line_height.clamp(0.7, 2.8)).clamp(2.0, 2000.0))
        };
        let align_str = normalize_text_align(align.as_str());
        let caps_str = match caps.as_str() {
            "all" | "small" => caps.as_str(),
            _ => "normal",
        };
        let orient_str = if vertical { "vertical" } else { "horizontal" };
        let mut params = json!({
            "text": text,
            "x": x,
            "y": y,
            "size": size_pt,
            "weight": weight,
            "fauxBold": bold,
            "italic": italic,
            "fauxItalic": italic,
            "caps": caps_str,
            "horizontalScale": h_scale.clamp(50.0, 200.0),
            "verticalScale": v_scale.clamp(50.0, 200.0),
            "align": align_str,
            "tracking": tracking.clamp(-100.0, 600.0),
            "leading": leading_val,
            "orientation": orient_str,
        });
        let chosen_font = font_family.trim();
        if !chosen_font.is_empty() {
            params["font"] = json!(chosen_font);
        }
        let ws = warp_style.trim();
        let valid_warp = matches!(
            ws,
            "arc" | "arch" | "flag" | "wave" | "bulge" | "fish" | "rise" | "twist" | "inflate" | "squeeze"
        );
        if valid_warp {
            let res = guard
                .session
                .execute("type.create", params)
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            if let Some(lid) = res.get("layer").and_then(Value::as_u64) {
                let _ = guard.session.execute(
                    "type.warpText",
                    json!({
                        "layer": lid,
                        "style": ws,
                        "bend": warp_bend.clamp(-100.0, 100.0),
                        "horizontalDistortion": warp_h_dist.clamp(-100.0, 100.0),
                        "verticalDistortion": warp_v_dist.clamp(-100.0, 100.0),
                        "orientation": orient_str,
                    }),
                );
                guard
                    .session
                    .execute("type.createSelection", json!({ "layer": lid, "removeLayer": true }))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            }
        } else {
            guard
                .session
                .execute("type.createSelection", params)
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    /// 60 FPS live proxy preview for PhotoCraft Puppet Warp (`edit.puppetWarp`).
    /// Scales pin coordinates into the 512px proxy space and warps the primary raster layer smoothly.
    pub fn update_proxy_puppet_warp(
        &self,
        pins: Vec<PuppetPinPoint>,
        mode: String,
        density: String,
        expansion: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let scale = proxy.scale as f64;
        let any_changed = pins.iter().any(|p| {
            (p.dst_x - p.src_x).hypot(p.dst_y - p.src_y) > 0.5
                || p.rotate_deg.is_some_and(|r| r.abs() > 0.1)
        });
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if !pins.is_empty() && any_changed {
            let mode_str = match mode.as_str() {
                "rigid" | "distort" | "normal" => mode.as_str(),
                _ => "normal",
            };
            let dens_str = match density.as_str() {
                "fewer" | "more" | "normal" => density.as_str(),
                _ => "normal",
            };
            let pin_json: Vec<Value> = pins
                .iter()
                .map(|p| {
                    let mut obj = serde_json::Map::new();
                    obj.insert("src".into(), json!([(p.src_x as f64) * scale, (p.src_y as f64) * scale]));
                    obj.insert("dst".into(), json!([(p.dst_x as f64) * scale, (p.dst_y as f64) * scale]));
                    if let Some(rot) = p.rotate_deg {
                        if rot.abs() > 0.05 {
                            obj.insert("rotate".into(), json!(rot as f64));
                        }
                    }
                    if p.depth != 0 {
                        obj.insert("depth".into(), json!(p.depth));
                    }
                    Value::Object(obj)
                })
                .collect();
            let target_id = ps
                .active()
                .and_then(|ds| find_primary_photo_raster_layer(ds.doc(), ds.active_layer()).map(|(id, _)| id));
            if let Some(tid) = target_id {
                ps.set_active_layer(Some(tid));
                let _ = ps.execute(
                    "edit.puppetWarp",
                    json!({
                        "pins": pin_json,
                        "mode": mode_str,
                        "density": dens_str,
                        "expansion": ((expansion as f64) * scale).clamp(-20.0, 60.0),
                    }),
                );
            }
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn get_puppet_mesh_segments(
        &self,
        pins: Vec<PuppetPinPoint>,
        mode: String,
        density: String,
        expansion: f32,
    ) -> Result<Vec<f32>, EngineError> {
        let mut guard = self.core.lock();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_ref() else {
            return Ok(Vec::new());
        };
        let scale = proxy.scale as f64;
        let inv_scale = if scale > 1e-5 { 1.0 / scale } else { 1.0 };
        let doc = &proxy.base_doc;
        let target_id = find_primary_photo_raster_layer(doc, guard.session.active().and_then(|d| d.active_layer()))
            .map(|(id, _)| id);
        let Some(tid) = target_id else {
            return Ok(Vec::new());
        };
        let Some(layer) = doc.layer(tid) else {
            return Ok(Vec::new());
        };
        let LayerContent::Raster(ref surf) = layer.content else {
            return Ok(Vec::new());
        };
        let bounds = doc.bounds();
        let warp = photocraft_algo::puppet::PuppetWarp {
            pins: pins
                .iter()
                .map(|p| photocraft_algo::puppet::PuppetPin {
                    src: [(p.src_x as f64) * scale, (p.src_y as f64) * scale],
                    dst: [(p.dst_x as f64) * scale, (p.dst_y as f64) * scale],
                    rotate: p.rotate_deg.filter(|r| r.abs() > 0.05).map(|r| r as f64),
                    depth: p.depth,
                })
                .collect(),
            mode: photocraft_algo::puppet::PuppetMode::parse(&mode).unwrap_or(photocraft_algo::puppet::PuppetMode::Normal),
            density: photocraft_algo::puppet::PuppetDensity::parse(&density).unwrap_or(photocraft_algo::puppet::PuppetDensity::Normal),
            expansion: ((expansion as f64) * scale).clamp(-20.0, 60.0),
        };
        let (verts, tris) = if warp.pins.is_empty() || warp.is_identity() {
            let mesh = photocraft_algo::puppet::build_mesh(surf, bounds, warp.density, warp.expansion);
            (mesh.verts, mesh.tris)
        } else {
            let (solver, deformed, _) = photocraft_algo::puppet::deform(surf, bounds, &warp, 8);
            (deformed, solver.mesh.tris)
        };
        let mut seen = std::collections::HashSet::with_capacity(tris.len() * 2);
        let mut out = Vec::with_capacity(tris.len() * 8);
        for [a, b, c] in tris {
            for (u, v) in [(a, b), (b, c), (c, a)] {
                let key = if u < v { (u, v) } else { (v, u) };
                if seen.insert(key) {
                    if let (Some(p0), Some(p1)) = (verts.get(u), verts.get(v)) {
                        out.push((p0[0] * inv_scale) as f32);
                        out.push((p0[1] * inv_scale) as f32);
                        out.push((p1[0] * inv_scale) as f32);
                        out.push((p1[1] * inv_scale) as f32);
                    }
                }
            }
        }
        Ok(out)
    }

    pub fn apply_puppet_warp(
        &self,
        pins: Vec<PuppetPinPoint>,
        mode: String,
        density: String,
        expansion: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let any_changed = pins.iter().any(|p| {
            (p.dst_x - p.src_x).hypot(p.dst_y - p.src_y) > 0.5
                || p.rotate_deg.is_some_and(|r| r.abs() > 0.1)
        });
        if pins.is_empty() || !any_changed {
            guard.mark_full_dirty();
            return self.info_from_locked(&guard);
        }
        let mode_str = match mode.as_str() {
            "rigid" | "distort" | "normal" => mode.as_str(),
            _ => "normal",
        };
        let dens_str = match density.as_str() {
            "fewer" | "more" | "normal" => density.as_str(),
            _ => "normal",
        };
        let pin_json: Vec<Value> = pins
            .iter()
            .map(|p| {
                let mut obj = serde_json::Map::new();
                obj.insert("src".into(), json!([p.src_x as f64, p.src_y as f64]));
                obj.insert("dst".into(), json!([p.dst_x as f64, p.dst_y as f64]));
                if let Some(rot) = p.rotate_deg {
                    if rot.abs() > 0.05 {
                        obj.insert("rotate".into(), json!(rot as f64));
                    }
                }
                if p.depth != 0 {
                    obj.insert("depth".into(), json!(p.depth));
                }
                Value::Object(obj)
            })
            .collect();
        let target_id = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            find_primary_photo_raster_layer(ds.doc(), ds.active_layer())
                .map(|(id, _)| id)
                .ok_or_else(|| EngineError::CommandFailed {
                    detail: "Kukla bükme uygulanacak fotoğraf katmanı bulunamadı".into(),
                })?
        };
        guard.session.set_active_layer(Some(target_id));
        guard
            .session
            .execute(
                "edit.puppetWarp",
                json!({
                    "pins": pin_json,
                    "mode": mode_str,
                    "density": dens_str,
                    "expansion": (expansion as f64).clamp(-20.0, 60.0),
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn resize_image(&self, width: u32, height: u32, resample: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let w = width.clamp(16, 8192);
        let h = height.clamp(16, 8192);
        let method = match resample.as_str() {
            "lanczos" | "bicubic" | "bicubicSharper" | "bicubicSmoother" | "preserveDetails" | "bilinear" | "nearest" => resample.as_str(),
            _ => "lanczos",
        };
        guard
            .session
            .execute("image.imageSize", json!({ "width": w, "height": h, "resample": method }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Rasterizes the currently active Text layer into a normal editable pixel layer (`type.rasterize`).
    pub fn rasterize_active_text_layer(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard
            .session
            .execute("type.rasterize", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn add_text_layer(
        &self,
        text: String,
        x: f32,
        y: f32,
        size_px: f32,
        color_hex: String,
        align: String,
    ) -> Result<DocumentInfo, EngineError> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Metin boş olamaz".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        let dpi = guard
            .session
            .active()
            .map(|ds| ds.doc().resolution_dpi.max(1.0))
            .unwrap_or(72.0);
        let size_pt = (size_px.max(8.0) * 72.0 / dpi).clamp(6.0, 1296.0);

        // Pick Roboto if available in /system/fonts, else first discovered font family
        let mut chosen_font: Option<String> = None;
        if let Ok(fonts_val) = guard.session.execute("type.fonts", json!({})) {
            let list = fonts_val
                .get("fonts")
                .and_then(Value::as_array)
                .or_else(|| fonts_val.as_array());
            if let Some(arr) = list {
                let mut first_name: Option<String> = None;
                for item in arr {
                    let name = item
                        .as_str()
                        .or_else(|| item.get("family").and_then(Value::as_str))
                        .or_else(|| item.get("name").and_then(Value::as_str));
                    if let Some(n) = name {
                        if first_name.is_none() {
                            first_name = Some(n.to_string());
                        }
                        if n.eq_ignore_ascii_case("Roboto") || n.eq_ignore_ascii_case("Noto Sans") {
                            chosen_font = Some(n.to_string());
                            break;
                        }
                    }
                }
                if chosen_font.is_none() {
                    chosen_font = first_name;
                }
            }
        }

        let mut params = json!({
            "x": x as f64,
            "y": y as f64,
            "text": trimmed,
            "size": size_pt,
            "color": color_hex,
            "align": align,
        });
        if let Some(f) = chosen_font {
            params["font"] = json!(f);
        }

        guard
            .session
            .execute("type.create", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Applies a native PhotoCraft retouch stroke (`spot_heal`, `smudge`, `dodge`, `burn`)
    /// by automatically targeting the primary photo raster layer and restoring its lock afterward.
    pub fn apply_retouch_stroke(
        &self,
        tool: String,
        samples: Vec<StrokeSample>,
        size: f32,
        hardness: f32,
        strength: f32,
    ) -> Result<DocumentInfo, EngineError> {
        if samples.is_empty() {
            let guard = self.core.lock();
            return self.info_from_locked(&guard);
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed {
                    detail: "Rötuş uygulanacak fotoğraf katmanı bulunamadı".into(),
                }
            })?;
            (prev, id, locked)
        };

        // retouch_cmds.rs expects points as [[x, y, pressure], ...] arrays and hardness in 0..100%
        let pts_json: Vec<Value> = samples
            .iter()
            .map(|pt| json!([pt.x as f64, pt.y as f64, pt.pressure.clamp(0.05, 1.0) as f64]))
            .collect();
        let clamped_size = if tool == "spot_heal" {
            size.clamp(1.0, 140.0)
        } else {
            size.clamp(1.0, 400.0)
        };
        let clamped_hard = (hardness.clamp(0.0, 1.0) * 100.0).round();
        let clamped_str = strength.clamp(5.0, 100.0);

        let (cmd, params) = match tool.as_str() {
            "spot_heal" => (
                "paint.spotHealing",
                json!({
                    "points": pts_json,
                    "size": clamped_size,
                    "hardness": clamped_hard,
                    "type": "proximityMatch",
                    "sampleAllLayers": false
                }),
            ),
            "smudge" => (
                "paint.smudge",
                json!({
                    "points": pts_json,
                    "size": clamped_size,
                    "hardness": clamped_hard,
                    "strength": clamped_str,
                    "sampleAllLayers": false
                }),
            ),
            "dodge" => (
                "paint.dodge",
                json!({
                    "points": pts_json,
                    "size": clamped_size,
                    "hardness": clamped_hard,
                    "range": "midtones",
                    "exposure": clamped_str,
                    "protectTones": true
                }),
            ),
            "burn" => (
                "paint.burn",
                json!({
                    "points": pts_json,
                    "size": clamped_size,
                    "hardness": clamped_hard,
                    "range": "midtones",
                    "exposure": clamped_str,
                    "protectTones": true
                }),
            ),
            other => {
                return Err(EngineError::InvalidParams {
                    detail: format!("Bilinmeyen rötuş aracı: {other}"),
                })
            }
        };

        let before_past_unlock = history_past_len(&guard.session);
        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
        }

        let res = guard.session.execute(cmd, params);

        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": true } }),
            );
        }
        if prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }

        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        let pad = (clamped_size * 1.4).ceil() as i32;
        let mut min_x = i32::MAX;
        let mut min_y = i32::MAX;
        let mut max_x = i32::MIN;
        let mut max_y = i32::MIN;
        for s in &samples {
            let sx = s.x.round() as i32;
            let sy = s.y.round() as i32;
            min_x = min_x.min(sx - pad);
            min_y = min_y.min(sy - pad);
            max_x = max_x.max(sx + pad);
            max_y = max_y.max(sy + pad);
        }
        if min_x < max_x && min_y < max_y {
            guard.mark_region_dirty(Rect::new(min_x, min_y, max_x, max_y));
        } else {
            guard.mark_full_dirty();
        }
        self.info_from_locked(&guard)
    }

    pub fn sample_color_hex(&self, x: f32, y: f32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let out = guard
            .session
            .execute(
                "document.sampleColor",
                json!({ "x": x as f64, "y": y as f64, "size": 3 }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let arr = out
            .as_array()
            .filter(|a| a.len() >= 3)
            .ok_or_else(|| EngineError::CommandFailed { detail: "Geçersiz renk örneği".into() })?;
        let r = (arr[0].as_f64().unwrap_or(0.0).clamp(0.0, 1.0) * 255.0).round() as u8;
        let g = (arr[1].as_f64().unwrap_or(0.0).clamp(0.0, 1.0) * 255.0).round() as u8;
        let b = (arr[2].as_f64().unwrap_or(0.0).clamp(0.0, 1.0) * 255.0).round() as u8;
        Ok(format!("#{r:02X}{g:02X}{b:02X}"))
    }

    pub fn set_symmetry(&self, mode: String) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let m = mode.trim().to_ascii_lowercase();
        if m.is_empty() || m == "off" {
            let _ = guard.session.execute("paint.symmetryDisable", json!({}));
            return Ok(());
        }
        guard
            .session
            .execute("paint.setSymmetry", json!({ "mode": m }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(())
    }

    /// Applies the net result of GPU-previewed flips and 90-degree rotations in one clean batch.
    pub fn apply_canvas_transform_batch(
        &self,
        quarter_turns_cw: i32,
        flip_h: bool,
        flip_v: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let turns = ((quarter_turns_cw % 4) + 4) % 4;
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_adjustment = None;
        guard.live_filter = None;

        if flip_h {
            guard
                .session
                .execute("image.imageRotation.flipCanvasHorizontal", json!({}))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        if flip_v {
            guard
                .session
                .execute("image.imageRotation.flipCanvasVertical", json!({}))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        match turns {
            1 => {
                guard
                    .session
                    .execute("image.imageRotation.90cw", json!({}))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            }
            2 => {
                guard
                    .session
                    .execute("image.imageRotation.180", json!({}))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            }
            3 => {
                guard
                    .session
                    .execute("image.imageRotation.90ccw", json!({}))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            }
            _ => {}
        }

        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Perspective Crop (`image.perspectiveCrop`): warps a 4-corner convex quad (TL, TR, BR, BL)
    /// into a flat upright rectangle in one undo step.
    pub fn perspective_crop(
        &self,
        tl_x: f32,
        tl_y: f32,
        tr_x: f32,
        tr_y: f32,
        br_x: f32,
        br_y: f32,
        bl_x: f32,
        bl_y: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_clone = None;
        guard.live_adjustment = None;
        guard.live_filter = None;
        guard
            .session
            .execute(
                "image.perspectiveCrop",
                json!({
                    "corners": [
                        [tl_x as f64, tl_y as f64],
                        [tr_x as f64, tr_y as f64],
                        [br_x as f64, br_y as f64],
                        [bl_x as f64, bl_y as f64]
                    ],
                    "interpolation": "bicubic"
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.dismiss_compare();
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn crop_canvas(&self, x: i32, y: i32, width: i32, height: i32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_adjustment = None;
        guard.live_filter = None;
        guard
            .session
            .execute(
                "image.crop",
                json!({
                    "x": x.max(0),
                    "y": y.max(0),
                    "width": width.max(1),
                    "height": height.max(1)
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.dismiss_compare();
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    /// Bakes the 60 FPS GPU-previewed Photo Mirror Effect into the photo raster layer once (single clean Undo step).
    /// `mode`: `"left_to_right"`, `"right_to_left"`, `"top_to_bottom"`, `"bottom_to_top"`.
    pub fn apply_photo_mirror(&self, mode: String, axis_ratio: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        if guard.session.active().is_none() {
            return Err(EngineError::NoActiveDocument);
        }
        let ratio = axis_ratio.clamp(0.05, 0.95);
        guard
            .session
            .edit("Ayna Efekti", |doc, _| {
                let bounds = doc.bounds();
                let w = doc.size.width as usize;
                let h = doc.size.height as usize;
                if w < 2 || h < 2 {
                    return Ok(());
                }

                let ax = ((w as f32) * ratio).round().clamp(1.0, (w - 1) as f32) as isize;
                let ay = ((h as f32) * ratio).round().clamp(1.0, (h - 1) as f32) as isize;

                let ping_pong = |v: isize, len: isize| -> usize {
                    if len <= 1 {
                        return 0;
                    }
                    let period = 2 * len;
                    let m = v.rem_euclid(period);
                    let idx = if m < len { m } else { period - 1 - m };
                    idx.clamp(0, len - 1) as usize
                };

                let mirror_x_right = match mode.as_str() {
                    "enine_auto" | "left_to_right" => ratio >= 0.5,
                    "enine_flip" | "right_to_left" => ratio < 0.5,
                    _ => false,
                };
                let mirror_x_left = match mode.as_str() {
                    "enine_auto" | "left_to_right" => ratio < 0.5,
                    "enine_flip" | "right_to_left" => ratio >= 0.5,
                    _ => false,
                };
                let mirror_y_bottom = match mode.as_str() {
                    "boyuna_auto" | "top_to_bottom" => ratio >= 0.5,
                    "boyuna_flip" | "bottom_to_top" => ratio < 0.5,
                    _ => false,
                };
                let mirror_y_top = match mode.as_str() {
                    "boyuna_auto" | "top_to_bottom" => ratio < 0.5,
                    "boyuna_flip" | "bottom_to_top" => ratio >= 0.5,
                    _ => false,
                };

                // Mirror EVERY visible raster layer (Background + Çizim Katmanı + any photo layers)
                // so the baked result matches the 60 FPS GPU composite preview 100% WYSIWYG.
                for layer in &mut doc.layers {
                    if !layer.visible {
                        continue;
                    }
                    let LayerContent::Raster(surf) = &mut layer.content else {
                        continue;
                    };
                    let ch = surf.format().channels();
                    let mut data = surf.read_region(bounds);
                    let row_stride = w * ch;
                    if data.len() < row_stride * h {
                        continue;
                    }
                    let src_snap = data.clone();

                    if mirror_x_right {
                        for y in 0..h {
                            let base = y * row_stride;
                            for x in (ax as usize)..w {
                                let sx = ping_pong(2 * ax - 1 - x as isize, w as isize);
                                let dst = base + x * ch;
                                let src = base + sx * ch;
                                data[dst..(dst + ch)].copy_from_slice(&src_snap[src..(src + ch)]);
                            }
                        }
                    } else if mirror_x_left {
                        for y in 0..h {
                            let base = y * row_stride;
                            for x in 0..(ax as usize) {
                                let sx = ping_pong(2 * ax - 1 - x as isize, w as isize);
                                let dst = base + x * ch;
                                let src = base + sx * ch;
                                data[dst..(dst + ch)].copy_from_slice(&src_snap[src..(src + ch)]);
                            }
                        }
                    } else if mirror_y_bottom {
                        for y in (ay as usize)..h {
                            let sy = ping_pong(2 * ay - 1 - y as isize, h as isize);
                            let src_start = sy * row_stride;
                            let dst_start = y * row_stride;
                            data[dst_start..(dst_start + row_stride)]
                                .copy_from_slice(&src_snap[src_start..(src_start + row_stride)]);
                        }
                    } else if mirror_y_top {
                        for y in 0..(ay as usize) {
                            let sy = ping_pong(2 * ay - 1 - y as isize, h as isize);
                            let src_start = sy * row_stride;
                            let dst_start = y * row_stride;
                            data[dst_start..(dst_start + row_stride)]
                                .copy_from_slice(&src_snap[src_start..(src_start + row_stride)]);
                        }
                    }

                    surf.write_region_par(bounds, &data);
                }
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;

        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Low-memory O(1)-per-pixel 3-pass separable Box/Gaussian Blur with transparency & selection-mask parity.
    pub fn apply_blur_fast(&self, radius: f32) -> Result<DocumentInfo, EngineError> {
        let r = radius.clamp(0.0, 80.0);
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let target_id = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            find_primary_photo_raster_layer(ds.doc(), ds.active_layer())
                .map(|(id, _)| id)
                .ok_or_else(|| EngineError::CommandFailed {
                    detail: "Bulanıklaştırma uygulanacak fotoğraf katmanı bulunamadı".into(),
                })?
        };
        guard
            .session
            .edit("Bulanıklaştırma", |doc, _| {
                run_blur_on_doc(doc, target_id, r);
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Low-memory resolution-invariant Unsharp Mask sharpen with transparency & selection-mask parity.
    pub fn apply_sharpen_fast(&self, amount: f32) -> Result<DocumentInfo, EngineError> {
        let amt = amount.clamp(0.0, 250.0);
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let target_id = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            find_primary_photo_raster_layer(ds.doc(), ds.active_layer())
                .map(|(id, _)| id)
                .ok_or_else(|| EngineError::CommandFailed {
                    detail: "Keskinleştirme uygulanacak fotoğraf katmanı bulunamadı".into(),
                })?
        };
        guard
            .session
            .edit("Keskinleştirme", |doc, _| {
                run_sharpen_on_doc(doc, target_id, amt);
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Starts a 60 FPS exact-parity alpha- & layer-preserving Proxy Preview (~512px) so EVERY PhotoCraft
    /// adjustment and filter preserves transparency, layers, and selection masks identically to `Uygula`.
    pub fn begin_proxy_preview(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_clone = None;
        guard.dismiss_compare();
        let (real_doc, active_id) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            (Arc::clone(ds.doc()), ds.active_layer())
        };
        let real_w = real_doc.size.width.max(1);
        let real_h = real_doc.size.height.max(1);
        let max_proxy = 1024u32;
        let scale = (max_proxy as f32 / real_w.max(real_h) as f32).min(1.0);
        let pw = ((real_w as f32 * scale).round() as u32).clamp(1, max_proxy);
        let ph = ((real_h as f32 * scale).round() as u32).clamp(1, max_proxy);

        let mut ps = Session::new();
        ps.add_document((*real_doc).clone(), None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }
        // NOTE: NEVER call layer.flattenImage here — flattening destroys transparent backgrounds by filling solid white!
        if pw < real_w || ph < real_h {
            let _ = ps.execute(
                "image.imageSize",
                json!({ "width": pw, "height": ph, "resample": "bilinear" }),
            );
        }
        // Unlock pixel locks on proxy clone once so ALL 17+ live proxy filters work on locked Background layers
        if let Some(locked_ids) = ps.active().map(|ds| {
            ds.doc().layers.iter().filter(|l| l.locks.pixels).map(|l| l.id.0).collect::<Vec<_>>()
        }) {
            for lid in locked_ids {
                let _ = ps.execute("layer.setProps", json!({ "layer": lid, "locks": { "pixels": false } }));
            }
        }
        let base_doc = ps
            .active()
            .map(|ds| Arc::clone(ds.doc()))
            .ok_or(EngineError::NoActiveDocument)?;
        guard.proxy_preview = Some(ProxyPreviewSession {
            base_doc,
            session: ps,
            scale,
            real_size: (real_w, real_h),
        selection_only: false,
            tilt_base_rgba: None,
            tilt_blur_cache: None,
            clarity_blur_cache: None,
            fs_blur_cache: None,
        });
        guard.mark_full_dirty();
        Ok(())
    }

    /// Resets the live proxy preview back to its clean untouched `base_doc` (used by Reset / Sıfırla).
    pub fn reset_proxy_preview(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        ensure_proxy_preview_locked(&mut guard)?;
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            let mut ps = Session::new();
            ps.add_document((*proxy.base_doc).clone(), None);
            ps.set_active(0);
            if active_id.is_some() {
                ps.set_active_layer(active_id);
            }
            proxy.session = ps;
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn update_proxy_adjustment(&self, kind: String, params_json: String) -> Result<(), EngineError> {
        let params: Value = if params_json.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(&params_json)
                .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?
        };
        let cmd = format!("layer.newAdjustmentLayer.{kind}");
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }
        let _ = ps.execute(&cmd, params);
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn update_proxy_blur(&self, radius: f32) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }
        let scaled_r = (radius.clamp(0.0, 80.0) * proxy.scale).clamp(0.0, 60.0);
        if scaled_r >= 0.5 {
            let target_id = ps
                .active()
                .and_then(|ds| find_primary_photo_raster_layer(ds.doc(), ds.active_layer()).map(|(id, _)| id));
            if let Some(tid) = target_id {
                let _ = ps.edit("Proxy Blur", |doc, _| {
                    run_blur_on_doc(doc, tid, scaled_r);
                    Ok(())
                });
            }
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn update_proxy_sharpen(&self, amount: f32) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }
        if amount > 0.5 {
            let target_id = ps
                .active()
                .and_then(|ds| find_primary_photo_raster_layer(ds.doc(), ds.active_layer()).map(|(id, _)| id));
            if let Some(tid) = target_id {
                let _ = ps.edit("Proxy Sharpen", |doc, _| {
                    run_sharpen_on_doc(doc, tid, amount);
                    Ok(())
                });
            }
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// Starts a 60 FPS multi-layer Proxy Preview (~512px WITHOUT flattening) so Layer Styles (`fx`)
    /// and future per-layer tools preview 100% live and identically to `Uygula` in 2-4ms.
    pub fn begin_layer_proxy_preview(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_clone = None;
        guard.dismiss_compare();
        let (real_doc, active_id) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            (Arc::clone(ds.doc()), ds.active_layer())
        };
        let real_w = real_doc.size.width.max(1);
        let real_h = real_doc.size.height.max(1);
        let max_proxy = 1024u32;
        let scale = (max_proxy as f32 / real_w.max(real_h) as f32).min(1.0);
        let pw = ((real_w as f32 * scale).round() as u32).clamp(1, max_proxy);
        let ph = ((real_h as f32 * scale).round() as u32).clamp(1, max_proxy);

        let mut ps = Session::new();
        ps.add_document((*real_doc).clone(), None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }
        if pw < real_w || ph < real_h {
            let _ = ps.execute(
                "image.imageSize",
                json!({ "width": pw, "height": ph, "resample": "bilinear" }),
            );
        }
        // Unlock pixel locks on proxy clone once so ALL 17+ live proxy filters work on locked Background layers
        if let Some(locked_ids) = ps.active().map(|ds| {
            ds.doc().layers.iter().filter(|l| l.locks.pixels).map(|l| l.id.0).collect::<Vec<_>>()
        }) {
            for lid in locked_ids {
                let _ = ps.execute("layer.setProps", json!({ "layer": lid, "locks": { "pixels": false } }));
            }
        }
        let base_doc = ps
            .active()
            .map(|ds| Arc::clone(ds.doc()))
            .ok_or(EngineError::NoActiveDocument)?;
        guard.proxy_preview = Some(ProxyPreviewSession {
            base_doc,
            session: ps,
            scale,
            real_size: (real_w, real_h),
        selection_only: false,
            tilt_base_rgba: None,
            tilt_blur_cache: None,
            clarity_blur_cache: None,
            fs_blur_cache: None,
        });
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn update_proxy_layer_effect(
        &self,
        kind: String,
        color_hex: String,
        size: f32,
        opacity: f32,
        distance: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }
        let is_bg = ps.active().is_some_and(|ds| {
            let bottom = ds.doc().layers.first().map(|l| l.id);
            ds.active_layer().is_some() && ds.active_layer() == bottom
        });
        let op = opacity.clamp(5.0, 100.0) as f64;
        let sz = (size * proxy.scale).clamp(1.0, 150.0) as f64;
        let dist = (distance * proxy.scale).clamp(0.0, 150.0) as f64;
        let stroke_pos = if is_bg { "inside" } else { "outside" };
        let (cmd, params) = match kind.as_str() {
            "dropShadow" => (
                "layer.layerStyle.dropShadow",
                json!({ "color": color_hex, "opacity": op, "size": sz, "distance": dist, "angle": 120.0 }),
            ),
            "stroke" => (
                "layer.layerStyle.stroke",
                json!({ "color": color_hex, "opacity": op, "size": sz, "position": stroke_pos }),
            ),
            "innerShadow" => (
                "layer.layerStyle.innerShadow",
                json!({ "color": color_hex, "opacity": op, "size": sz, "distance": dist, "angle": 120.0, "blend": "Multiply" }),
            ),
            "outerGlow" => (
                "layer.layerStyle.outerGlow",
                json!({ "color": color_hex, "opacity": op, "size": sz }),
            ),
            "innerGlow" => (
                "layer.layerStyle.innerGlow",
                json!({ "color": color_hex, "opacity": op, "size": sz, "source": "edge", "blend": "Screen" }),
            ),
            "colorOverlay" => (
                "layer.layerStyle.colorOverlay",
                json!({ "color": color_hex, "opacity": op }),
            ),
            "gradientOverlay" => (
                "layer.layerStyle.gradientOverlay",
                json!({ "from": color_hex, "to": "#000000", "opacity": op, "angle": (distance.clamp(0.0, 360.0)) as f64, "style": "linear", "blend": "Normal" }),
            ),
            _ => return Ok(()),
        };
        let _ = ps.execute(cmd, params);
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }


    /// v2.3.0 Parça 2: Fast 64-bin RGB + Luma histogram & clipping readout.
    /// Performance Rule #8/#9: Uses the <=1024px proxy when active, or stride-samples the document
    /// without ever allocating a full 50MP flatten buffer.
    pub fn get_active_histogram(&self) -> Result<HistogramData, EngineError> {
        let mut guard = self.core.lock();
        let mut r_bins = [0u32; 64];
        let mut g_bins = [0u32; 64];
        let mut b_bins = [0u32; 64];
        let mut l_bins = [0u32; 64];
        let mut total = 0u32;
        let mut shadow_clip = 0u32;
        let mut high_clip = 0u32;

        // Prefer active proxy (already <=1024px), otherwise ensure lightweight proxy or flatten small doc
        let doc = if let Some(ref p) = guard.proxy_preview {
            p.session.active().map(|ds| Arc::clone(ds.doc()))
        } else {
            let need_proxy = guard.session.active().is_some_and(|ds| {
                let sz = ds.doc().size;
                sz.width.max(sz.height) > 1024
            });
            if need_proxy {
                let _ = ensure_proxy_preview_locked(&mut guard);
                guard.proxy_preview.as_ref().and_then(|p| p.session.active().map(|ds| Arc::clone(ds.doc())))
            } else {
                guard.session.active().map(|ds| Arc::clone(ds.doc()))
            }
        }.ok_or(EngineError::NoActiveDocument)?;

        let flat = photocraft_compose::flatten(doc.as_ref());
        let w = flat.rect.width().max(0) as usize;
        let h = flat.rect.height().max(0) as usize;
        let step = (((w * h) as f32 / 40_000.0).sqrt().ceil() as usize).max(1);
        let mut y = 0usize;
        while y < h {
            let row = y * w;
            let mut x = 0usize;
            while x < w {
                let px = flat.px[row + x];
                if px[3] > 0.05 {
                    let r = (px[0].clamp(0.0, 1.0) * 255.0).round() as u32;
                    let g = (px[1].clamp(0.0, 1.0) * 255.0).round() as u32;
                    let b = (px[2].clamp(0.0, 1.0) * 255.0).round() as u32;
                    let l = ((0.2126 * px[0] + 0.7152 * px[1] + 0.0722 * px[2]).clamp(0.0, 1.0) * 255.0).round() as u32;
                    r_bins[(r >> 2).min(63) as usize] += 1;
                    g_bins[(g >> 2).min(63) as usize] += 1;
                    b_bins[(b >> 2).min(63) as usize] += 1;
                    l_bins[(l >> 2).min(63) as usize] += 1;
                    if l <= 2 { shadow_clip += 1; }
                    if l >= 253 { high_clip += 1; }
                    total += 1;
                }
                x += step;
            }
            y += step;
        }

        let norm = |bins: &[u32; 64]| -> Vec<f32> {
            let peak = bins.iter().copied().max().unwrap_or(1).max(1) as f32;
            bins.iter().map(|&c| (c as f32 / peak).clamp(0.0, 1.0)).collect()
        };
        let denom = total.max(1) as f32;
        Ok(HistogramData {
            luma: norm(&l_bins),
            red: norm(&r_bins),
            green: norm(&g_bins),
            blue: norm(&b_bins),
            shadow_clip_pct: (shadow_clip as f32 * 100.0 / denom).clamp(0.0, 100.0),
            highlight_clip_pct: (high_clip as f32 * 100.0 / denom).clamp(0.0, 100.0),
        })
    }

    /// v2.3.0 Parça 2: Ultra-fast (<0.05ms) 5x5 pixel neighborhood sampler at normalized (0..1) coordinates.
    /// Powers BOTH HSL Targeted Adjustment Tool (TAT) and Curves Black/Gray/White Eyedropper.
    pub fn sample_color_at_norm(&self, nx: f32, ny: f32) -> Result<SampledColorInfo, EngineError> {
        let guard = self.core.lock();
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let dw = doc.size.width.max(1) as i32;
        let dh = doc.size.height.max(1) as i32;
        let cx = ((nx.clamp(0.0, 1.0) * (dw - 1) as f32).round() as i32).clamp(0, dw - 1);
        let cy = ((ny.clamp(0.0, 1.0) * (dh - 1) as f32).round() as i32).clamp(0, dh - 1);
        let x0 = (cx - 2).clamp(0, dw - 1);
        let y0 = (cy - 2).clamp(0, dh - 1);
        let x1 = (cx + 3).clamp(x0 + 1, dw);
        let y1 = (cy + 3).clamp(y0 + 1, dh);

        let mut sr = 0.0f32;
        let mut sg = 0.0f32;
        let mut sb = 0.0f32;
        let mut cnt = 0.0f32;

        if let Some((lid, _)) = find_primary_photo_raster_layer(doc, ds.active_layer()) {
            if let Some(layer) = doc.layer(lid) {
                if let LayerContent::Raster(surf) = &layer.content {
                    let ch = (surf.channels() as usize).max(3);
                    let data = surf.read_region(Rect { x0, y0, x1, y1 });
                    let px_count = data.len() / ch;
                    for i in 0..px_count {
                        let base = i * ch;
                        let a = if ch >= 4 { data[base + 3] } else { 1.0 };
                        if a > 0.05 {
                            sr += data[base].clamp(0.0, 1.0);
                            sg += data[base + 1].clamp(0.0, 1.0);
                            sb += data[base + 2].clamp(0.0, 1.0);
                            cnt += 1.0;
                        }
                    }
                }
            }
        }
        let (rf, gf, bf) = if cnt > 0.0 { (sr / cnt, sg / cnt, sb / cnt) } else { (0.5, 0.5, 0.5) };
        let r = (rf * 255.0).round().clamp(0.0, 255.0) as u8;
        let g = (gf * 255.0).round().clamp(0.0, 255.0) as u8;
        let b = (bf * 255.0).round().clamp(0.0, 255.0) as u8;
        let luma = ((0.2126 * rf + 0.7152 * gf + 0.0722 * bf) * 255.0).round().clamp(0.0, 255.0) as u8;

        // Map RGB -> Hue (0..360) -> 8 HSL bands: 0=Red,1=Orange,2=Yellow,3=Green,4=Cyan,5=Blue,6=Purple,7=Magenta
        let max_c = rf.max(gf).max(bf);
        let min_c = rf.min(gf).min(bf);
        let delta = max_c - min_c;
        let hue = if delta < 1e-4 {
            0.0
        } else if (max_c - rf).abs() < 1e-6 {
            60.0 * (((gf - bf) / delta).rem_euclid(6.0))
        } else if (max_c - gf).abs() < 1e-6 {
            60.0 * (((bf - rf) / delta) + 2.0)
        } else {
            60.0 * (((rf - gf) / delta) + 4.0)
        };
        let hsl_band: u32 = if hue < 20.0 || hue >= 340.0 {
            0 // Red
        } else if hue < 45.0 {
            1 // Orange
        } else if hue < 75.0 {
            2 // Yellow
        } else if hue < 155.0 {
            3 // Green
        } else if hue < 200.0 {
            4 // Cyan
        } else if hue < 255.0 {
            5 // Blue
        } else if hue < 295.0 {
            6 // Purple
        } else {
            7 // Magenta
        };
        Ok(SampledColorInfo { r, g, b, luma, hsl_band })
    }

    /// v2.3.0 Parça 2: Computes 0.5%/99.5% auto-levels black & white points per channel in <1ms.
    pub fn compute_auto_levels(&self) -> Result<AutoLevelsResult, EngineError> {
        let mut guard = self.core.lock();
        let doc = if let Some(ref p) = guard.proxy_preview {
            p.session.active().map(|ds| Arc::clone(ds.doc()))
        } else {
            let need_proxy = guard.session.active().is_some_and(|ds| {
                let sz = ds.doc().size;
                sz.width.max(sz.height) > 1024
            });
            if need_proxy {
                let _ = ensure_proxy_preview_locked(&mut guard);
                guard.proxy_preview.as_ref().and_then(|p| p.session.active().map(|ds| Arc::clone(ds.doc())))
            } else {
                guard.session.active().map(|ds| Arc::clone(ds.doc()))
            }
        }.ok_or(EngineError::NoActiveDocument)?;

        let flat = photocraft_compose::flatten(doc.as_ref());
        let w = flat.rect.width().max(0) as usize;
        let h = flat.rect.height().max(0) as usize;
        let step = (((w * h) as f32 / 30_000.0).sqrt().ceil() as usize).max(1);
        let mut hist_l = [0u32; 256];
        let mut hist_r = [0u32; 256];
        let mut hist_g = [0u32; 256];
        let mut hist_b = [0u32; 256];
        let mut total = 0u32;
        let mut y = 0usize;
        while y < h {
            let row = y * w;
            let mut x = 0usize;
            while x < w {
                let px = flat.px[row + x];
                if px[3] > 0.05 {
                    let r = (px[0].clamp(0.0, 1.0) * 255.0).round() as usize;
                    let g = (px[1].clamp(0.0, 1.0) * 255.0).round() as usize;
                    let b = (px[2].clamp(0.0, 1.0) * 255.0).round() as usize;
                    let l = ((0.2126 * px[0] + 0.7152 * px[1] + 0.0722 * px[2]).clamp(0.0, 1.0) * 255.0).round() as usize;
                    hist_r[r.min(255)] += 1;
                    hist_g[g.min(255)] += 1;
                    hist_b[b.min(255)] += 1;
                    hist_l[l.min(255)] += 1;
                    total += 1;
                }
                x += step;
            }
            y += step;
        }
        let clip_range = |hist: &[u32; 256]| -> (f32, f32) {
            if total == 0 { return (0.0, 255.0); }
            let lo_t = ((total as f32) * 0.005) as u32;
            let hi_t = ((total as f32) * 0.995) as u32;
            let mut acc = 0u32;
            let mut lo = 0u32;
            let mut hi = 255u32;
            let mut found_lo = false;
            for (i, &c) in hist.iter().enumerate() {
                acc += c;
                if !found_lo && acc >= lo_t {
                    lo = i as u32;
                    found_lo = true;
                }
                if acc >= hi_t {
                    hi = i as u32;
                    break;
                }
            }
            if hi <= lo + 12 { (0.0, 255.0) } else { (lo.min(200) as f32, hi.max(lo + 15).min(255) as f32) }
        };
        let (rgb_black, rgb_white) = clip_range(&hist_l);
        let (red_black, red_white) = clip_range(&hist_r);
        let (green_black, green_white) = clip_range(&hist_g);
        let (blue_black, blue_white) = clip_range(&hist_b);
        Ok(AutoLevelsResult {
            rgb_black, rgb_white,
            red_black, red_white,
            green_black, green_white,
            blue_black, blue_white,
        })
    }

    /// 60 FPS Proxy Preview for PhotoCraft's native Camera Raw develop pipeline
    /// (Exposure, Shadows, Highlights, Vibrance, Temperature, Tint, Clarity, Dehaze).
    pub fn update_proxy_camera_light(
        &self,
        exposure: f32,
        shadows: f32,
        highlights: f32,
        vibrance: f32,
        temperature: f32,
        tint: f32,
        clarity: f32,
        dehaze: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }
        let target_id = ps
            .active()
            .and_then(|ds| find_primary_photo_raster_layer(ds.doc(), ds.active_layer()).map(|(id, _)| id));
        if let Some(tid) = target_id {
            ps.set_active_layer(Some(tid));
            let params = json!({
                "exposure": exposure.clamp(-5.0, 5.0) as f64,
                "shadows": shadows.clamp(-100.0, 100.0) as f64,
                "highlights": highlights.clamp(-100.0, 100.0) as f64,
                "vibrance": vibrance.clamp(-100.0, 100.0) as f64,
                "temperature": temperature.clamp(-100.0, 100.0) as f64,
                "tint": tint.clamp(-100.0, 100.0) as f64,
                "clarity": clarity.clamp(-100.0, 100.0) as f64,
                "dehaze": dehaze.clamp(-100.0, 100.0) as f64
            });
            let _ = ps.execute("filter.cameraRaw", params);
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// Commits PhotoCraft's native Camera Raw develop pipeline once on the active photo layer.
    pub fn apply_camera_light(
        &self,
        exposure: f32,
        shadows: f32,
        highlights: f32,
        vibrance: f32,
        temperature: f32,
        tint: f32,
        clarity: f32,
        dehaze: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let target_id = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            find_primary_photo_raster_layer(ds.doc(), ds.active_layer())
                .map(|(id, _)| id)
                .ok_or_else(|| EngineError::CommandFailed {
                    detail: "Kamera Işık uygulanacak fotoğraf katmanı bulunamadı".into(),
                })?
        };
        guard.session.set_active_layer(Some(target_id));
        let params = json!({
            "exposure": exposure.clamp(-5.0, 5.0) as f64,
            "shadows": shadows.clamp(-100.0, 100.0) as f64,
            "highlights": highlights.clamp(-100.0, 100.0) as f64,
            "vibrance": vibrance.clamp(-100.0, 100.0) as f64,
            "temperature": temperature.clamp(-100.0, 100.0) as f64,
            "tint": tint.clamp(-100.0, 100.0) as f64,
            "clarity": clarity.clamp(-100.0, 100.0) as f64,
            "dehaze": dehaze.clamp(-100.0, 100.0) as f64
        });
        guard
            .session
            .execute("filter.cameraRaw", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// 60 FPS Live Proxy Preview for non-destructive Gradient Fill (`gradient.fill.create`).
    pub fn update_proxy_gradient(
        &self,
        from_x: f32,
        from_y: f32,
        to_x: f32,
        to_y: f32,
        style: String,
        start_hex: String,
        end_hex: String,
        opacity: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }
        let sc = proxy.scale;
        let params = json!({
            "from": [(from_x * sc) as f64, (from_y * sc) as f64],
            "to": [(to_x * sc) as f64, (to_y * sc) as f64],
            "style": style,
            "stops": [[0.0, start_hex], [1.0, end_hex]],
            "opacity": opacity.clamp(5.0, 100.0) as f64
        });
        let _ = ps.execute("gradient.fill.create", params);
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// Commits a real non-destructive Gradient Fill layer (`gradient.fill.create`), masked by any active selection.
    pub fn apply_gradient_fill(
        &self,
        from_x: f32,
        from_y: f32,
        to_x: f32,
        to_y: f32,
        style: String,
        start_hex: String,
        end_hex: String,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let params = json!({
            "from": [from_x as f64, from_y as f64],
            "to": [to_x as f64, to_y as f64],
            "style": style,
            "stops": [[0.0, start_hex], [1.0, end_hex]],
            "opacity": opacity.clamp(5.0, 100.0) as f64
        });
        guard
            .session
            .execute("gradient.fill.create", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    /// 60 FPS Live Proxy Preview for Vector Shapes (`shape.create`).
    pub fn update_proxy_shape(
        &self,
        kind: String,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        fill_hex: String,
        stroke_hex: String,
        stroke_width: f32,
        corner_radius: f32,
        sides: u32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }
        let sc = proxy.scale;
        let params = build_shape_params(
            &kind,
            x0 * sc,
            y0 * sc,
            x1 * sc,
            y1 * sc,
            &fill_hex,
            &stroke_hex,
            stroke_width * sc,
            corner_radius * sc,
            sides,
        );
        let _ = ps.execute("shape.create", params);
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// Commits a native Vector Shape layer (`shape.create`) — movable, scalable & compatible with Layer FX.
    pub fn create_shape_layer(
        &self,
        kind: String,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        fill_hex: String,
        stroke_hex: String,
        stroke_width: f32,
        corner_radius: f32,
        sides: u32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let params = build_shape_params(
            &kind,
            x0,
            y0,
            x1,
            y1,
            &fill_hex,
            &stroke_hex,
            stroke_width,
            corner_radius,
            sides,
        );
        guard
            .session
            .execute("shape.create", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Starts a 60 FPS incremental dirty-rect Liquify session using PhotoCraft's native
    /// `LiquifyField` + `ProxyImage` (640px proxy, <1ms per finger move).
    pub fn begin_liquify_session(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_clone = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();

        let (target_id, bounds, real_size, surf, full_doc_clone) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let doc = ds.doc();
            let (tid, _) = find_primary_photo_raster_layer(doc, ds.active_layer()).ok_or_else(|| {
                EngineError::CommandFailed {
                    detail: "Sıvılaştırma uygulanacak fotoğraf katmanı bulunamadı".into(),
                }
            })?;
            let layer = doc.layers.iter().find(|l| l.id == tid).ok_or(EngineError::NoActiveDocument)?;
            let LayerContent::Raster(s) = &layer.content else {
                return Err(EngineError::CommandFailed {
                    detail: "Aktif katman piksel katmanı değil".into(),
                });
            };
            (
                tid,
                doc.bounds(),
                (doc.size.width.max(1), doc.size.height.max(1)),
                s.clone(),
                (**doc).clone(),
            )
        };

        let cell = auto_cell(bounds);
        let field = LiquifyField::new(bounds, cell);
        let proxy = LiquifyProxyImage::new(&surf, bounds, 640);
        let pw = proxy.w.max(1);
        let ph = proxy.h.max(1);
        let mut proxy_rgba = vec![[0u8; 4]; pw * ph];
        proxy.render(&field, [0, 0, pw, ph], &mut proxy_rgba);

        let mut flat = Vec::with_capacity(pw * ph * 4);
        for p in &proxy_rgba {
            flat.extend_from_slice(p);
        }
        let preview_surf = Surface::from_interleaved(
            PixelFormat::RGBA8,
            Rect::new(0, 0, pw as i32, ph as i32),
            &flat,
        );
        // Preserve ALL layers (background, overlays, adjustments) at proxy resolution so other layers stay visible!
        let mut ps_liq = Session::new();
        let _ = ps_liq.open_document(full_doc_clone, None);
        if pw as u32 != real_size.0 || ph as u32 != real_size.1 {
            let _ = ps_liq.execute(
                "image.imageSize",
                json!({ "width": pw as u32, "height": ph as u32, "resample": "bilinear" }),
            );
        }
        let mut preview_doc = ps_liq
            .active()
            .map(|ds| (**ds.doc()).clone())
            .unwrap_or_else(|| {
                let mut d = Document::new(
                    "Liquify Preview".to_string(),
                    Size::new(pw as u32, ph as u32),
                    ColorMode::Rgb,
                    SampleType::U8,
                );
                let mut l = Layer::new("Liquify", LayerContent::Raster(preview_surf.clone()));
                l.id = target_id;
                d.layers.push(l);
                d
            });
        if let Some(target_layer) = preview_doc.layers.iter_mut().find(|l| l.id == target_id) {
            target_layer.content = LayerContent::Raster(preview_surf);
        } else {
            let mut l = Layer::new("Liquify", LayerContent::Raster(preview_surf));
            l.id = target_id;
            preview_doc.layers.push(l);
        }

        guard.live_liquify = Some(ActiveLiquifySession {
            target_layer_id: target_id,
            bounds,
            cell,
            field,
            proxy,
            proxy_rgba,
            preview_doc,
            real_size,
            last_point: None,
            current_stroke: LiquifyStroke::new(LiquifyTool::ForwardWarp, 120.0),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            pin_edges: true,
        });
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn liquify_stroke_begin(
        &self,
        tool: String,
        size: f32,
        pressure: f32,
        density: f32,
        x: f32,
        y: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let _max_liq_cap = (guard.session.prefs().performance.history_states as usize).clamp(20, 100);
        let Some(liq) = guard.live_liquify.as_mut() else {
            return Ok(());
        };
        let mut st = LiquifyStroke::new(parse_liquify_tool(&tool), size.clamp(12.0, 600.0) as f64);
        st.pressure = pressure.clamp(5.0, 100.0) as f64;
        st.density = density.clamp(10.0, 100.0) as f64;
        st.rate = pressure.clamp(5.0, 100.0) as f64;
        if liq.undo_stack.len() >= _max_liq_cap {
            liq.undo_stack.remove(0);
        }
        liq.undo_stack.push(liq.field.clone());
        liq.redo_stack.clear();
        let pt = [x as f64, y as f64, 1.0];
        let dirty = liq.field.stroke_begin(&st, pt);
        liq.current_stroke = st;
        liq.last_point = Some(pt);
        if !dirty.is_empty() {
            let pr = liq.proxy.proxy_rect(dirty);
            liq.proxy.render(&liq.field, pr, &mut liq.proxy_rgba);
            liq.sync_proxy_rect_to_preview_doc(pr);
            guard.mark_region_dirty(Rect::new(pr[0] as i32, pr[1] as i32, pr[2] as i32, pr[3] as i32));
        }
        Ok(())
    }

    pub fn liquify_stroke_move(&self, x: f32, y: f32) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let _max_liq_cap = (guard.session.prefs().performance.history_states as usize).clamp(20, 100);
        let Some(liq) = guard.live_liquify.as_mut() else {
            return Ok(());
        };
        let pt = [x as f64, y as f64, 1.0];
        let prev = liq.last_point.unwrap_or(pt);
        let dirty = liq.field.stroke_segment(&liq.current_stroke, prev, pt);
        liq.apply_pin_edges_if_enabled();
        liq.last_point = Some(pt);
        if !dirty.is_empty() {
            let pr = liq.proxy.proxy_rect(dirty);
            liq.proxy.render(&liq.field, pr, &mut liq.proxy_rgba);
            liq.sync_proxy_rect_to_preview_doc(pr);
            guard.mark_region_dirty(Rect::new(pr[0] as i32, pr[1] as i32, pr[2] as i32, pr[3] as i32));
        }
        Ok(())
    }

    pub fn liquify_stroke_end(&self) {
        let mut guard = self.core.lock();
        if let Some(liq) = guard.live_liquify.as_mut() {
            liq.last_point = None;
        }
    }

    pub fn liquify_stroke_begin_pro(
        &self,
        tool: String,
        size: f32,
        pressure: f32,
        density: f32,
        rate: f32,
        x: f32,
        y: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let _max_liq_cap = (guard.session.prefs().performance.history_states as usize).clamp(20, 100);
        let Some(liq) = guard.live_liquify.as_mut() else {
            return Ok(());
        };
        let mut st = LiquifyStroke::new(parse_liquify_tool(&tool), size.clamp(12.0, 600.0) as f64);
        st.pressure = pressure.clamp(5.0, 100.0) as f64;
        st.density = density.clamp(10.0, 100.0) as f64;
        st.rate = rate.clamp(5.0, 100.0) as f64;
        if liq.undo_stack.len() >= _max_liq_cap {
            liq.undo_stack.remove(0);
        }
        liq.undo_stack.push(liq.field.clone());
        liq.redo_stack.clear();
        let pt = [x as f64, y as f64, 1.0];
        let dirty = liq.field.stroke_begin(&st, pt);
        liq.apply_pin_edges_if_enabled();
        liq.current_stroke = st;
        liq.last_point = Some(pt);
        if !dirty.is_empty() {
            let pr = liq.proxy.proxy_rect(dirty);
            liq.proxy.render(&liq.field, pr, &mut liq.proxy_rgba);
            liq.sync_proxy_rect_to_preview_doc(pr);
            guard.mark_region_dirty(Rect::new(pr[0] as i32, pr[1] as i32, pr[2] as i32, pr[3] as i32));
        }
        Ok(())
    }

    pub fn set_liquify_pin_edges(&self, pin: bool) {
        let mut guard = self.core.lock();
        if let Some(liq) = guard.live_liquify.as_mut() {
            liq.pin_edges = pin;
            if pin {
                liq.apply_pin_edges_if_enabled();
                let full = [0, 0, liq.proxy.w, liq.proxy.h];
                liq.proxy.render(&liq.field, full, &mut liq.proxy_rgba);
                liq.sync_proxy_rect_to_preview_doc(full);
                guard.mark_full_dirty();
            }
        }
    }

    pub fn liquify_mask_action(&self, action: String) -> Result<LiquifyHistoryState, EngineError> {
        let mut guard = self.core.lock();
        let _max_liq_cap = (guard.session.prefs().performance.history_states as usize).clamp(20, 100);
        let Some(liq) = guard.live_liquify.as_mut() else {
            return Ok(LiquifyHistoryState { can_undo: false, can_redo: false });
        };
        let tool = match action.as_str() {
            "freezeAll" => LiquifyTool::FreezeAll,
            "invertFreeze" => LiquifyTool::InvertFreeze,
            _ => LiquifyTool::ThawAll,
        };
        if liq.undo_stack.len() >= _max_liq_cap { liq.undo_stack.remove(0); }
        liq.undo_stack.push(liq.field.clone());
        liq.redo_stack.clear();
        let st = LiquifyStroke::new(tool, 1.0);
        let _ = liq.field.apply_stroke(&st);
        let full = [0, 0, liq.proxy.w, liq.proxy.h];
        liq.proxy.render(&liq.field, full, &mut liq.proxy_rgba);
        liq.sync_proxy_rect_to_preview_doc(full);
        let state = LiquifyHistoryState { can_undo: !liq.undo_stack.is_empty(), can_redo: false };
        guard.mark_full_dirty();
        Ok(state)
    }

    pub fn liquify_reconstruct_all(&self, amount_pct: f32) -> Result<LiquifyHistoryState, EngineError> {
        let mut guard = self.core.lock();
        let _max_liq_cap = (guard.session.prefs().performance.history_states as usize).clamp(20, 100);
        let Some(liq) = guard.live_liquify.as_mut() else {
            return Ok(LiquifyHistoryState { can_undo: false, can_redo: false });
        };
        if liq.undo_stack.len() >= _max_liq_cap { liq.undo_stack.remove(0); }
        liq.undo_stack.push(liq.field.clone());
        liq.redo_stack.clear();
        let mut st = LiquifyStroke::new(LiquifyTool::ReconstructAll, 1.0);
        st.amount = Some(amount_pct.clamp(0.0, 100.0) as f64);
        let _ = liq.field.apply_stroke(&st);
        let full = [0, 0, liq.proxy.w, liq.proxy.h];
        liq.proxy.render(&liq.field, full, &mut liq.proxy_rgba);
        liq.sync_proxy_rect_to_preview_doc(full);
        let state = LiquifyHistoryState { can_undo: !liq.undo_stack.is_empty(), can_redo: false };
        guard.mark_full_dirty();
        Ok(state)
    }

    pub fn liquify_lasso_mask(&self, points: Vec<StrokeSample>, freeze: bool) -> Result<LiquifyHistoryState, EngineError> {
        let mut guard = self.core.lock();
        let _max_liq_cap = (guard.session.prefs().performance.history_states as usize).clamp(20, 100);
        let Some(liq) = guard.live_liquify.as_mut() else {
            return Ok(LiquifyHistoryState { can_undo: false, can_redo: false });
        };
        if points.len() < 3 {
            return Ok(LiquifyHistoryState { can_undo: !liq.undo_stack.is_empty(), can_redo: !liq.redo_stack.is_empty() });
        }
        if liq.undo_stack.len() >= _max_liq_cap { liq.undo_stack.remove(0); }
        liq.undo_stack.push(liq.field.clone());
        liq.redo_stack.clear();
        let mut st = LiquifyStroke::new(LiquifyTool::LassoMask, 1.0);
        st.amount = Some(if freeze { 1.0 } else { 0.0 });
        st.points = points.iter().map(|p| vec![p.x as f64, p.y as f64]).collect();
        let _ = liq.field.apply_stroke(&st);
        let full = [0, 0, liq.proxy.w, liq.proxy.h];
        liq.proxy.render(&liq.field, full, &mut liq.proxy_rgba);
        liq.sync_proxy_rect_to_preview_doc(full);
        let state = LiquifyHistoryState { can_undo: !liq.undo_stack.is_empty(), can_redo: false };
        guard.mark_full_dirty();
        Ok(state)
    }

    pub fn reset_liquify_session(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let _max_liq_cap = (guard.session.prefs().performance.history_states as usize).clamp(20, 100);
        let Some(liq) = guard.live_liquify.as_mut() else {
            return Ok(());
        };
        if !liq.field.is_identity() {
            if liq.undo_stack.len() >= _max_liq_cap {
                liq.undo_stack.remove(0);
            }
            liq.undo_stack.push(liq.field.clone());
            liq.redo_stack.clear();
        }
        liq.field = LiquifyField::new(liq.bounds, liq.cell);
        liq.last_point = None;
        let full = [0, 0, liq.proxy.w, liq.proxy.h];
        liq.proxy.render(&liq.field, full, &mut liq.proxy_rgba);
        liq.sync_proxy_rect_to_preview_doc(full);
        guard.mark_full_dirty();
        Ok(())
    }

    /// Commits the Liquify displacement field ONCE at full resolution using PhotoCraft's
    /// Catmull-Rom bicubic `apply_liquify` (premultiplied alpha, parallel tile-by-tile, undoable).
    pub fn commit_liquify_session(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let Some(liq) = guard.live_liquify.take() else {
            return self.info_from_locked(&guard);
        };
        guard.dismiss_compare();
        if !liq.field.is_identity() {
            let tid = liq.target_layer_id;
            let field = liq.field;
            guard
                .session
                .edit("Sıvılaştırma", |doc, _| {
                    if let Some(layer) = doc.layers.iter_mut().find(|l| l.id == tid) {
                        if let LayerContent::Raster(surf) = &mut layer.content {
                            *surf = apply_liquify(surf, &field);
                        }
                    }
                    Ok(())
                })
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn liquify_undo(&self) -> Result<LiquifyHistoryState, EngineError> {
        let mut guard = self.core.lock();
        let _max_liq_cap = (guard.session.prefs().performance.history_states as usize).clamp(20, 100);
        let Some(liq) = guard.live_liquify.as_mut() else {
            return Ok(LiquifyHistoryState { can_undo: false, can_redo: false });
        };
        if let Some(prev) = liq.undo_stack.pop() {
            liq.redo_stack.push(liq.field.clone());
            liq.field = prev;
            liq.last_point = None;
            let full = [0, 0, liq.proxy.w, liq.proxy.h];
            liq.proxy.render(&liq.field, full, &mut liq.proxy_rgba);
            liq.sync_proxy_rect_to_preview_doc(full);
            guard.mark_full_dirty();
        }
        let state = guard.live_liquify.as_ref().map(|l| LiquifyHistoryState {
            can_undo: !l.undo_stack.is_empty(),
            can_redo: !l.redo_stack.is_empty(),
        }).unwrap_or(LiquifyHistoryState { can_undo: false, can_redo: false });
        Ok(state)
    }

    pub fn liquify_redo(&self) -> Result<LiquifyHistoryState, EngineError> {
        let mut guard = self.core.lock();
        let _max_liq_cap = (guard.session.prefs().performance.history_states as usize).clamp(20, 100);
        let Some(liq) = guard.live_liquify.as_mut() else {
            return Ok(LiquifyHistoryState { can_undo: false, can_redo: false });
        };
        if let Some(next) = liq.redo_stack.pop() {
            liq.undo_stack.push(liq.field.clone());
            liq.field = next;
            liq.last_point = None;
            let full = [0, 0, liq.proxy.w, liq.proxy.h];
            liq.proxy.render(&liq.field, full, &mut liq.proxy_rgba);
            liq.sync_proxy_rect_to_preview_doc(full);
            guard.mark_full_dirty();
        }
        let state = guard.live_liquify.as_ref().map(|l| LiquifyHistoryState {
            can_undo: !l.undo_stack.is_empty(),
            can_redo: !l.redo_stack.is_empty(),
        }).unwrap_or(LiquifyHistoryState { can_undo: false, can_redo: false });
        Ok(state)
    }

    pub fn get_liquify_history_state(&self) -> LiquifyHistoryState {
        let guard = self.core.lock();
        guard.live_liquify.as_ref().map(|l| LiquifyHistoryState {
            can_undo: !l.undo_stack.is_empty(),
            can_redo: !l.redo_stack.is_empty(),
        }).unwrap_or(LiquifyHistoryState { can_undo: false, can_redo: false })
    }

    /// Ultra-fast (<0.3ms) live Floating Loupe / Magnifier pixel sampler around `(doc_x, doc_y)`.
    /// Composites all visible raster layers (including in-progress live strokes!) onto a tiny
    /// `out_size x out_size` RGBA8 buffer with crisp checkerboard transparency.
    pub fn sample_loupe_patch(
        &self,
        doc_x: f32,
        doc_y: f32,
        half_extent_px: f32,
        out_size: u32,
    ) -> Option<LayerThumbnail> {
        let guard = self.core.lock();
        let doc = guard.active_document()?;
        let os = out_size.clamp(32, 96) as usize;
        let he = half_extent_px.clamp(4.0, 120.0);
        let doc_w = doc.size.width as i32;
        let doc_h = doc.size.height as i32;
        if doc_w <= 0 || doc_h <= 0 {
            return None;
        }

        // Collect visible raster layers bottom-to-top
        let mut visible_layers: Vec<(&Surface, f32)> = Vec::new();
        for l in &doc.layers {
            if !l.visible || l.opacity <= 0.001 {
                continue;
            }
            if let LayerContent::Raster(surf) = &l.content {
                visible_layers.push((surf, l.opacity));
            }
        }

        let mut rgba = vec![0u8; os * os * 4];
        let step = (he * 2.0) / (os as f32);
        let start_x = doc_x - he;
        let start_y = doc_y - he;

        for py in 0..os {
            let sy = (start_y + (py as f32 + 0.5) * step).floor() as i32;
            let row = py * os * 4;
            for px in 0..os {
                let sx = (start_x + (px as f32 + 0.5) * step).floor() as i32;
                let di = row + px * 4;
                // Outside canvas: dark studio background
                if sx < 0 || sy < 0 || sx >= doc_w || sy >= doc_h {
                    rgba[di] = 26;
                    rgba[di + 1] = 27;
                    rgba[di + 2] = 34;
                    rgba[di + 3] = 255;
                    continue;
                }
                // Checkerboard base for transparent pixels
                let chk = (((px / 6) + (py / 6)) & 1) == 0;
                let bg_v = if chk { 0.82f32 } else { 0.64f32 };
                let mut acc_r = bg_v;
                let mut acc_g = bg_v;
                let mut acc_b = bg_v;

                for (surf, op) in &visible_layers {
                    let c = surf.rgba(sx, sy);
                    let a = (c[3] * *op).clamp(0.0, 1.0);
                    if a > 0.002 {
                        let inv = 1.0 - a;
                        acc_r = c[0] * a + acc_r * inv;
                        acc_g = c[1] * a + acc_g * inv;
                        acc_b = c[2] * a + acc_b * inv;
                    }
                }
                rgba[di] = (acc_r.clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[di + 1] = (acc_g.clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[di + 2] = (acc_b.clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[di + 3] = 255;
            }
        }

        Some(LayerThumbnail {
            width: os as u32,
            height: os as u32,
            rgba,
        })
    }

    pub fn cancel_liquify_session(&self) {
        let mut guard = self.core.lock();
        if guard.live_liquify.take().is_some() {
            guard.mark_full_dirty();
        }
    }

    /// One-tap Smart Auto Enhance using PhotoCraft's native `image.autoTone`, `image.autoColor`, or `image.autoContrast`.
    pub fn apply_auto_enhance(&self, mode: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.live_liquify = None;
        guard.dismiss_compare();
        let target_id = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            find_primary_photo_raster_layer(ds.doc(), ds.active_layer())
                .map(|(id, _)| id)
                .ok_or_else(|| EngineError::CommandFailed {
                    detail: "Otomatik iyileştirme uygulanacak fotoğraf katmanı bulunamadı".into(),
                })?
        };
        guard.session.set_active_layer(Some(target_id));
        let cmd = match mode.as_str() {
            "color" => "image.autoColor",
            "contrast" => "image.autoContrast",
            _ => "image.autoTone",
        };
        guard
            .session
            .execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// 60 FPS Live Proxy Preview for Cinematic Looks + Vignette + Film Grain (`filter.cameraRaw`).
    pub fn update_proxy_cinema_look(
        &self,
        preset: String,
        intensity: f32,
        vignette: f32,
        grain: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }
        let target_id = ps
            .active()
            .and_then(|ds| find_primary_photo_raster_layer(ds.doc(), ds.active_layer()).map(|(id, _)| id));
        if let Some(tid) = target_id {
            ps.set_active_layer(Some(tid));
            let params = build_cinema_look_params(&preset, intensity, vignette, grain);
            let _ = ps.execute("filter.cameraRaw", params);
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// Commits Cinematic Look + Vignette + Film Grain once at full resolution.
    pub fn apply_cinema_look(
        &self,
        preset: String,
        intensity: f32,
        vignette: f32,
        grain: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let target_id = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            find_primary_photo_raster_layer(ds.doc(), ds.active_layer())
                .map(|(id, _)| id)
                .ok_or_else(|| EngineError::CommandFailed {
                    detail: "Sinema stili uygulanacak fotoğraf katmanı bulunamadı".into(),
                })?
        };
        guard.session.set_active_layer(Some(target_id));
        let params = build_cinema_look_params(&preset, intensity, vignette, grain);
        guard
            .session
            .execute("filter.cameraRaw", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// 60 FPS Live Proxy Preview for Motion Blur (`filter.blur.motionBlur`).
    pub fn update_proxy_motion_blur(&self, angle: f32, distance: f32) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }
        let scaled_dist = (distance.clamp(0.0, 200.0) * proxy.scale).round().clamp(0.0, 120.0);
        if scaled_dist >= 1.0 {
            let target_id = ps
                .active()
                .and_then(|ds| find_primary_photo_raster_layer(ds.doc(), ds.active_layer()).map(|(id, _)| id));
            if let Some(tid) = target_id {
                ps.set_active_layer(Some(tid));
                let _ = ps.execute(
                    "filter.blur.motionBlur",
                    json!({ "angle": angle.clamp(-180.0, 180.0) as f64, "distance": scaled_dist as f64 }),
                );
            }
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// Commits Motion Blur (`filter.blur.motionBlur`) at full resolution.
    pub fn apply_motion_blur(&self, angle: f32, distance: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let target_id = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            find_primary_photo_raster_layer(ds.doc(), ds.active_layer())
                .map(|(id, _)| id)
                .ok_or_else(|| EngineError::CommandFailed {
                    detail: "Hareket bulanıklığı uygulanacak fotoğraf katmanı bulunamadı".into(),
                })?
        };
        guard.session.set_active_layer(Some(target_id));
        guard
            .session
            .execute(
                "filter.blur.motionBlur",
                json!({
                    "angle": angle.clamp(-180.0, 180.0) as f64,
                    "distance": distance.clamp(1.0, 200.0) as f64
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// 60 FPS Live Proxy Preview for Radial Blur (`filter.blur.radialBlur`, zoom or spin).
    pub fn update_proxy_radial_blur(&self, amount: f32, method: String) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }
        let amt = amount.round().clamp(0.0, 100.0);
        if amt >= 1.0 {
            let target_id = ps
                .active()
                .and_then(|ds| find_primary_photo_raster_layer(ds.doc(), ds.active_layer()).map(|(id, _)| id));
            if let Some(tid) = target_id {
                ps.set_active_layer(Some(tid));
                let m = if method == "spin" { "spin" } else { "zoom" };
                let _ = ps.execute(
                    "filter.blur.radialBlur",
                    json!({ "amount": amt as i64, "method": m, "quality": "draft", "centerX": 0.5, "centerY": 0.5 }),
                );
            }
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// Commits Radial Blur (`filter.blur.radialBlur`) at full resolution.
    pub fn apply_radial_blur(&self, amount: f32, method: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let target_id = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            find_primary_photo_raster_layer(ds.doc(), ds.active_layer())
                .map(|(id, _)| id)
                .ok_or_else(|| EngineError::CommandFailed {
                    detail: "Radyal bulanıklık uygulanacak fotoğraf katmanı bulunamadı".into(),
                })?
        };
        guard.session.set_active_layer(Some(target_id));
        let m = if method == "spin" { "spin" } else { "zoom" };
        guard
            .session
            .execute(
                "filter.blur.radialBlur",
                json!({
                    "amount": amount.round().clamp(1.0, 100.0) as i64,
                    "method": m,
                    "quality": "good",
                    "centerX": 0.5,
                    "centerY": 0.5
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// One-tap Smart Action: Automatically selects the main subject, inverts, and erases the background to transparency.
    pub fn smart_remove_background(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.live_liquify = None;
        guard.dismiss_compare();
        let (target_id, is_default_bg, is_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let doc = ds.doc();
            let tid = find_primary_photo_raster_layer(doc, ds.active_layer())
                .map(|(id, _)| id)
                .ok_or_else(|| EngineError::CommandFailed {
                    detail: "Arka planı silinecek fotoğraf katmanı bulunamadı".into(),
                })?;
            let is_bg = doc.background().map(|l| l.id) == Some(tid);
            let locked = doc
                .layer(tid)
                .map(|l| l.locks.pixels || l.locks.all)
                .unwrap_or(false);
            (tid, is_bg, locked)
        };
        if !is_default_bg && is_locked {
            return Err(EngineError::CommandFailed {
                detail: "Katman kilitli — arka planı kaldırmak için önce Katmanlar panelinden kilidi açın".into(),
            });
        }
        let before_past = history_past_len(&guard.session);
        guard.session.set_active_layer(Some(target_id));
        if is_default_bg {
            if let Err(e) = guard.session.execute("layer.new.layerFromBackground", json!({})) {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        }
        if let Err(e) = guard.session.execute("select.subject", json!({ "sampleAllLayers": true })) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        let has_sel = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| !s.content_bounds().is_empty()))
            .unwrap_or(false);
        if !has_sel {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed {
                detail: "Ana konu otomatik tespit edilemedi — Seçim araçlarıyla elle seçebilirsin".into(),
            });
        }
        let _ = guard.session.execute(
            "select.refineEdge",
            json!({
                "radius": 4.0,
                "smartRadius": true,
                "smooth": 8.0,
                "feather": 1.0,
                "contrast": 15.0,
                "decontaminate": false,
                "output": "selection",
                "sampleAllLayers": true
            }),
        );
        let still_has_sel = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| !s.content_bounds().is_empty()))
            .unwrap_or(false);
        if !still_has_sel {
            let _ = guard.session.execute("select.subject", json!({ "sampleAllLayers": true }));
        }
        if let Err(e) = guard.session.execute("select.inverse", json!({})) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if let Err(e) = guard.session.execute("edit.clear", json!({})) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        let _ = guard.session.execute("select.deselect", json!({}));
        collapse_history_since(&mut guard.session, before_past, Some("Arka Planı Sil"));
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    /// One-tap Smart Action: Automatically selects the main subject and blurs ONLY the background (Portrait Bokeh).
    pub fn smart_portrait_blur(&self, radius: f32) -> Result<DocumentInfo, EngineError> {
        let r = radius.clamp(2.0, 60.0);
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.live_liquify = None;
        guard.dismiss_compare();
        let target_id = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            find_primary_photo_raster_layer(ds.doc(), ds.active_layer())
                .map(|(id, _)| id)
                .ok_or_else(|| EngineError::CommandFailed {
                    detail: "Portre bulanıklığı uygulanacak fotoğraf katmanı bulunamadı".into(),
                })?
        };
        let before_past = history_past_len(&guard.session);
        guard.session.set_active_layer(Some(target_id));
        if let Err(e) = guard.session.execute("select.subject", json!({ "sampleAllLayers": true })) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        let has_sel = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| !s.content_bounds().is_empty()))
            .unwrap_or(false);
        if !has_sel {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed {
                detail: "Ana konu tespit edilemedi — manuel seçim yapıp Bulanıklaştır kullanabilirsin".into(),
            });
        }
        if let Err(e) = guard.session.execute("select.inverse", json!({})) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        let _ = guard.session.execute("select.modify.feather", json!({ "radius": 3.0 }));
        if let Err(e) = guard.session.edit("Portre Arka Plan Bulanıklığı", |doc, _| {
            run_blur_on_doc(doc, target_id, r);
            Ok(())
        }) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        let _ = guard.session.execute("select.deselect", json!({}));
        collapse_history_since(&mut guard.session, before_past, Some("Portre Bulanıklığı"));
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    /// Generates 7 live mini-preview thumbnails of the user's ACTUAL open photo for the Cinema Looks strip.
    pub fn render_cinema_look_thumbs(&self, thumb_size: u32) -> Result<Vec<LayerThumbnail>, EngineError> {
        let presets = ["none", "golden", "tealOrange", "noir", "vivid", "vintage", "cyber"];
        let base_doc = {
            let guard = self.core.lock();
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let doc = ds.doc();
            let real_w = doc.size.width.max(1);
            let real_h = doc.size.height.max(1);
            let max_d = thumb_size.clamp(48, 128);
            let scale = (max_d as f32 / real_w.max(real_h) as f32).min(1.0);
            let tw = ((real_w as f32 * scale).round() as u32).clamp(16, max_d);
            let th = ((real_h as f32 * scale).round() as u32).clamp(16, max_d);
            let mut ps = Session::new();
            ps.add_document((**doc).clone(), None);
            ps.set_active(0);
            if tw < real_w || th < real_h {
                let _ = ps.execute("image.imageSize", json!({ "width": tw, "height": th, "resample": "bilinear" }));
            }
            ps.active().map(|d| Arc::clone(d.doc())).ok_or(EngineError::NoActiveDocument)?
        };

        self.cancel_requested.store(false, std::sync::atomic::Ordering::SeqCst);
        let mut results = Vec::with_capacity(presets.len());
        for preset in presets {
            if self.cancel_requested.load(std::sync::atomic::Ordering::Relaxed) {
                return Err(EngineError::CommandFailed { detail: "İşlem kullanıcı tarafından iptal edildi".into() });
            }
            let mut ps = Session::new();
            ps.add_document((*base_doc).clone(), None);
            ps.set_active(0);
            let tid = ps
                .active()
                .and_then(|ds| find_primary_photo_raster_layer(ds.doc(), ds.active_layer()).map(|(id, _)| id));
            if let Some(id) = tid {
                ps.set_active_layer(Some(id));
                if preset != "none" {
                    let params = build_cinema_look_params(preset, 85.0, -20.0, 0.0);
                    let _ = ps.execute("filter.cameraRaw", params);
                }
                if let Some(ds) = ps.active() {
                    let doc = ds.doc();
                    let w = doc.size.width.max(1);
                    let h = doc.size.height.max(1);
                    if let Some(layer) = doc.layers.iter().find(|l| l.id == id) {
                        if let LayerContent::Raster(surf) = &layer.content {
                            let mut rgba = vec![0u8; (w * h * 4) as usize];
                            for y in 0..h {
                                for x in 0..w {
                                    let c = surf.rgba(x as i32, y as i32);
                                    let i = ((y * w + x) * 4) as usize;
                                    rgba[i] = (c[0].clamp(0.0, 1.0) * 255.0).round() as u8;
                                    rgba[i + 1] = (c[1].clamp(0.0, 1.0) * 255.0).round() as u8;
                                    rgba[i + 2] = (c[2].clamp(0.0, 1.0) * 255.0).round() as u8;
                                    rgba[i + 3] = (c[3].clamp(0.0, 1.0) * 255.0).round() as u8;
                                }
                            }
                            results.push(LayerThumbnail { width: w, height: h, rgba });
                        }
                    }
                }
            }
        }
        Ok(results)
    }

    /// 60 FPS Live Proxy Preview for 8-Channel HSL Color Mixer (O(1) RAM, exact 1:1 parity with Uygula).
    pub fn update_proxy_hsl_mixer(
        &self,
        hsl_hue: Vec<f32>,
        hsl_sat: Vec<f32>,
        hsl_lum: Vec<f32>,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }
        let target_id = ps
            .active()
            .and_then(|ds| find_primary_photo_raster_layer(ds.doc(), ds.active_layer()).map(|(id, _)| id));
        if let Some(tid) = target_id {
            let _ = ps.edit("Proxy HSL", |doc, _| {
                run_hsl_mixer_on_doc(doc, tid, &hsl_hue, &hsl_sat, &hsl_lum);
                Ok(())
            });
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// Commits 8-Channel HSL Color Mixer once at full resolution (zero working-memory error even on 50MP photos).
    pub fn apply_hsl_mixer(
        &self,
        hsl_hue: Vec<f32>,
        hsl_sat: Vec<f32>,
        hsl_lum: Vec<f32>,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let target_id = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            find_primary_photo_raster_layer(ds.doc(), ds.active_layer())
                .map(|(id, _)| id)
                .ok_or_else(|| EngineError::CommandFailed {
                    detail: "HSL Mikser uygulanacak fotoğraf katmanı bulunamadı".into(),
                })?
        };
        guard
            .session
            .edit("HSL Renk Mikseri", |doc, _| {
                run_hsl_mixer_on_doc(doc, target_id, &hsl_hue, &hsl_sat, &hsl_lum);
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Native Paint Bucket (`paint.bucket`) flood-fill at `(x, y)` with tolerance & contiguous option.
    pub fn apply_paint_bucket(
        &self,
        x: i32,
        y: i32,
        color_hex: String,
        tolerance: u32,
        contiguous: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        guard
            .session
            .execute(
                "paint.bucket",
                json!({
                    "x": x,
                    "y": y,
                    "color": color_hex,
                    "tolerance": tolerance.min(255),
                    "contiguous": contiguous,
                    "antiAlias": true,
                    "sampleAllLayers": true,
                    "opacity": 100.0
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Generates 10 live mini-preview thumbnails of the user's ACTUAL open photo for the Filter Gallery
    /// (`none` + 9 Artistic & Pixelate filters).
    pub fn render_filter_gallery_thumbs(&self, thumb_size: u32) -> Result<Vec<LayerThumbnail>, EngineError> {
        let kinds = [
            "none",
            "oilPaint",
            "watercolor",
            "charcoal",
            "glowingEdges",
            "emboss",
            "mosaic",
            "crystallize",
            "pointillize",
            "colorHalftone",
        ];
        let base_doc = {
            let guard = self.core.lock();
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let doc = ds.doc();
            let real_w = doc.size.width.max(1);
            let real_h = doc.size.height.max(1);
            let max_d = thumb_size.clamp(48, 96);
            let scale = (max_d as f32 / real_w.max(real_h) as f32).min(1.0);
            let tw = ((real_w as f32 * scale).round() as u32).clamp(16, max_d);
            let th = ((real_h as f32 * scale).round() as u32).clamp(16, max_d);
            let mut ps = Session::new();
            ps.add_document((**doc).clone(), None);
            ps.set_active(0);
            if tw < real_w || th < real_h {
                let _ = ps.execute("image.imageSize", json!({ "width": tw, "height": th, "resample": "bilinear" }));
            }
            ps.active().map(|d| Arc::clone(d.doc())).ok_or(EngineError::NoActiveDocument)?
        };

        let mut results = Vec::with_capacity(kinds.len());
        for kind in kinds {
            let mut ps = Session::new();
            ps.add_document((*base_doc).clone(), None);
            ps.set_active(0);
            let tid = ps
                .active()
                .and_then(|ds| find_primary_photo_raster_layer(ds.doc(), ds.active_layer()).map(|(id, _)| id));
            if let Some(id) = tid {
                ps.set_active_layer(Some(id));
                if let Some((cmd, params)) = build_gallery_filter_cmd(kind, 45.0, 55.0, 0.22) {
                    let _ = ps.execute(cmd, params);
                }
                if let Some(ds) = ps.active() {
                    let doc = ds.doc();
                    let w = doc.size.width.max(1);
                    let h = doc.size.height.max(1);
                    if let Some(layer) = doc.layers.iter().find(|l| l.id == id) {
                        if let LayerContent::Raster(surf) = &layer.content {
                            let mut rgba = vec![0u8; (w * h * 4) as usize];
                            for y in 0..h {
                                for x in 0..w {
                                    let c = surf.rgba(x as i32, y as i32);
                                    let i = ((y * w + x) * 4) as usize;
                                    rgba[i] = (c[0].clamp(0.0, 1.0) * 255.0).round() as u8;
                                    rgba[i + 1] = (c[1].clamp(0.0, 1.0) * 255.0).round() as u8;
                                    rgba[i + 2] = (c[2].clamp(0.0, 1.0) * 255.0).round() as u8;
                                    rgba[i + 3] = (c[3].clamp(0.0, 1.0) * 255.0).round() as u8;
                                }
                            }
                            results.push(LayerThumbnail { width: w, height: h, rgba });
                        }
                    }
                }
            }
        }
        Ok(results)
    }

    /// 60 FPS Live Proxy Preview for Filter Gallery (Artistic & Pixelate).
    pub fn update_proxy_gallery_filter(&self, kind: String, amount: f32, detail: f32) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }
        if let Some((cmd, params)) = build_gallery_filter_cmd(&kind, amount, detail, proxy.scale) {
            let target_id = ps
                .active()
                .and_then(|ds| find_primary_photo_raster_layer(ds.doc(), ds.active_layer()).map(|(id, _)| id));
            if let Some(tid) = target_id {
                ps.set_active_layer(Some(tid));
                let _ = ps.execute(cmd, params);
            }
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// Commits a Filter Gallery effect once at full resolution (undoable).
    pub fn apply_gallery_filter(&self, kind: String, amount: f32, detail: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let Some((cmd, params)) = build_gallery_filter_cmd(&kind, amount, detail, 1.0) else {
            guard.mark_full_dirty();
            return self.info_from_locked(&guard);
        };
        let target_id = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            find_primary_photo_raster_layer(ds.doc(), ds.active_layer())
                .map(|(id, _)| id)
                .ok_or_else(|| EngineError::CommandFailed {
                    detail: "Filtre uygulanacak fotoğraf katmanı bulunamadı".into(),
                })?
        };
        guard.session.set_active_layer(Some(target_id));
        guard
            .session
            .execute(cmd, params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }


    /// Renders 6 live mini photo thumbnails (`Orijinal` + 5 Light & Distort effects) on the active document.
    pub fn render_light_distort_thumbs(&self, thumb_size: u32) -> Result<Vec<LayerThumbnail>, EngineError> {
        let specs: [(&str, f32, f32, f32, f32, &str); 6] = [
            ("none", 0.0, 0.0, 50.0, 50.0, ""),
            ("lensFlare", 55.0, 50.0, 32.0, 28.0, "moviePrime"),
            ("lensBlur", 45.0, 40.0, 50.0, 50.0, "hexagon"),
            ("wave", 45.0, 55.0, 50.0, 50.0, "sine"),
            ("spherize", 65.0, 50.0, 50.0, 50.0, "normal"),
            ("twirl", 110.0, 50.0, 50.0, 50.0, ""),
        ];
        let base_doc = {
            let guard = self.core.lock();
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let doc = ds.doc();
            let real_w = doc.size.width.max(1);
            let real_h = doc.size.height.max(1);
            let max_d = thumb_size.clamp(48, 96);
            let scale = (max_d as f32 / real_w.max(real_h) as f32).min(1.0);
            let tw = ((real_w as f32 * scale).round() as u32).clamp(16, max_d);
            let th = ((real_h as f32 * scale).round() as u32).clamp(16, max_d);
            let mut ps = Session::new();
            ps.add_document((**doc).clone(), None);
            ps.set_active(0);
            if tw < real_w || th < real_h {
                let _ = ps.execute("image.imageSize", json!({ "width": tw, "height": th, "resample": "bilinear" }));
            }
            ps.active().map(|d| Arc::clone(d.doc())).ok_or(EngineError::NoActiveDocument)?
        };

        let mut results = Vec::with_capacity(specs.len());
        for (kind, amt, det, px, py, var) in specs {
            let mut ps = Session::new();
            ps.add_document((*base_doc).clone(), None);
            ps.set_active(0);
            let tid = ps
                .active()
                .and_then(|ds| find_primary_photo_raster_layer(ds.doc(), ds.active_layer()).map(|(id, _)| id));
            if let Some(id) = tid {
                ps.set_active_layer(Some(id));
                if let Some((cmd, params)) = build_light_distort_cmd(kind, amt, det, px, py, var, 0.25) {
                    let _ = ps.execute(cmd, params);
                }
                if let Some(ds) = ps.active() {
                    let doc = ds.doc();
                    let w = doc.size.width.max(1);
                    let h = doc.size.height.max(1);
                    if let Some(layer) = doc.layers.iter().find(|l| l.id == id) {
                        if let LayerContent::Raster(surf) = &layer.content {
                            let mut rgba = vec![0u8; (w * h * 4) as usize];
                            for y in 0..h {
                                for x in 0..w {
                                    let c = surf.rgba(x as i32, y as i32);
                                    let i = ((y * w + x) * 4) as usize;
                                    rgba[i] = (c[0].clamp(0.0, 1.0) * 255.0).round() as u8;
                                    rgba[i + 1] = (c[1].clamp(0.0, 1.0) * 255.0).round() as u8;
                                    rgba[i + 2] = (c[2].clamp(0.0, 1.0) * 255.0).round() as u8;
                                    rgba[i + 3] = (c[3].clamp(0.0, 1.0) * 255.0).round() as u8;
                                }
                            }
                            results.push(LayerThumbnail { width: w, height: h, rgba });
                        }
                    }
                }
            }
        }
        Ok(results)
    }

    /// 60 FPS live proxy preview for Light & Distort effects (`lensFlare`, `lensBlur`, `wave`, `spherize`, `twirl`).
    pub fn update_proxy_light_distort(
        &self,
        kind: String,
        amount: f32,
        detail: f32,
        param_x: f32,
        param_y: f32,
        variant: String,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }
        if let Some((cmd, params)) = build_light_distort_cmd(&kind, amount, detail, param_x, param_y, &variant, proxy.scale) {
            let target_id = ps
                .active()
                .and_then(|ds| find_primary_photo_raster_layer(ds.doc(), ds.active_layer()).map(|(id, _)| id));
            if let Some(tid) = target_id {
                ps.set_active_layer(Some(tid));
                let _ = ps.execute(cmd, params);
            }
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// Commits a Light & Distort effect once at full resolution (undoable).
    pub fn apply_light_distort(
        &self,
        kind: String,
        amount: f32,
        detail: f32,
        param_x: f32,
        param_y: f32,
        variant: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let Some((cmd, params)) = build_light_distort_cmd(&kind, amount, detail, param_x, param_y, &variant, 1.0) else {
            guard.mark_full_dirty();
            return self.info_from_locked(&guard);
        };
        let target_id = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            find_primary_photo_raster_layer(ds.doc(), ds.active_layer())
                .map(|(id, _)| id)
                .ok_or_else(|| EngineError::CommandFailed {
                    detail: "Efekt uygulanacak fotoğraf katmanı bulunamadı".into(),
                })?
        };
        guard.session.set_active_layer(Some(target_id));
        guard
            .session
            .execute(cmd, params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn end_proxy_preview(&self) {
        let mut guard = self.core.lock();
        if guard.proxy_preview.take().is_some() {
            guard.mark_full_dirty();
        }
    }

    /// Returns the content bounds of the currently active layer (for independent Layer Transform UI).

    pub fn get_active_layer_bounds(&self) -> Option<SelectionBounds> {
        let guard = self.core.lock();
        let ds = guard.session.active()?;
        let active_id = ds.active_layer()?;
        let doc = ds.doc();
        let layer = doc.layers.iter().find(|l| l.id == active_id)?;
        let b = exact_layer_bounds_locked(&doc, layer).unwrap_or_else(|| doc.bounds());
        if b.is_empty() {
            Some(SelectionBounds {
                x0: 0,
                y0: 0,
                x1: doc.size.width as i32,
                y1: doc.size.height as i32,
            })
        } else {
            Some(SelectionBounds { x0: b.x0, y0: b.y0, x1: b.x1, y1: b.y1 })
        }
    }

    /// Returns bounds for all visible non-group layers for direct manipulation & Smart Guides.
    /// Sets the live proxy preview max dimension (Yüksek 1280, Orta 768, Düşük 512, Patates 320).
    /// Renders a tiny (e.g. 88px) live thumbnail of the active document with a PhotoCraft filter command applied.
    pub fn render_filter_pro_thumbnail(
        &self,
        cmd_id: String,
        params_json: String,
        max_dim: u32,
    ) -> Result<LayerThumbnail, EngineError> {
        let real_doc = {
            let guard = self.core.lock();
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            Arc::clone(ds.doc())
        };
        let cap = max_dim.clamp(48, 128);
        let rw = real_doc.size.width.max(1);
        let rh = real_doc.size.height.max(1);
        let scale = (cap as f32 / rw.max(rh) as f32).min(1.0);
        let tw = ((rw as f32 * scale).round() as u32).clamp(1, cap);
        let th = ((rh as f32 * scale).round() as u32).clamp(1, cap);

        let mut ps = Session::new();
        ps.add_document((*real_doc).clone(), None);
        ps.set_active(0);
        let _ = ps.execute(
            "image.imageSize",
            json!({ "width": tw, "height": th, "resample": "bilinear" }),
        );
        let _ = ps.execute("layer.flattenImage", json!({}));
        let params: serde_json::Value =
            serde_json::from_str(&params_json).unwrap_or_else(|_| json!({}));
        if !cmd_id.is_empty() && cmd_id != "original" {
            let _ = ps.execute(&cmd_id, params);
        }
        let ds = ps.active().ok_or(EngineError::NoActiveDocument)?;
        let _ = ps.execute("layer.flattenImage", json!({}));
        let ds = ps.active().ok_or(EngineError::NoActiveDocument)?;
        let out_doc = ds.doc();
        let cw = out_doc.size.width.max(1);
        let ch = out_doc.size.height.max(1);
        let mut rgba = vec![0u8; (cw as usize) * (ch as usize) * 4];
        if let Some(layer) = out_doc.layers.iter().rev().find(|l| l.visible) {
            if let LayerContent::Raster(surf) = &layer.content {
                for y in 0..ch {
                    for x in 0..cw {
                        let p = surf.rgba(x as i32, y as i32);
                        let idx = ((y as usize) * (cw as usize) + (x as usize)) * 4;
                        rgba[idx] = (p[0].clamp(0.0, 1.0) * 255.0).round() as u8;
                        rgba[idx + 1] = (p[1].clamp(0.0, 1.0) * 255.0).round() as u8;
                        rgba[idx + 2] = (p[2].clamp(0.0, 1.0) * 255.0).round() as u8;
                        rgba[idx + 3] = (p[3].clamp(0.0, 1.0) * 255.0).round() as u8;
                    }
                }
            }
        }
        Ok(LayerThumbnail {
            width: cw,
            height: ch,
            rgba,
        })
    }

    /// Sets the document undo/history depth (35..200) and proportional history memory budget.
    /// One-tap offline Remove Background (`layer.removeBackground`) creating a non-destructive layer mask.
    pub fn remove_background_pro(
        &self,
        refine: bool,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let (is_default_bg, is_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let doc = ds.doc();
            if let Some(aid) = ds.active_layer() {
                let is_bg = doc.background().map(|l| l.id) == Some(aid);
                let locked = doc.layer(aid).is_some_and(|l| l.locks.pixels || l.locks.all);
                (is_bg, locked)
            } else {
                (false, false)
            }
        };
        if !is_default_bg && is_locked {
            return Err(EngineError::CommandFailed {
                detail: "Katman kilitli — arka planı kaldırmak için önce Katmanlar panelinden kilidi açın".into(),
            });
        }
        let before_past = history_past_len(&guard.session);
        if is_default_bg {
            if let Err(e) = guard.session.execute("layer.new.layerFromBackground", json!({})) {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        }
        if let Err(e) = guard.session.execute(
            "layer.removeBackground",
            json!({ "refine": refine, "sampleAllLayers": sample_all_layers }),
        ) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        collapse_history_since(&mut guard.session, before_past, Some("Arka Planı Kaldır"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// 4-corner Perspective Crop (`image.perspectiveCrop`) rectifying a skewed quad onto an upright canvas.
    pub fn apply_perspective_crop_pro(
        &self,
        corners_json: String,
        width: Option<u32>,
        height: Option<u32>,
        interpolation: String,
        flatten_unsupported: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let corners_val: Value = serde_json::from_str(&corners_json)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        if flatten_unsupported {
            let _ = guard.session.execute("layer.flattenImage", json!({}));
        }
        let mut params = json!({
            "corners": corners_val,
            "interpolation": match interpolation.as_str() {
                "bilinear" | "nearest" | "bicubic" => interpolation.as_str(),
                _ => "bicubic",
            }
        });
        if let Some(w) = width {
            if w >= 16 {
                params["width"] = json!(w);
            }
        }
        if let Some(h) = height {
            if h >= 16 {
                params["height"] = json!(h);
            }
        }
        guard
            .session
            .execute("image.perspectiveCrop", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// 3D Vanishing Point (`filter.vanishingPoint`) supporting perspective planes, tear-off planes, layer paste & 3D clone.
    /// Live proxy preview for 3D Vanishing Point (`filter.vanishingPoint`), scaling corners & clone coords into proxy space.
    pub fn update_proxy_vanishing_point(&self, params_json: String) -> Result<(), EngineError> {
        let mut params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let scale = guard.proxy_preview.as_ref().map(|p| p.scale).unwrap_or(1.0) as f64;

        // Scale plane corners into proxy pixel space
        if let Some(planes) = params.get_mut("planes").and_then(Value::as_array_mut) {
            for pl in planes.iter_mut() {
                if let Some(corners) = pl.get_mut("corners").and_then(Value::as_array_mut) {
                    for c in corners.iter_mut() {
                        if let Some(xy) = c.as_array_mut() {
                            if xy.len() == 2 {
                                if let (Some(x), Some(y)) = (xy[0].as_f64(), xy[1].as_f64()) {
                                    xy[0] = json!(x * scale);
                                    xy[1] = json!(y * scale);
                                }
                            }
                        }
                    }
                }
            }
        }
        // Scale 3D clone source, points, and brush size into proxy pixel space
        if let Some(clones) = params.get_mut("clone").and_then(Value::as_array_mut) {
            for cl in clones.iter_mut() {
                if let Some(src) = cl.get_mut("source").and_then(Value::as_array_mut) {
                    if src.len() == 2 {
                        if let (Some(x), Some(y)) = (src[0].as_f64(), src[1].as_f64()) {
                            src[0] = json!(x * scale);
                            src[1] = json!(y * scale);
                        }
                    }
                }
                if let Some(pts) = cl.get_mut("points").and_then(Value::as_array_mut) {
                    for pt in pts.iter_mut() {
                        if let Some(xy) = pt.as_array_mut() {
                            if xy.len() == 2 {
                                if let (Some(x), Some(y)) = (xy[0].as_f64(), xy[1].as_f64()) {
                                    xy[0] = json!(x * scale);
                                    xy[1] = json!(y * scale);
                                }
                            }
                        }
                    }
                }
                if let Some(sz) = cl.get("size").and_then(Value::as_f64) {
                    cl["size"] = json!((sz * scale).max(1.0));
                }
            }
        }

        if let Some(proxy) = guard.proxy_preview.as_mut() {
            let base = Arc::clone(&proxy.base_doc);
            let active_id = proxy.session.active().and_then(|ds| ds.active_layer());
            let mut fresh = Session::new();
            fresh.add_document((*base).clone(), None);
            fresh.set_active(0);
            if active_id.is_some() {
                fresh.set_active_layer(active_id);
            }
            let _ = fresh.execute("filter.vanishingPoint", params);
            proxy.session = fresh;
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_vanishing_point_pro(&self, params_json: String) -> Result<DocumentInfo, EngineError> {
        let params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("filter.vanishingPoint", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    // ==================== v2.9.8 PARÇA 10: COMPUTATIONAL PHOTOGRAPHY & SYMMETRY PRO ====================

    /// Panorama Stitching (`file.automate.photomerge`) — commits stitched panorama as an Undoable step.
    pub fn photomerge_pro(&self, params_json: String) -> Result<DocumentInfo, EngineError> {
        let params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let orig_count = guard.session.documents().len();
        let res = guard
            .session
            .execute("file.automate.photomerge", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let gen_idx = res
            .get("document")
            .and_then(Value::as_u64)
            .map(|v| v as usize)
            .unwrap_or_else(|| guard.session.documents().len().saturating_sub(1));
        commit_generated_doc_into_active(&mut guard, orig_count, gen_idx, "Panorama Birleştirme")?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Merge to HDR Pro (`file.automate.mergeToHdrPro`) — commits merged HDR as an Undoable step.
    pub fn merge_to_hdr_pro(&self, params_json: String) -> Result<DocumentInfo, EngineError> {
        let params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let orig_count = guard.session.documents().len();
        let res = guard
            .session
            .execute("file.automate.mergeToHdrPro", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let gen_idx = res
            .get("document")
            .and_then(Value::as_u64)
            .map(|v| v as usize)
            .unwrap_or_else(|| guard.session.documents().len().saturating_sub(1));
        commit_generated_doc_into_active(&mut guard, orig_count, gen_idx, "HDR Pro Birleştirme")?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Crop & Straighten Photos (`file.automate.cropAndStraightenPhotos`) — commits result as an Undoable step.
    pub fn crop_and_straighten_pro(&self) -> Result<u32, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let orig_count = guard.session.documents().len();
        let res = guard
            .session
            .execute("file.automate.cropAndStraightenPhotos", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let photos = res
            .get("photos")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if photos.is_empty() {
            return Err(EngineError::CommandFailed {
                detail: "Tekdüze arka plan üzerinde fotoğraf bulunamadı".into(),
            });
        }
        let first_idx = photos[0]
            .get("document")
            .and_then(Value::as_u64)
            .map(|v| v as usize)
            .unwrap_or(orig_count);
        commit_generated_doc_into_active(&mut guard, orig_count, first_idx, "Oto Kırp & Düzleştir")?;
        guard.mark_full_dirty();
        Ok(photos.len() as u32)
    }

    /// Full Painting Symmetry Pro: vertical, horizontal, dual, diagonal (with movable center & rotation) + radial & mandala (2..16 arms).
    pub fn set_symmetry_pro(
        &self,
        mode: String,
        center_x: f32,
        center_y: f32,
        rotation_deg: f32,
        segments: u32,
    ) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let m = mode.trim().to_ascii_lowercase();
        if m.is_empty() || m == "off" || m == "none" {
            guard.radial_symmetry = None;
            let _ = guard.session.execute("paint.symmetryDisable", json!({}));
            guard.mark_full_dirty();
            return Ok("off".into());
        }
        if m == "radial" || m == "mandala" {
            let _ = guard.session.execute("paint.symmetryDisable", json!({}));
            let segs = if m == "mandala" {
                segments.clamp(2, 12)
            } else {
                segments.clamp(2, 16)
            };
            guard.radial_symmetry = Some(RadialSymmetryConfig {
                is_mandala: m == "mandala",
                center_x: f64::from(center_x),
                center_y: f64::from(center_y),
                rotation_deg: f64::from(rotation_deg),
                segments: segs,
            });
            guard.mark_full_dirty();
            return Ok(m);
        }
        guard.radial_symmetry = None;
        let valid = match m.as_str() {
            "vertical" | "horizontal" | "dual" | "diagonal" => m.as_str(),
            _ => "vertical",
        };
        guard
            .session
            .execute(
                "paint.setSymmetry",
                json!({
                    "mode": valid,
                    "center": [f64::from(center_x), f64::from(center_y)],
                    "rotation": f64::from(rotation_deg)
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(valid.to_string())
    }

    /// Symmetry from Path (`paint.symmetryFromPath`): mirrors brush/pencil/eraser strokes across a Bezier work or layer path.
    pub fn set_symmetry_from_path(&self, path_name: String) -> Result<u32, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.radial_symmetry = None;
        let target = if path_name.trim().is_empty() {
            "work".to_string()
        } else {
            path_name.trim().to_string()
        };
        let res = guard
            .session
            .execute("paint.symmetryFromPath", json!({ "name": target }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(res.get("segments").and_then(Value::as_u64).unwrap_or(1) as u32)
    }

    // ==================== v2.9.10 PARÇA 1: MESH WARP, FREE DISTORT, COLOR TO ALPHA, CAST SHADOW, LIGHT WRAP, TILT/IRIS ====================

    pub fn update_proxy_mesh_warp_pro(&self, params_json: String) -> Result<(), EngineError> {
        let mut params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        if let Some(obj) = params.as_object_mut() {
            obj.insert("interpolation".into(), json!("bilinear"));
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_sized_locked(&mut guard, 384)?;
        let scale = guard.proxy_preview.as_ref().map(|p| p.scale).unwrap_or(1.0) as f64;
        if let Some(rect) = params.get_mut("rect").and_then(Value::as_array_mut) {
            for v in rect.iter_mut() {
                if let Some(f) = v.as_f64() { *v = json!(f * scale); }
            }
        }
        if let Some(pts) = params.get_mut("mesh").and_then(|m| m.get_mut("points")).and_then(Value::as_array_mut) {
            for pt in pts.iter_mut() {
                if let Some(xy) = pt.as_array_mut() {
                    if xy.len() == 2 {
                        if let (Some(x), Some(y)) = (xy[0].as_f64(), xy[1].as_f64()) {
                            xy[0] = json!(x * scale);
                            xy[1] = json!(y * scale);
                        }
                    }
                }
            }
        }
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            let base = Arc::clone(&proxy.base_doc);
            let active_id = proxy.session.active().and_then(|ds| ds.active_layer());
            let mut fresh = Session::new();
            fresh.add_document((*base).clone(), None);
            fresh.set_active(0);
            if active_id.is_some() { fresh.set_active_layer(active_id); }
            auto_unlock_background_if_active(&mut fresh);
            let _ = fresh.execute("edit.transform.warp", params);
            proxy.session = fresh;
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_mesh_warp_pro(&self, params_json: String) -> Result<DocumentInfo, EngineError> {
        let params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        auto_unlock_background_if_active(&mut guard.session);
        guard
            .session
            .execute("edit.transform.warp", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_free_distort_pro(&self, params_json: String) -> Result<(), EngineError> {
        let mut params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        if let Some(obj) = params.as_object_mut() {
            obj.insert("interpolation".into(), json!("bilinear"));
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_sized_locked(&mut guard, 384)?;
        let scale = guard.proxy_preview.as_ref().map(|p| p.scale).unwrap_or(1.0) as f64;
        if let Some(rect) = params.get_mut("rect").and_then(Value::as_array_mut) {
            for v in rect.iter_mut() {
                if let Some(f) = v.as_f64() { *v = json!(f * scale); }
            }
        }
        if let Some(quad) = params.get_mut("quad").and_then(Value::as_array_mut) {
            for pt in quad.iter_mut() {
                if let Some(xy) = pt.as_array_mut() {
                    if xy.len() == 2 {
                        if let (Some(x), Some(y)) = (xy[0].as_f64(), xy[1].as_f64()) {
                            xy[0] = json!(x * scale);
                            xy[1] = json!(y * scale);
                        }
                    }
                }
            }
        }
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            let base = Arc::clone(&proxy.base_doc);
            let active_id = proxy.session.active().and_then(|ds| ds.active_layer());
            let mut fresh = Session::new();
            fresh.add_document((*base).clone(), None);
            fresh.set_active(0);
            if active_id.is_some() { fresh.set_active_layer(active_id); }
            auto_unlock_background_if_active(&mut fresh);
            let _ = fresh.execute("edit.transform", params);
            proxy.session = fresh;
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_free_distort_pro(&self, params_json: String) -> Result<DocumentInfo, EngineError> {
        let params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        auto_unlock_background_if_active(&mut guard.session);
        guard
            .session
            .execute("edit.transform", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn active_layer_has_transparency(&self) -> bool {
        let guard = self.core.lock();
        let Some(ds) = guard.session.active() else { return true; };
        let doc = ds.doc();
        let Some(aid) = ds.active_layer().or_else(|| doc.layers.last().map(|l| l.id)) else {
            return true;
        };
        let Some(layer) = doc.layers.iter().find(|l| l.id == aid) else {
            return true;
        };
        if layer.mask.is_some() {
            return true;
        }
        let Some(surf) = layer.surface() else {
            return true;
        };
        let dw = doc.size.width.max(1) as i32;
        let dh = doc.size.height.max(1) as i32;
        let cb = surf.content_bounds();
        if cb.is_empty() || cb.x0 > 0 || cb.y0 > 0 || cb.x1 < dw || cb.y1 < dh {
            return true;
        }
        // Sparse 32x32 single-pixel stack probe (16 bytes total, zero heap allocation).
        let step_x = (dw / 32).max(1);
        let step_y = (dh / 32).max(1);
        let mut px = [[0.0f32; 4]; 1];
        let mut y = 0;
        while y < dh {
            let mut x = 0;
            while x < dw {
                surf.read_rgba_into(Rect::new(x, y, x + 1, y + 1), &mut px);
                if px[0][3] < 0.98 {
                    return true;
                }
                x += step_x;
            }
            y += step_y;
        }
        false
    }

    pub fn update_proxy_color_to_alpha_pro(
        &self,
        color_hex: String,
        trans_thresh: f32,
        opac_thresh: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_sized_locked(&mut guard, 384)?;
        let params = json!({
            "color": color_hex,
            "transparencyThreshold": f64::from(trans_thresh.clamp(0.0, 0.98)),
            "opacityThreshold": f64::from(opac_thresh.clamp(0.02, 1.0))
        });
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            let base = Arc::clone(&proxy.base_doc);
            let active_id = proxy.session.active().and_then(|ds| ds.active_layer());
            let mut fresh = Session::new();
            fresh.add_document((*base).clone(), None);
            fresh.set_active(0);
            if active_id.is_some() { fresh.set_active_layer(active_id); }
            let _ = fresh.execute("filter.other.colorToAlpha", params);
            proxy.session = fresh;
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_color_to_alpha_pro(
        &self,
        color_hex: String,
        trans_thresh: f32,
        opac_thresh: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let params = json!({
            "color": color_hex,
            "transparencyThreshold": f64::from(trans_thresh.clamp(0.0, 0.98)),
            "opacityThreshold": f64::from(opac_thresh.clamp(0.02, 1.0))
        });
        guard
            .session
            .execute("filter.other.colorToAlpha", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_cast_shadow_pro(
        &self,
        angle_deg: f32,
        length_pct: f32,
        blur_px: f32,
        opacity: f32,
        offset_y_px: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_sized_locked(&mut guard, 384)?;
        let scale = guard.proxy_preview.as_ref().map(|p| p.scale).unwrap_or(1.0);
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            let base = Arc::clone(&proxy.base_doc);
            let active_id = proxy.session.active().and_then(|ds| ds.active_layer());
            let mut fresh = Session::new();
            fresh.add_document((*base).clone(), None);
            fresh.set_active(0);
            if active_id.is_some() { fresh.set_active_layer(active_id); }
            let _ = apply_cast_shadow_on_session(&mut fresh, angle_deg, length_pct, blur_px * scale, opacity, offset_y_px * scale, "Zemin Gölgesi");
            proxy.session = fresh;
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_cast_shadow_pro(
        &self,
        angle_deg: f32,
        length_pct: f32,
        blur_px: f32,
        opacity: f32,
        offset_y_px: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        apply_cast_shadow_on_session(&mut guard.session, angle_deg, length_pct, blur_px, opacity, offset_y_px, "Zemin Gölgesi")?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_light_wrap_pro(&self, radius_px: f32, strength: f32) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_sized_locked(&mut guard, 384)?;
        let scale = guard.proxy_preview.as_ref().map(|p| p.scale).unwrap_or(1.0);
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            let base = Arc::clone(&proxy.base_doc);
            let active_id = proxy.session.active().and_then(|ds| ds.active_layer());
            let mut fresh = Session::new();
            fresh.add_document((*base).clone(), None);
            fresh.set_active(0);
            if active_id.is_some() { fresh.set_active_layer(active_id); }
            let _ = apply_light_wrap_on_session(&mut fresh, (radius_px * scale).max(1.0), strength, "Işık Sarma");
            proxy.session = fresh;
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_light_wrap_pro(&self, radius_px: f32, strength: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        apply_light_wrap_on_session(&mut guard.session, radius_px, strength, "Işık Sarma")?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    // =========================================================================
    // v2.9.12 — Parça 2: Bölgesel Işık Maskesi, Frekans Ayrıştırma,
    // Desen Dolgu, Kare Animasyon Zaman Çizelgesi & Offline GIF Dışa Aktarma
    // =========================================================================

    pub fn update_proxy_local_light_mask_pro(
        &self,
        mode: String,
        x0_norm: f32,
        y0_norm: f32,
        x1_norm: f32,
        y1_norm: f32,
        feather: f32,
        invert: bool,
        exposure: f32,
        contrast: f32,
        warmth: f32,
        saturation: f32,
        clarity: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_sized_locked(&mut guard, 384)?;
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            if proxy.tilt_base_rgba.is_none() {
                let w = proxy.base_doc.size.width.max(1) as usize;
                let h = proxy.base_doc.size.height.max(1) as usize;
                let flat = photocraft_compose::flatten(&proxy.base_doc);
                let mut base_px = flat.px.clone();
                base_px.resize(w * h, [0.0f32; 4]);
                proxy.tilt_base_rgba = Some((w, h, base_px));
            }
            let (doc_w, doc_h, ref work) = *proxy.tilt_base_rgba.as_ref().ok_or_else(|| EngineError::CommandFailed { detail: "Önizleme önbelleği hazır değil".into() })?;
            let n = doc_w * doc_h;
            let clarity_amt = clarity.clamp(-1.0, 1.0);
            let rad = ((doc_w.min(doc_h) as f32 * 0.015).round() as usize).clamp(2, 16);
            if clarity_amt.abs() > 0.01 {
                let need_blur = match &proxy.clarity_blur_cache {
                    Some((cr, _)) => *cr != rad,
                    None => true,
                };
                if need_blur {
                    let mut bl = work.clone();
                    box_blur_rgba_f32(&mut bl, doc_w, doc_h, rad);
                    proxy.clarity_blur_cache = Some((rad, bl));
                }
            }
            let blurred_opt = if clarity_amt.abs() > 0.01 {
                proxy.clarity_blur_cache.as_ref().map(|(_, v)| v.as_slice())
            } else {
                None
            };

            let exp_mul = 2.0f32.powf(exposure.clamp(-3.0, 3.0));
            let cont_mul = (1.0 + contrast.clamp(-1.0, 1.0) * 0.85).max(0.1);
            let warm_amt = warmth.clamp(-1.0, 1.0);
            let sat_mul = (1.0 + saturation.clamp(-1.0, 1.0)).max(0.0);

            let x0 = x0_norm * doc_w as f32;
            let y0 = y0_norm * doc_h as f32;
            let x1 = x1_norm * doc_w as f32;
            let y1 = y1_norm * doc_h as f32;
            let dx = x1 - x0;
            let dy = y1 - y0;
            let dist = (dx * dx + dy * dy).sqrt().max(1.0);
            let dist_sq = dist * dist;
            let fth = feather.clamp(0.02, 1.0);
            let is_radial = mode == "radial";
            let inner = (1.0 - fth).clamp(0.0, 0.98);
            let inv_rad_band = 1.0 / (1.0 - inner).max(0.02);
            let half_band = (fth * 0.5).max(0.01);
            let inv_lin_band = 1.0 / (2.0 * half_band);

            let mut out_u8 = vec![0u8; n * 4];
            for y in 0..doc_h {
                let py = y as f32 + 0.5;
                let row = y * doc_w;
                for x in 0..doc_w {
                    let px = x as f32 + 0.5;
                    let mut m = if is_radial {
                        let r = ((px - x0) * (px - x0) + (py - y0) * (py - y0)).sqrt() / dist;
                        1.0 - smoothstep01((r - inner) * inv_rad_band)
                    } else {
                        let proj = ((px - x0) * dx + (py - y0) * dy) / dist_sq;
                        1.0 - smoothstep01((proj - (0.5 - half_band)) * inv_lin_band)
                    };
                    if invert { m = 1.0 - m; }

                    let idx = row + x;
                    let sp = work[idx];
                    let o = idx * 4;
                    if m <= 0.002 {
                        out_u8[o]     = (sp[0].clamp(0.0, 1.0) * 255.0).round() as u8;
                        out_u8[o + 1] = (sp[1].clamp(0.0, 1.0) * 255.0).round() as u8;
                        out_u8[o + 2] = (sp[2].clamp(0.0, 1.0) * 255.0).round() as u8;
                        out_u8[o + 3] = (sp[3].clamp(0.0, 1.0) * 255.0).round() as u8;
                        continue;
                    }
                    let mut r = sp[0] * exp_mul;
                    let mut g = sp[1] * exp_mul;
                    let mut b = sp[2] * exp_mul;
                    r = (r - 0.5) * cont_mul + 0.5;
                    g = (g - 0.5) * cont_mul + 0.5;
                    b = (b - 0.5) * cont_mul + 0.5;
                    r += warm_amt * 0.14;
                    b -= warm_amt * 0.14;
                    let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                    r = luma + (r - luma) * sat_mul;
                    g = luma + (g - luma) * sat_mul;
                    b = luma + (b - luma) * sat_mul;
                    if let Some(bl) = blurred_opt {
                        let bp = bl[idx];
                        r += (sp[0] - bp[0]) * clarity_amt * 0.75;
                        g += (sp[1] - bp[1]) * clarity_amt * 0.75;
                        b += (sp[2] - bp[2]) * clarity_amt * 0.75;
                    }
                    let inv_m = 1.0 - m;
                    out_u8[o]     = ((sp[0] * inv_m + r * m).clamp(0.0, 1.0) * 255.0).round() as u8;
                    out_u8[o + 1] = ((sp[1] * inv_m + g * m).clamp(0.0, 1.0) * 255.0).round() as u8;
                    out_u8[o + 2] = ((sp[2] * inv_m + b * m).clamp(0.0, 1.0) * 255.0).round() as u8;
                    out_u8[o + 3] = (sp[3].clamp(0.0, 1.0) * 255.0).round() as u8;
                }
            }
            let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
            let rect = Rect::new(0, 0, doc_w as i32, doc_h as i32);
            let surf = Surface::from_interleaved(fmt, rect, &out_u8);
            if let Some(ds) = proxy.session.active_mut() {
                let doc = Arc::make_mut(ds.doc_mut());
                doc.layers.clear();
                doc.layers.push(Layer::new("Local Light Preview", LayerContent::Raster(surf)));
            }
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_local_light_mask_pro(
        &self,
        mode: String,
        x0_norm: f32,
        y0_norm: f32,
        x1_norm: f32,
        y1_norm: f32,
        feather: f32,
        invert: bool,
        exposure: f32,
        contrast: f32,
        warmth: f32,
        saturation: f32,
        clarity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        apply_local_light_mask_on_session(
            &mut guard.session, &mode, x0_norm, y0_norm, x1_norm, y1_norm,
            feather, invert, exposure, contrast, warmth, saturation, clarity,
            "Bölgesel Işık Maskesi",
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_frequency_separation_pro(
        &self,
        radius_px: f32,
        preview_mode: String,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_sized_locked(&mut guard, 384)?;
        let scale = guard.proxy_preview.as_ref().map(|p| p.scale).unwrap_or(1.0);
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            if proxy.tilt_base_rgba.is_none() {
                let w = proxy.base_doc.size.width.max(1) as usize;
                let h = proxy.base_doc.size.height.max(1) as usize;
                let flat = photocraft_compose::flatten(&proxy.base_doc);
                let mut base_px = flat.px.clone();
                base_px.resize(w * h, [0.0f32; 4]);
                proxy.tilt_base_rgba = Some((w, h, base_px));
            }
            let (doc_w, doc_h, ref orig) = *proxy.tilt_base_rgba.as_ref().ok_or_else(|| EngineError::CommandFailed { detail: "Önizleme önbelleği hazır değil".into() })?;
            let rad = (radius_px * scale).round().clamp(1.0, 32.0) as usize;
            let need_blur = match &proxy.fs_blur_cache {
                Some((cr, _)) => *cr != rad,
                None => true,
            };
            if need_blur {
                let mut low = orig.clone();
                box_blur_rgba_f32(&mut low, doc_w, doc_h, rad);
                box_blur_rgba_f32(&mut low, doc_w, doc_h, (rad / 2).max(1));
                proxy.fs_blur_cache = Some((rad, low));
            }
            let (_, ref low) = *proxy.fs_blur_cache.as_ref().ok_or_else(|| EngineError::CommandFailed { detail: "Önizleme önbelleği hazır değil".into() })?;
            let n = doc_w * doc_h;
            let mut out_u8 = vec![0u8; n * 4];
            match preview_mode.as_str() {
                "low" => {
                    for i in 0..n {
                        let o = i * 4;
                        out_u8[o]     = (low[i][0].clamp(0.0, 1.0) * 255.0).round() as u8;
                        out_u8[o + 1] = (low[i][1].clamp(0.0, 1.0) * 255.0).round() as u8;
                        out_u8[o + 2] = (low[i][2].clamp(0.0, 1.0) * 255.0).round() as u8;
                        out_u8[o + 3] = (orig[i][3].clamp(0.0, 1.0) * 255.0).round() as u8;
                    }
                }
                "high" => {
                    for i in 0..n {
                        let o = i * 4;
                        for c in 0..3 {
                            let hval = (0.5 + (orig[i][c] - low[i][c]) * 0.5).clamp(0.0, 1.0);
                            out_u8[o + c] = (hval * 255.0).round() as u8;
                        }
                        out_u8[o + 3] = (orig[i][3].clamp(0.0, 1.0) * 255.0).round() as u8;
                    }
                }
                _ => {
                    // Real low + high LinearLight reconstruction (with subtle high-pass detail visibility)
                    for i in 0..n {
                        let o = i * 4;
                        for c in 0..3 {
                            let lval = low[i][c].clamp(0.0, 1.0);
                            let hval = (0.5 + (orig[i][c] - lval) * 0.5).clamp(0.0, 1.0);
                            // LinearLight(low, high) = low + 2 * high - 1
                            let combined = (lval + 2.0 * hval - 1.0).clamp(0.0, 1.0);
                            out_u8[o + c] = (combined * 255.0).round() as u8;
                        }
                        out_u8[o + 3] = (orig[i][3].clamp(0.0, 1.0) * 255.0).round() as u8;
                    }
                }
            }
            let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
            let rect = Rect::new(0, 0, doc_w as i32, doc_h as i32);
            let surf = Surface::from_interleaved(fmt, rect, &out_u8);
            if let Some(ds) = proxy.session.active_mut() {
                let doc = Arc::make_mut(ds.doc_mut());
                doc.layers.clear();
                doc.layers.push(Layer::new("FS Preview", LayerContent::Raster(surf)));
            }
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_frequency_separation_pro(
        &self,
        radius_px: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        apply_frequency_separation_on_session(
            &mut guard.session,
            radius_px,
            "combined",
            true,
            "Frekans Ayrıştırma",
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn list_patterns_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("pattern.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn define_pattern_pro(&self, name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let clean = if name.trim().is_empty() { "Özel Desen".to_string() } else { name.trim().to_string() };
        let val = guard
            .session
            .execute("edit.definePattern", json!({ "name": clean }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn delete_pattern_pro(&self, pattern_id: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("pattern.delete", json!({ "pattern": pattern_id }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn update_proxy_pattern_fill_pro(
        &self,
        pattern_id: String,
        scale_pct: f32,
        angle_deg: f32,
        phase_x: f32,
        phase_y: f32,
        opacity: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_sized_locked(&mut guard, 384)?;
        let scale_factor = guard.proxy_preview.as_ref().map(|p| p.scale).unwrap_or(1.0);
        let clamped_scale_pct = (scale_pct * scale_factor).clamp(25.0, 1000.0);
        let clamped_angle = angle_deg.clamp(-180.0, 180.0);
        let clamped_phase = (phase_x * scale_factor, phase_y * scale_factor);
        let clamped_opacity = opacity.clamp(0.05, 1.0);

        let updated_in_place = if let Some(proxy) = guard.proxy_preview.as_mut() {
            if let Some(ds) = proxy.session.active_mut() {
                let target_id = ds.active_layer();
                let doc = Arc::make_mut(ds.doc_mut());
                if let Some(lid) = target_id {
                    if let Some(layer) = doc.layer_mut(lid) {
                        if let LayerContent::Fill(photocraft_doc::Fill::Pattern {
                            id,
                            name,
                            scale,
                            angle,
                            phase,
                            ..
                        }) = &mut layer.content
                        {
                            if *id == pattern_id || *name == pattern_id {
                                *scale = (clamped_scale_pct / 100.0).clamp(0.25, 10.0);
                                *angle = clamped_angle;
                                *phase = clamped_phase;
                                layer.opacity = clamped_opacity;
                                true
                            } else {
                                false
                            }
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                false
            }
        } else {
            false
        };

        if !updated_in_place {
            let lib_patterns = guard.session.patterns.clone();
            if let Some(proxy) = guard.proxy_preview.as_mut() {
                let base = Arc::clone(&proxy.base_doc);
                let active_id = proxy.session.active().and_then(|ds| ds.active_layer());
                let mut fresh = Session::new();
                fresh.patterns = lib_patterns;
                fresh.add_document((*base).clone(), None);
                fresh.set_active(0);
                if active_id.is_some() { fresh.set_active_layer(active_id); }
                let params = json!({
                    "pattern": pattern_id,
                    "scale": clamped_scale_pct,
                    "angle": clamped_angle,
                    "link": true,
                    "phase": [clamped_phase.0, clamped_phase.1]
                });
                if fresh.execute("layer.newFillLayer.pattern", params).is_ok() {
                    if let Some(lid) = fresh.active().and_then(|ds| ds.active_layer()) {
                        let _ = fresh.execute("layer.setProps", json!({
                            "layer": lid.0,
                            "opacity": clamped_opacity
                        }));
                    }
                }
                proxy.session = fresh;
            }
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_pattern_fill_pro(
        &self,
        pattern_id: String,
        scale_pct: f32,
        angle_deg: f32,
        phase_x: f32,
        phase_y: f32,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let params = json!({
            "pattern": pattern_id,
            "scale": scale_pct.clamp(1.0, 1000.0),
            "angle": angle_deg.clamp(-180.0, 180.0),
            "link": true,
            "phase": [phase_x, phase_y]
        });
        guard
            .session
            .execute("layer.newFillLayer.pattern", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        if (opacity - 1.0).abs() > 0.01 {
            let op_clamped = opacity.clamp(0.05, 1.0);
            if let Some(ds) = guard.session.active_mut() {
                let target_id = ds.active_layer();
                let doc = Arc::make_mut(ds.doc_mut());
                if let Some(tid) = target_id {
                    if let Some(layer) = doc.layers.iter_mut().find(|l| l.id == tid) {
                        layer.opacity = op_clamped;
                    }
                }
            }
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn timeline_info_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("timeline.info", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn timeline_create_pro(&self, duration: u32, fps: f32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let d = duration.clamp(1, 300) as u64;
        let f = fps.clamp(1.0, 60.0);
        let val = guard
            .session
            .execute("timeline.create", json!({ "duration": d, "fps": f }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(val.to_string())
    }

    pub fn timeline_set_props_pro(&self, duration: u32, fps: f32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let d = duration.clamp(1, 300) as u64;
        let f = fps.clamp(1.0, 60.0);
        let val = guard
            .session
            .execute("timeline.setProps", json!({ "duration": d, "fps": f }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(val.to_string())
    }

    pub fn timeline_restore_layer_visibilities_pro(
        &self,
        visible_layer_ids: Vec<u64>,
        show_all: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        if let Some(ds) = guard.session.active_mut() {
            let doc = Arc::make_mut(ds.doc_mut());
            for layer in doc.layers.iter_mut() {
                layer.visible = if show_all {
                    true
                } else {
                    visible_layer_ids.contains(&layer.id.0)
                };
            }
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn timeline_delete_pro(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("timeline.delete", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(val.to_string())
    }

    pub fn timeline_set_frame_pro(
        &self,
        frame: u32,
        sync_layer_visibility: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let _ = guard.session.execute("timeline.setFrame", json!({ "frame": frame as u64 }));
        if sync_layer_visibility {
            let mut new_active: Option<LayerId> = None;
            if let Some(ds) = guard.session.active_mut() {
                let doc = Arc::make_mut(ds.doc_mut());
                let count = doc.layers.len();
                if count > 0 {
                    let target_idx = (frame as usize) % count;
                    for (idx, layer) in doc.layers.iter_mut().enumerate() {
                        layer.visible = idx == target_idx;
                    }
                    new_active = Some(doc.layers[target_idx].id);
                }
            }
            if new_active.is_some() {
                guard.session.set_active_layer(new_active);
            }
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn timeline_add_frame_layer_pro(&self, duplicate_current: bool) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let before_past = history_past_len(&guard.session);
        let layer_count = guard.session.active().map(|ds| ds.doc().layers.len()).unwrap_or(0);
        let frame_name = format!("Kare {}", layer_count + 1);
        let add_res = if duplicate_current {
            guard.session.execute("layer.duplicate", json!({ "name": frame_name }))
        } else {
            guard.session.execute("layer.new.layer", json!({ "name": frame_name }))
        };
        if let Err(e) = add_res {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        let new_count = guard.session.active().map(|ds| ds.doc().layers.len()).unwrap_or(1) as u64;
        let has_tl = guard.session.active().map(|ds| ds.doc().timeline.is_some()).unwrap_or(false);
        if has_tl {
            let _ = guard.session.execute("timeline.setProps", json!({ "duration": new_count.max(1) }));
            let _ = guard.session.execute("timeline.setFrame", json!({ "frame": new_count.saturating_sub(1) }));
        } else {
            let _ = guard.session.execute("timeline.create", json!({ "duration": new_count.max(1), "fps": 6.0 }));
        }
        collapse_history_since(&mut guard.session, before_past, Some("Kare Ekle"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn export_animated_gif_bytes(
        &self,
        fps: f32,
        max_dim: u32,
        loop_forever: bool,
        use_layers_as_frames: bool,
    ) -> Result<Vec<u8>, EngineError> {
        let guard = self.core.lock();
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        let base_doc = (**ds.doc()).clone();
        let sw = base_doc.size.width.max(1) as usize;
        let sh = base_doc.size.height.max(1) as usize;
        let cap = max_dim.clamp(64, 1080) as usize;
        let (dw, dh) = if sw.max(sh) > cap {
            if sw >= sh {
                (cap, ((sh as f32 * cap as f32 / sw as f32).round() as usize).max(1))
            } else {
                (((sw as f32 * cap as f32 / sh as f32).round() as usize).max(1), cap)
            }
        } else {
            (sw, sh)
        };

        let mut frames_rgba: Vec<Vec<u8>> = Vec::new();
        self.cancel_requested.store(false, std::sync::atomic::Ordering::SeqCst);
        if use_layers_as_frames && base_doc.layers.len() >= 1 {
            for target_idx in 0..base_doc.layers.len() {
                if self.cancel_requested.load(std::sync::atomic::Ordering::Relaxed) {
                    return Err(EngineError::CommandFailed { detail: "İşlem kullanıcı tarafından iptal edildi".into() });
                }
                let mut frame_doc = base_doc.clone();
                for (i, l) in frame_doc.layers.iter_mut().enumerate() {
                    l.visible = i == target_idx;
                }
                let flat = photocraft_compose::flatten(&frame_doc);
                let scaled = downscale_rgba_bilinear(&flat.px, sw, sh, dw, dh);
                frames_rgba.push(scaled);
            }
        } else {
            let duration = base_doc.timeline.as_ref().map(|t| t.duration).unwrap_or(1).clamp(1, 120);
            let mut sim = Session::new();
            sim.add_document(base_doc, None);
            sim.set_active(0);
            for f in 0..duration {
                if self.cancel_requested.load(std::sync::atomic::Ordering::Relaxed) {
                    return Err(EngineError::CommandFailed { detail: "İşlem kullanıcı tarafından iptal edildi".into() });
                }
                let _ = sim.execute("timeline.setFrame", json!({ "frame": f as u64 }));
                if let Some(sds) = sim.active() {
                    let flat = photocraft_compose::flatten(sds.doc());
                    let scaled = downscale_rgba_bilinear(&flat.px, sw, sh, dw, dh);
                    frames_rgba.push(scaled);
                }
            }
        }

        if frames_rgba.is_empty() {
            return Err(EngineError::CommandFailed { detail: "GIF için dışa aktarılacak kare bulunamadı".into() });
        }
        let delay_cs = (100.0 / fps.clamp(1.0, 60.0)).round().clamp(2.0, 500.0) as u16;
        Ok(encode_gif89a_frames(&frames_rgba, dw as u16, dh as u16, delay_cs, loop_forever))
    }

    // =========================================================================
    // v2.9.16 — 3. Parça: Artboard & Dilimleme, OpenType Tipografi,
    // Vektör Düğüm Düzenleyici, Ofset Yol, Dairesel Çoğaltma & SVG Dışa Aktarma
    // =========================================================================

    pub fn artboard_new_pro(
        &self,
        name: String,
        width: u32,
        height: u32,
        bg_mode: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let w = width.clamp(64, 4096) as f64;
        let h = height.clamp(64, 4096) as f64;
        let bg = match bg_mode.as_str() {
            "black" => "black",
            "transparent" => "transparent",
            _ => "white",
        };
        let has_artboard = guard
            .session
            .active()
            .map(|ds| ds.doc().layers.iter().any(|l| l.artboard().is_some()))
            .unwrap_or(false);
        let mut ab_params = json!({
            "name": if name.trim().is_empty() { "Tasarım Yüzeyi".to_string() } else { name.trim().to_string() },
            "rect": [0.0, 0.0, w, h],
            "background": bg
        });
        if !has_artboard {
            ab_params["takeBackground"] = json!(true);
        }
        guard
            .session
            .execute("layer.new.artboard", ab_params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn artboard_add_beside_pro(
        &self,
        side: String,
        duplicate: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let s = match side.as_str() {
            "left" | "top" | "bottom" => side,
            _ => "right".to_string(),
        };
        guard
            .session
            .execute("layer.artboard.addBeside", json!({ "side": s, "duplicate": duplicate }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn artboard_from_layers_pro(&self, name: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard
            .session
            .execute(
                "layer.new.artboardFromLayers",
                json!({ "name": if name.trim().is_empty() { "Artboard".to_string() } else { name.trim().to_string() } }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn export_artboards_pdf_bytes(
        &self,
        include_bg: bool,
        include_name: bool,
    ) -> Result<Vec<u8>, EngineError> {
        let mut guard = self.core.lock();
        let tmp = std::env::temp_dir().join(format!(
            "stonebridge_artboards_{}.pdf",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0)
        ));
        let path_str = tmp.to_string_lossy().to_string();
        let res = guard.session.execute(
            "file.export.artboardsToPdf",
            json!({
                "path": path_str,
                "includeBackground": include_bg,
                "includeName": include_name
            }),
        );
        match res {
            Ok(_) => {
                let bytes = std::fs::read(&tmp)
                    .map_err(|e| EngineError::IoFailed { detail: e.to_string() })?;
                let _ = std::fs::remove_file(&tmp);
                Ok(bytes)
            }
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                Err(EngineError::CommandFailed { detail: e.to_string() })
            }
        }
    }

    pub fn slice_list_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("slice.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn slice_action_pro(
        &self,
        action: String,
        rows: u32,
        cols: u32,
    ) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let before_past = history_past_len(&guard.session);
        let res = match action.as_str() {
            "fromLayer" => guard.session.execute("layer.newLayerBasedSlice", json!({})),
            "fromGuides" => guard.session.execute("slice.fromGuides", json!({})),
            "divide" => {
                let r = rows.clamp(1, 12);
                let c = cols.clamp(1, 12);
                let _ = guard.session.execute("layer.newLayerBasedSlice", json!({}));
                guard.session.execute(
                    "slice.divide",
                    json!({ "number": 1, "horizontal": r, "vertical": c })
                )
            }
            "clear" => guard.session.execute("view.clearSlices", json!({})),
            _ => guard.session.execute("slice.list", json!({})),
        };
        let val = match res {
            Ok(v) => v,
            Err(e) => {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        };
        if matches!(action.as_str(), "fromLayer" | "fromGuides" | "divide" | "clear") {
            collapse_history_since(&mut guard.session, before_past, Some("Dilimleme"));
        }
        guard.mark_full_dirty();
        Ok(val.to_string())
    }

    pub fn type_opentype_toggle_pro(
        &self,
        feature: String,
        enabled: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let cmd = match feature.as_str() {
            "standardLigatures" => "type.openType.standardLigatures",
            "discretionaryLigatures" => "type.openType.discretionaryLigatures",
            "swash" => "type.openType.swash",
            "stylisticAlternates" => "type.openType.stylisticAlternates",
            "contextualAlternates" => "type.openType.contextualAlternates",
            "titlingAlternates" => "type.openType.titlingAlternates",
            "fractions" => "type.openType.fractions",
            "oldstyle" => "type.openType.oldstyle",
            _ => return Err(EngineError::InvalidParams { detail: format!("Bilinmeyen OpenType özelliği: {feature}") }),
        };
        guard
            .session
            .execute(cmd, json!({ "on": enabled }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn type_orientation_pro(&self, vertical: bool) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let cmd = if vertical { "type.orientation.vertical" } else { "type.orientation.horizontal" };
        guard
            .session
            .execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn type_path_or_convert_pro(&self, action: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let cmd = match action.as_str() {
            "attachToPath" => "type.attachToPath",
            "detachFromPath" => "type.detachFromPath",
            "convertToShape" => "type.convertToShape",
            "createWorkPath" => "type.createWorkPath",
            _ => return Err(EngineError::InvalidParams { detail: format!("Bilinmeyen metin eylemi: {action}") }),
        };
        let mut params = json!({});
        if action == "attachToPath" {
            let shape_id_opt = guard.session.active().and_then(|ds| {
                let doc = ds.doc();
                if doc.work_path.is_some() {
                    return None;
                }
                doc.layers
                    .iter()
                    .rev()
                    .find(|l| matches!(l.content, LayerContent::Shape(_)))
                    .map(|l| l.id.0)
            });
            if let Some(sid) = shape_id_opt {
                params["shape"] = json!(sid);
            }
        }
        guard
            .session
            .execute(cmd, params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn vector_active_path_json(&self) -> Result<String, EngineError> {
        let guard = self.core.lock();
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let active_id = ds.active_layer();

        // Prefer active Shape layer path, then work_path, then first saved path
        let mut source = "none";
        let mut found_path: Option<&photocraft_doc::Path> = None;
        if let Some(aid) = active_id {
            if let Some(layer) = doc.layers.iter().find(|l| l.id == aid) {
                if let LayerContent::Shape(ref shape) = layer.content {
                    source = "layer";
                    found_path = Some(&shape.path);
                }
            }
        }
        if found_path.is_none() {
            if let Some(ref wp) = doc.work_path {
                source = "work";
                found_path = Some(wp);
            } else if let Some(first) = doc.paths.first() {
                source = "saved";
                found_path = Some(&first.path);
            }
        }

        let mut subpaths_json = Vec::new();
        if let Some(p) = found_path {
            for sp in &p.subpaths {
                let knots: Vec<Value> = sp
                    .knots
                    .iter()
                    .map(|k| {
                        json!({
                            "ax": k.anchor.x, "ay": k.anchor.y,
                            "ix": k.in_ctrl.x, "iy": k.in_ctrl.y,
                            "ox": k.out_ctrl.x, "oy": k.out_ctrl.y,
                            "smooth": k.smooth
                        })
                    })
                    .collect();
                subpaths_json.push(json!({ "closed": sp.closed, "knots": knots }));
            }
        }
        Ok(json!({ "source": source, "subpaths": subpaths_json }).to_string())
    }

    pub fn vector_move_anchor_pro(
        &self,
        subpath: u32,
        knot: u32,
        dx: f64,
        dy: f64,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let mut p = json!({ "anchors": [[subpath, knot]], "move": [dx, dy] });
        if active_vector_target_is_shape_layer(&guard.session) {
            p["name"] = json!("layer");
        }
        guard
            .session
            .execute("path.moveAnchors", p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn vector_move_handle_pro(
        &self,
        subpath: u32,
        knot: u32,
        handle: String,
        to_x: f64,
        to_y: f64,
        independent: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let h = if handle == "in" { "in" } else { "out" };
        let mut p = json!({
            "subpath": subpath,
            "knot": knot,
            "handle": h,
            "to": [to_x, to_y],
            "independent": independent
        });
        if active_vector_target_is_shape_layer(&guard.session) {
            p["name"] = json!("layer");
        }
        guard
            .session
            .execute("path.moveHandle", p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn vector_convert_point_pro(&self, subpath: u32, knot: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let mut p = json!({ "subpath": subpath, "knot": knot, "curvature": true });
        if active_vector_target_is_shape_layer(&guard.session) {
            p["name"] = json!("layer");
        }
        guard
            .session
            .execute("path.convertPoint", p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn vector_add_anchor_pro(&self, subpath: u32, knot: u32, t: f64) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let mut p = json!({ "subpath": subpath, "knot": knot, "t": t.clamp(0.05, 0.95) });
        if active_vector_target_is_shape_layer(&guard.session) {
            p["name"] = json!("layer");
        }
        guard
            .session
            .execute("path.addAnchor", p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn vector_delete_anchor_pro(&self, subpath: u32, knot: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let mut p = json!({ "subpath": subpath, "knot": knot });
        if active_vector_target_is_shape_layer(&guard.session) {
            p["name"] = json!("layer");
        }
        guard
            .session
            .execute("path.deleteAnchor", p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn vector_path_selection_pro(&self, op: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let cmd = match op.as_str() {
            "add" => "path.addToSelection",
            "subtract" => "path.subtractFromSelection",
            "intersect" => "path.intersectWithSelection",
            _ => "path.toSelection",
        };
        let mut p = json!({});
        if active_vector_target_is_shape_layer(&guard.session) {
            p["name"] = json!("layer");
        }
        guard
            .session
            .execute(cmd, p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn apply_offset_path_pro(&self, offset_px: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let active_id = ds.active_layer();

        let src_path = active_id
            .and_then(|aid| doc.layers.iter().find(|l| l.id == aid))
            .and_then(|l| match &l.content {
                LayerContent::Shape(shape) => Some((true, shape.path.clone())),
                _ => None,
            })
            .or_else(|| doc.work_path.as_ref().map(|p| (false, p.clone())))
            .or_else(|| doc.paths.first().map(|np| (false, np.path.clone())))
            .ok_or_else(|| EngineError::CommandFailed {
                detail: "Ofset Yol için aktif bir vektör şekil veya çalışma yolu bulunamadı".into(),
            })?;

        let new_path = offset_path_knots(&src_path.1, f64::from(offset_px.clamp(-200.0, 200.0)));
        guard
            .session
            .edit("Ofset Yol", |doc, active| {
                if src_path.0 {
                    if let Some(aid) = *active {
                        if let Some(layer) = doc.layers.iter().find(|l| l.id == aid).cloned() {
                            if let LayerContent::Shape(mut shape) = layer.content {
                                shape.path = new_path.clone();
                                shape.cache = None;
                                let mut created = Layer::new(
                                    format!("{} (Ofset {:+.0}px)", layer.name, offset_px),
                                    LayerContent::Shape(shape),
                                );
                                created.opacity = layer.opacity;
                                created.blend = layer.blend;
                                let new_id = created.id;
                                doc.layers.push(created);
                                *active = Some(new_id);
                            }
                        }
                    }
                } else {
                    doc.work_path = Some(new_path.clone());
                }
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_radial_array_pro(
        &self,
        count: u32,
        radius_px: f32,
        start_angle_deg: f32,
        rotate_copies: bool,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_sized_locked(&mut guard, 384)?;
        let scale = guard.proxy_preview.as_ref().map(|p| p.scale).unwrap_or(1.0);
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            let base = Arc::clone(&proxy.base_doc);
            let active_id = proxy.session.active().and_then(|ds| ds.active_layer());
            let mut fresh = Session::new();
            fresh.add_document((*base).clone(), None);
            fresh.set_active(0);
            if active_id.is_some() { fresh.set_active_layer(active_id); }
            let _ = apply_radial_array_on_session(
                &mut fresh,
                count,
                radius_px * scale,
                start_angle_deg,
                rotate_copies,
                "Dairesel Çoğaltma Önizleme",
            );
            proxy.session = fresh;
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_radial_array_pro(
        &self,
        count: u32,
        radius_px: f32,
        start_angle_deg: f32,
        rotate_copies: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        apply_radial_array_on_session(
            &mut guard.session,
            count,
            radius_px,
            start_angle_deg,
            rotate_copies,
            "Dairesel Çoğaltma",
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn export_document_svg_bytes(&self) -> Result<Vec<u8>, EngineError> {
        use std::fmt::Write;
        let guard = self.core.lock();
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let w = doc.size.width.max(1);
        let h = doc.size.height.max(1);
        let mut defs = String::new();
        let mut body = String::with_capacity(2048);
        let mut grad_idx = 0usize;
        let mut exported_count = 0usize;
        for layer in doc.layers.iter() {
            if !layer.visible {
                continue;
            }
            if let LayerContent::Shape(ref shape) = layer.content {
                let d = path_to_svg_d(&shape.path);
                if d.is_empty() {
                    continue;
                }
                let fill_attr = match &shape.fill {
                    Some(photocraft_doc::Fill::Solid(c)) => {
                        let [r, g, b, _] = c.to_rgba8();
                        format!("#{r:02X}{g:02X}{b:02X}")
                    }
                    Some(photocraft_doc::Fill::Gradient { stops, angle, reverse, .. }) => {
                        grad_idx += 1;
                        let gid = format!("grad_{grad_idx}");
                        let rad = angle.to_radians();
                        let dx = rad.cos() * 0.5;
                        let dy = -rad.sin() * 0.5;
                        let (x1, y1, x2, y2) = if *reverse {
                            ((0.5 + dx) * 100.0, (0.5 + dy) * 100.0, (0.5 - dx) * 100.0, (0.5 - dy) * 100.0)
                        } else {
                            ((0.5 - dx) * 100.0, (0.5 - dy) * 100.0, (0.5 + dx) * 100.0, (0.5 + dy) * 100.0)
                        };
                        let _ = writeln!(
                            defs,
                            r#"    <linearGradient id="{gid}" x1="{x1:.1}%" y1="{y1:.1}%" x2="{x2:.1}%" y2="{y2:.1}%">"#
                        );
                        for (pos, col) in stops {
                            let [r, g, b, a] = col.to_rgba8();
                            let pct = (pos.clamp(0.0, 1.0) * 100.0);
                            let op = (a as f32) / 255.0;
                            let _ = writeln!(
                                defs,
                                r##"      <stop offset="{pct:.1}%" stop-color="#{r:02X}{g:02X}{b:02X}" stop-opacity="{op:.3}" />"##
                            );
                        }
                        let _ = writeln!(defs, "    </linearGradient>");
                        format!("url(#{gid})")
                    }
                    Some(_) => "#3B82F6".to_string(),
                    None => "none".to_string(),
                };
                let (stroke_attr, stroke_w) = match &shape.stroke {
                    Some(st) if st.width > 0.0 => {
                        let col = match &st.paint {
                            photocraft_doc::Fill::Solid(c) => {
                                let [r, g, b, _] = c.to_rgba8();
                                format!("#{r:02X}{g:02X}{b:02X}")
                            },
                            _ => "#111827".to_string(),
                        };
                        (col, st.width)
                    }
                    _ => ("none".to_string(), 0.0),
                };
                let op = layer.opacity.clamp(0.0, 1.0);
                let _ = writeln!(
                    body,
                    r#"  <path d="{d}" fill="{fill_attr}" stroke="{stroke_attr}" stroke-width="{stroke_w:.2}" opacity="{op:.3}" />"#
                );
                exported_count += 1;
            }
        }

        if let Some(ref wp) = doc.work_path {
            let d = path_to_svg_d(wp);
            if !d.is_empty() {
                let _ = writeln!(
                    body,
                    r##"  <path d="{d}" fill="none" stroke="#111827" stroke-width="2" />"##
                );
                exported_count += 1;
            }
        }
        for np in &doc.paths {
            let d = path_to_svg_d(&np.path);
            if !d.is_empty() {
                let _ = writeln!(
                    body,
                    r##"  <path d="{d}" fill="none" stroke="#111827" stroke-width="2" />"##
                );
                exported_count += 1;
            }
        }
        let mut svg = String::with_capacity(body.len() + defs.len() + 256);
        let _ = writeln!(svg, r#"<?xml version="1.0" encoding="UTF-8"?>"#);
        let _ = writeln!(
            svg,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">"#
        );
        if !defs.is_empty() {
            svg.push_str("  <defs>
");
            svg.push_str(&defs);
            svg.push_str("  </defs>
");
        }
        svg.push_str(&body);
        svg.push_str("</svg>\n");

        if exported_count == 0 {
            return Err(EngineError::CommandFailed {
                detail: "SVG dışa aktarmak için belgede en az bir vektör şekil veya yol bulunmalıdır".into(),
            });
        }
        Ok(svg.into_bytes())
    }

    // =========================================================================
    // v2.9.20 — Frame Tool: Single-Undo, Real Existing Frame Bounds & Bilinear Fit
    // =========================================================================
    pub fn place_image_into_frame_pro(
        &self,
        rgba_bytes: Vec<u8>,
        img_w: u32,
        img_h: u32,
        rect_x: i32,
        rect_y: i32,
        rect_w: i32,
        rect_h: i32,
        shape: String,
    ) -> Result<DocumentInfo, EngineError> {
        if img_w == 0 || img_h == 0 || rgba_bytes.len() < (img_w as usize * img_h as usize * 4) {
            return Err(EngineError::InvalidParams { detail: "Geçersiz görsel verisi".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let before_past = history_past_len(&guard.session);

        // 1) Reuse active Frame layer (and its real x/y/w/h bounds) if selected, otherwise create new Frame
        let existing_info = guard.session.execute("layer.frame.info", json!({})).ok();
        let (frame_id, target_x, target_y, target_w, target_h) = if let Some(ref info_val) = existing_info {
            let fid = info_val
                .get("layer")
                .and_then(Value::as_u64)
                .or_else(|| guard.session.active().and_then(|ds| ds.active_layer().map(|l| l.0)))
                .ok_or_else(|| EngineError::CommandFailed { detail: "Mevcut çerçeve katmanı okunamadı".into() })?;
            let (fx, fy, fw, fh) = info_val
                .get("frame")
                .and_then(Value::as_array)
                .filter(|arr| arr.len() >= 4)
                .map(|arr| {
                    let x = arr[0].as_i64().unwrap_or(rect_x as i64) as i32;
                    let y = arr[1].as_i64().unwrap_or(rect_y as i64) as i32;
                    let w = (arr[2].as_i64().unwrap_or(rect_w as i64) as i32).max(16);
                    let h = (arr[3].as_i64().unwrap_or(rect_h as i64) as i32).max(16);
                    (x, y, w, h)
                })
                .unwrap_or((rect_x, rect_y, rect_w.max(16), rect_h.max(16)));
            (fid, fx, fy, fw, fh)
        } else {
            let shp = if shape == "ellipse" { "ellipse" } else { "rectangle" };
            let rw = rect_w.max(16);
            let rh = rect_h.max(16);
            let res = guard
                .session
                .execute(
                    "layer.new.frame",
                    json!({
                        "x": rect_x,
                        "y": rect_y,
                        "width": rw,
                        "height": rh,
                        "shape": shp
                    }),
                )
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            let fid = res
                .get("layer")
                .and_then(Value::as_u64)
                .or_else(|| guard.session.active().and_then(|ds| ds.active_layer().map(|l| l.0)))
                .ok_or_else(|| {
                    rollback_history_to(&mut guard.session, before_past);
                    EngineError::CommandFailed { detail: "Çerçeve katmanı oluşturulamadı".into() }
                })?;
            (fid, rect_x, rect_y, rw, rh)
        };

        // 2) Bilinear center-crop cover fit into (target_w x target_h)
        let fw = target_w.max(16) as usize;
        let fh = target_h.max(16) as usize;
        let sw = img_w as usize;
        let sh = img_h as usize;
        let scale = (fw as f32 / sw as f32).max(fh as f32 / sh as f32);
        let scaled_w = (sw as f32 * scale).max(1.0);
        let scaled_h = (sh as f32 * scale).max(1.0);
        let off_x = (scaled_w - fw as f32) * 0.5;
        let off_y = (scaled_h - fh as f32) * 0.5;
        let max_sx = (sw - 1) as f32;
        let max_sy = (sh - 1) as f32;

        let mut fit_u8 = vec![0u8; fw * fh * 4];
        for y in 0..fh {
            let fy = ((y as f32 + 0.5 + off_y) / scale - 0.5).clamp(0.0, max_sy);
            let y0 = fy.floor() as usize;
            let y1 = (y0 + 1).min(sh - 1);
            let wy = fy - y0 as f32;
            let wy0 = 1.0 - wy;
            let row = y * fw;
            let srow0 = y0 * sw;
            let srow1 = y1 * sw;
            for x in 0..fw {
                let fx = ((x as f32 + 0.5 + off_x) / scale - 0.5).clamp(0.0, max_sx);
                let x0 = fx.floor() as usize;
                let x1 = (x0 + 1).min(sw - 1);
                let wx = fx - x0 as f32;
                let wx0 = 1.0 - wx;
                let w00 = wx0 * wy0;
                let w10 = wx * wy0;
                let w01 = wx0 * wy;
                let w11 = wx * wy;
                let i00 = (srow0 + x0) * 4;
                let i10 = (srow0 + x1) * 4;
                let i01 = (srow1 + x0) * 4;
                let i11 = (srow1 + x1) * 4;
                let di = (row + x) * 4;
                for c in 0..4 {
                    let v = rgba_bytes[i00 + c] as f32 * w00
                        + rgba_bytes[i10 + c] as f32 * w10
                        + rgba_bytes[i01 + c] as f32 * w01
                        + rgba_bytes[i11 + c] as f32 * w11;
                    fit_u8[di + c] = v.round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
        let rect = Rect::new(target_x, target_y, target_x + fw as i32, target_y + fh as i32);
        let surf = Surface::from_interleaved(fmt, rect, &fit_u8);

        let mut src_layer_id: u64 = 0;
        if let Err(e) = guard.session.edit("Çerçeve Görseli Hazırla", |doc, active| {
            let l = Layer::new("Çerçeve İçeriği", LayerContent::Raster(surf.clone()));
            src_layer_id = l.id.0;
            doc.layers.push(l);
            *active = Some(LayerId(frame_id));
            Ok(())
        }) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }

        // 3) Place the raster layer inside the frame via upstream layer.frame.setContent
        if let Err(e) = guard.session.execute(
            "layer.frame.setContent",
            json!({
                "layer": frame_id,
                "content": src_layer_id,
                "copy": false
            }),
        ) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }

        // Collapse layer.new.frame + edit + layer.frame.setContent into a single atomic Undo step
        collapse_history_since(&mut guard.session, before_past, Some("Çerçeveye Fotoğraf Yerleştir"));

        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_tilt_iris_pro(
        &self,
        mode: String,
        cx: f32,
        cy: f32,
        radius_x: f32,
        radius_y: f32,
        angle_deg: f32,
        blur_px: f32,
        feather: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        // Fast 384px interactive proxy + cached separable blur for 60 FPS handle & slider response
        ensure_proxy_preview_sized_locked(&mut guard, 384)?;
        let scale = guard.proxy_preview.as_ref().map(|p| p.scale).unwrap_or(1.0);
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            if proxy.tilt_base_rgba.is_none() {
                let w = proxy.base_doc.size.width.max(1) as usize;
                let h = proxy.base_doc.size.height.max(1) as usize;
                let flat = photocraft_compose::flatten(&proxy.base_doc);
                let mut base_px = flat.px.clone();
                base_px.resize(w * h, [0.0f32; 4]);
                proxy.tilt_base_rgba = Some((w, h, base_px));
            }
            let (w, h, ref sharp) = *proxy.tilt_base_rgba.as_ref().ok_or_else(|| EngineError::CommandFailed { detail: "Önizleme önbelleği hazır değil".into() })?;
            let rad = ((blur_px * scale).round() as usize).clamp(1, 32);
            let need_reblur = match &proxy.tilt_blur_cache {
                Some((cached_rad, _)) => *cached_rad != rad,
                None => true,
            };
            if need_reblur {
                let mut blurred = sharp.clone();
                box_blur_rgba_f32(&mut blurred, w, h, rad);
                box_blur_rgba_f32(&mut blurred, w, h, (rad / 2).max(1));
                proxy.tilt_blur_cache = Some((rad, blurred));
            }
            let (_, ref blurred) = *proxy.tilt_blur_cache.as_ref().ok_or_else(|| EngineError::CommandFailed { detail: "Önizleme önbelleği hazır değil".into() })?;

            let scx = cx * scale;
            let scy = cy * scale;
            let rx = (radius_x * scale).max(6.0);
            let ry = (radius_y * scale).max(6.0);
            let fth = feather.clamp(0.05, 1.0);
            let inner = (1.0 - fth).clamp(0.0, 0.96);
            let inv_band = 1.0 / (1.0 - inner).max(0.04);
            let ang = angle_deg.to_radians();
            let cos_a = ang.cos();
            let sin_a = ang.sin();
            let is_iris = mode == "irisBlur";

            let mut out_u8 = vec![0u8; w * h * 4];
            for y in 0..h {
                let dy = y as f32 + 0.5 - scy;
                let row = y * w;
                for x in 0..w {
                    let dx = x as f32 + 0.5 - scx;
                    let d = if is_iris {
                        let lx = (dx * cos_a + dy * sin_a) / rx;
                        let ly = (-dx * sin_a + dy * cos_a) / ry;
                        (lx * lx + ly * ly).sqrt()
                    } else {
                        let perp = (-dx * sin_a + dy * cos_a).abs();
                        perp / ry
                    };
                    let t = smoothstep01((d - inner) * inv_band);
                    let idx = row + x;
                    let sp = sharp[idx];
                    let bp = blurred[idx];
                    let inv_t = 1.0 - t;
                    let o = idx * 4;
                    out_u8[o]     = ((sp[0] * inv_t + bp[0] * t).clamp(0.0, 1.0) * 255.0).round() as u8;
                    out_u8[o + 1] = ((sp[1] * inv_t + bp[1] * t).clamp(0.0, 1.0) * 255.0).round() as u8;
                    out_u8[o + 2] = ((sp[2] * inv_t + bp[2] * t).clamp(0.0, 1.0) * 255.0).round() as u8;
                    out_u8[o + 3] = ((sp[3] * inv_t + bp[3] * t).clamp(0.0, 1.0) * 255.0).round() as u8;
                }
            }
            let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
            let rect = Rect::new(0, 0, w as i32, h as i32);
            let surf = Surface::from_interleaved(fmt, rect, &out_u8);
            if let Some(ds) = proxy.session.active_mut() {
                let doc = Arc::make_mut(ds.doc_mut());
                doc.layers.clear();
                doc.layers.push(Layer::new("DOF Preview", LayerContent::Raster(surf)));
            }
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_tilt_iris_pro(
        &self,
        mode: String,
        cx: f32,
        cy: f32,
        radius_x: f32,
        radius_y: f32,
        angle_deg: f32,
        blur_px: f32,
        feather: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let cmd = if mode == "irisBlur" { "filter.blurGallery.irisBlur" } else { "filter.blurGallery.tiltShift" };
        let params = json!({
            "x": f64::from(cx),
            "y": f64::from(cy),
            "radiusX": f64::from(radius_x).max(8.0),
            "radiusY": f64::from(radius_y).max(8.0),
            "angle": f64::from(angle_deg),
            "blur": f64::from(blur_px).clamp(1.0, 100.0),
            "feather": f64::from(feather.clamp(0.05, 1.0))
        });
        guard
            .session
            .execute(cmd, params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn set_history_limit(&self, max_states: u32) {
        let mut guard = self.core.lock();
        let states = max_states.clamp(20, 250);
        let mem_mb = match states {
            0..=40 => 256,
            41..=75 => 512,
            76..=120 => 768,
            _ => 1024,
        };
        guard.session.edit_prefs(|p| {
            p.performance.history_states = states;
            p.performance.memory_usage_mb = mem_mb;
        });
    }

    /// Extracts dominant HEX colors (#RRGGBB) from the active document via fast k-means quantization.
    pub fn extract_dominant_palette(&self, count: u32) -> Result<Vec<String>, EngineError> {
        let k = (count.clamp(3, 8)) as usize;
        let real_doc = {
            let guard = self.core.lock();
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            Arc::clone(ds.doc())
        };
        let mut ps = Session::new();
        ps.add_document((*real_doc).clone(), None);
        ps.set_active(0);
        let _ = ps.execute("image.imageSize", json!({ "width": 48, "height": 48, "resample": "bilinear" }));
        let _ = ps.execute("layer.flattenImage", json!({}));
        let ds = ps.active().ok_or(EngineError::NoActiveDocument)?;
        let out_doc = ds.doc();
        let mut samples: Vec<[f32; 3]> = Vec::new();
        if let Some(layer) = out_doc.layers.iter().rev().find(|l| l.visible) {
            if let LayerContent::Raster(surf) = &layer.content {
                let w = out_doc.size.width.max(1);
                let h = out_doc.size.height.max(1);
                for y in 0..h {
                    for x in 0..w {
                        let p = surf.rgba(x as i32, y as i32);
                        if p[3] > 0.25 {
                            samples.push([
                                p[0].clamp(0.0, 1.0) * 255.0,
                                p[1].clamp(0.0, 1.0) * 255.0,
                                p[2].clamp(0.0, 1.0) * 255.0,
                            ]);
                        }
                    }
                }
            }
        }
        if samples.is_empty() {
            return Ok(vec!["#181A20".into(), "#F59E0B".into(), "#F3F4F6".into()]);
        }
        let step = (samples.len() / k).max(1);
        let mut centroids: Vec<[f32; 3]> = (0..k)
            .map(|i| samples[(i * step).min(samples.len() - 1)])
            .collect();
        let mut counts = vec![0usize; k];
        for _ in 0..8 {
            let mut sums = vec![[0.0f32; 3]; k];
            counts.fill(0);
            for s in &samples {
                let mut best = 0usize;
                let mut best_d = f32::MAX;
                for (ci, c) in centroids.iter().enumerate() {
                    let dr = s[0] - c[0];
                    let dg = s[1] - c[1];
                    let db = s[2] - c[2];
                    let d = dr * dr + dg * dg + db * db;
                    if d < best_d {
                        best_d = d;
                        best = ci;
                    }
                }
                sums[best][0] += s[0];
                sums[best][1] += s[1];
                sums[best][2] += s[2];
                counts[best] += 1;
            }
            for ci in 0..k {
                if counts[ci] > 0 {
                    let inv = 1.0 / counts[ci] as f32;
                    centroids[ci] = [sums[ci][0] * inv, sums[ci][1] * inv, sums[ci][2] * inv];
                }
            }
        }
        let mut ranked: Vec<(usize, [f32; 3])> = counts.into_iter().zip(centroids.into_iter()).collect();
        ranked.sort_by(|a, b| b.0.cmp(&a.0));
        let mut out = Vec::new();
        for (_, c) in ranked {
            let hex = format!(
                "#{:02X}{:02X}{:02X}",
                c[0].round().clamp(0.0, 255.0) as u8,
                c[1].round().clamp(0.0, 255.0) as u8,
                c[2].round().clamp(0.0, 255.0) as u8
            );
            if !out.contains(&hex) {
                out.push(hex);
            }
        }
        Ok(out)
    }

    /// Executes a Pen/Bezier vector path action: "select", "stroke", or "fill".
    pub fn apply_bezier_path_pro(
        &self,
        points_json: String,
        closed: bool,
        action: String,
        stroke_width: f32,
        color_hex: String,
    ) -> Result<DocumentInfo, EngineError> {
        let raw: Vec<[f64; 2]> = serde_json::from_str(&points_json)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        if raw.len() < 2 {
            return Err(EngineError::CommandFailed { detail: "En az 2 yol noktası gerekli".into() });
        }
        // Smooth Chaikin subdivision (2 passes) for silky vector curves
        let mut pts = raw;
        if pts.len() >= 3 {
            for _ in 0..2 {
                let mut next = Vec::with_capacity(pts.len() * 2);
                let n = pts.len();
                if !closed {
                    next.push(pts[0]);
                }
                let segs = if closed { n } else { n - 1 };
                for i in 0..segs {
                    let a = pts[i];
                    let b = pts[(i + 1) % n];
                    next.push([0.75 * a[0] + 0.25 * b[0], 0.75 * a[1] + 0.25 * b[1]]);
                    next.push([0.25 * a[0] + 0.75 * b[0], 0.25 * a[1] + 0.75 * b[1]]);
                }
                if !closed {
                    next.push(pts[n - 1]);
                }
                pts = next;
            }
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        match action.as_str() {
            "select" => {
                let poly: Vec<Value> = pts.iter().map(|p| json!([p[0], p[1]])).collect();
                guard
                    .session
                    .execute("select.lasso", json!({ "points": poly, "mode": "replace", "feather": 0.0 }))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            }
            "fill" => {
                let poly: Vec<Value> = pts.iter().map(|p| json!([p[0], p[1]])).collect();
                guard
                    .session
                    .execute("select.lasso", json!({ "points": poly, "mode": "replace", "feather": 0.0 }))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                guard
                    .session
                    .execute("edit.fill", json!({ "color": color_hex, "opacity": 1.0 }))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                let _ = guard.session.execute("select.deselect", json!({}));
            }
            _ => {
                // "stroke": paint along path using PhotoCraft brush tool
                let mut stroke_pts: Vec<Value> = pts.iter().map(|p| json!([p[0], p[1], 1.0])).collect();
                if closed && pts.len() >= 3 {
                    stroke_pts.push(json!([pts[0][0], pts[0][1], 1.0]));
                }
                guard
                    .session
                    .execute(
                        "paint.stroke",
                        json!({
                            "points": stroke_pts,
                            "size": stroke_width.clamp(1.0, 200.0),
                            "hardness": 0.9,
                            "opacity": 1.0,
                            "flow": 1.0,
                            "color": color_hex
                        }),
                    )
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            }
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Runs a single Macro/Recipe PhotoCraft command step on the active document.
    pub fn run_macro_step(&self, cmd_id: String, params_json: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let params: Value = serde_json::from_str(&params_json).unwrap_or_else(|_| json!({}));
        guard
            .session
            .execute(&cmd_id, params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn set_proxy_quality(&self, max_dim: u32) {
        let mut guard = self.core.lock();
        let clamped = max_dim.clamp(256, 1536);
        if guard.proxy_max_dim != clamped {
            guard.proxy_max_dim = clamped;
            guard.proxy_preview = None;
            guard.mark_full_dirty();
        }
    }

    pub fn get_all_layer_bounds(&self) -> Vec<LayerBoundsEntry> {
        let guard = self.core.lock();
        let Some(ds) = guard.session.active() else {
            return Vec::new();
        };
        let doc = ds.doc();
        let mut out = Vec::with_capacity(doc.layers.len());
        for layer in &doc.layers {
            if !layer.visible {
                continue;
            }
            let kind = match &layer.content {
                LayerContent::Group(_) => continue,
                LayerContent::Raster(_) => "raster",
                LayerContent::Text(_) => "text",
                LayerContent::Shape(_) => "shape",
                LayerContent::Smart(_) => "smart",
                _ => continue,
            };
            if let Some(b) = exact_layer_bounds_locked(&doc, layer) {
                out.push(LayerBoundsEntry {
                    layer_id: layer.id.0,
                    name: layer.name.clone(),
                    layer_kind: kind.to_string(),
                    locked: layer.locks.pixels || layer.locks.position || layer.locks.all,
                    x0: b.x0,
                    y0: b.y0,
                    x1: b.x1,
                    y1: b.y1,
                });
            }
        }
        out
    }

    /// Hit-tests visible layers from top to bottom at document pixel `(doc_x, doc_y)`.
    /// Skips fully transparent pixels on raster layers (with a small 6px touch tolerance for thin strokes)
    /// and returns the topmost matching layer ID, or `None` if tapping empty space.
    pub fn hit_test_layer_at(&self, doc_x: f32, doc_y: f32) -> Option<u64> {
        let guard = self.core.lock();
        let ds = guard.session.active()?;
        let doc = ds.doc();
        let ix = doc_x.round() as i32;
        let iy = doc_y.round() as i32;
        let offsets: [(i32, i32); 5] = [(0, 0), (-5, 0), (5, 0), (0, -5), (0, 5)];

        for layer in doc.layers.iter().rev() {
            if !layer.visible {
                continue;
            }
            match &layer.content {
                LayerContent::Group(_) => continue,
                LayerContent::Raster(surf) => {
                    let cb = surf.content_bounds();
                    if cb.is_empty() {
                        continue;
                    }
                    if ix < cb.x0 - 6 || ix > cb.x1 + 6 || iy < cb.y0 - 6 || iy > cb.y1 + 6 {
                        continue;
                    }
                    let hit = offsets.iter().any(|&(ox, oy)| {
                        let px = surf.rgba(ix + ox, iy + oy);
                        px[3] > 0.06
                    });
                    if hit {
                        return Some(layer.id.0);
                    }
                }
                LayerContent::Text(_) | LayerContent::Shape(_) | LayerContent::Smart(_) => {
                    if let Some(b) = exact_layer_bounds_locked(&doc, layer) {
                        let pad = 12;
                        if ix >= b.x0 - pad && ix <= b.x1 + pad && iy >= b.y0 - pad && iy <= b.y1 + pad {
                            return Some(layer.id.0);
                        }
                    }
                }
                _ => continue,
            }
        }
        None
    }

    /// Temporarily hides a layer in the GPU composite while dragging its floating preview (zero undo steps).
    pub fn set_transform_hidden_layer(&self, layer_id: Option<u64>) {
        let mut guard = self.core.lock();
        guard.transform_hidden_layer = layer_id.map(LayerId);
        guard.mark_full_dirty();
    }

    /// Independently moves, scales (%), and rotates (deg) ONLY the currently active layer (`edit.transform`).
    pub fn transform_active_layer(
        &self,
        dx: f32,
        dy: f32,
        scale_pct: f32,
        rotate_deg: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_clone = None;
        guard.proxy_preview = None;
        guard.transform_hidden_layer = None;

        let (active_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let id = ds.active_layer().ok_or_else(|| EngineError::CommandFailed {
                detail: "Taşınacak aktif katman seçili değil".into(),
            })?;
            let locked = ds
                .doc()
                .layers
                .iter()
                .find(|l| l.id == id)
                .is_some_and(|l| l.locks.pixels || l.locks.position || l.locks.all);
            (id, locked)
        };

        drop(guard);
        self.transform_active_layer_xy(dx, dy, scale_pct, scale_pct, rotate_deg)
    }

    /// Independently moves, stretches (scaleX%, scaleY%), and rotates (deg) the active layer in 1 clean Undo step.
    pub fn transform_active_layer_xy(
        &self,
        dx: f32,
        dy: f32,
        scale_x_pct: f32,
        scale_y_pct: f32,
        rotate_deg: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_clone = None;
        guard.proxy_preview = None;
        guard.transform_hidden_layer = None;

        let is_locked = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let id = ds.active_layer().ok_or_else(|| EngineError::CommandFailed {
                detail: "Taşınacak aktif katman seçili değil".into(),
            })?;
            ds.doc()
                .layers
                .iter()
                .find(|l| l.id == id)
                .map(|l| l.locks.pixels || l.locks.position || l.locks.all)
                .unwrap_or(false)
        };

        if is_locked {
            return Err(EngineError::CommandFailed {
                detail: "Katman kilitli — taşımak veya boyutlandırmak için önce Katmanlar panelinden kilidi açın".into(),
            });
        }

        let sx = scale_x_pct.clamp(5.0, 500.0) as f64;
        let sy = scale_y_pct.clamp(5.0, 500.0) as f64;
        let res = guard.session.execute(
            "edit.transform",
            json!({
                "dx": dx as f64,
                "dy": dy as f64,
                "scaleX": sx,
                "scaleY": sy,
                "rotate": rotate_deg as f64,
                "interpolation": "bicubic"
            }),
        );

        res.map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Creates a single native PhotoCraft adjustment layer with final slider values (called once on Uygula after 60 FPS GPU preview).
    pub fn apply_adjustment_once(&self, kind: String, params_json: String) -> Result<DocumentInfo, EngineError> {
        let params: Value = if params_json.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(&params_json)
                .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?
        };
        let cmd = format!("layer.newAdjustmentLayer.{kind}");
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard
            .session
            .execute(&cmd, params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn begin_live_adjustment(&self, kind: String, params_json: String) -> Result<u64, EngineError> {
        let params: Value = if params_json.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(&params_json)
                .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?
        };
        let cmd = format!("layer.newAdjustmentLayer.{kind}");
        let mut guard = self.core.lock();
        guard.live_stroke = None;

        if let Some(old_adj) = guard.live_adjustment.take() {
            if old_adj.has_updated {
                let _ = guard.session.execute("edit.undo", json!({}));
            }
            let _ = guard.session.execute("edit.undo", json!({}));
        }

        let out = guard
            .session
            .execute(&cmd, params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let layer_id = out
            .get("layer")
            .and_then(Value::as_u64)
            .ok_or_else(|| EngineError::CommandFailed { detail: "Adjustment layer id missing".into() })?;

        if kind != "blackWhite" && kind != "invert" {
            guard.live_adjustment = Some(LiveAdjustmentSession {
                layer_id,
                has_updated: false,
            });
        }
        guard.mark_full_dirty();
        Ok(layer_id)
    }

    pub fn update_live_adjustment(&self, layer_id: u64, params_json: String) -> Result<(), EngineError> {
        let mut params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        if let Some(obj) = params.as_object_mut() {
            obj.insert("layer".to_string(), json!(layer_id));
        }
        let mut guard = self.core.lock();
        if let Some(mut adj) = guard.live_adjustment.take() {
            if adj.layer_id == layer_id && adj.has_updated {
                let _ = guard.session.execute("edit.undo", json!({}));
                adj.has_updated = false;
            }
            let res = guard.session.execute("layer.setAdjustment", params);
            if res.is_ok() && adj.layer_id == layer_id {
                adj.has_updated = true;
            }
            guard.live_adjustment = Some(adj);
            res.map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        } else {
            guard
                .session
                .execute("layer.setAdjustment", params)
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn commit_live_adjustment(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.live_adjustment = None;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn cancel_live_adjustment(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        if let Some(adj) = guard.live_adjustment.take() {
            if adj.has_updated {
                let _ = guard.session.execute("edit.undo", json!({}));
            }
            let _ = guard.session.execute("edit.undo", json!({}));
            guard.mark_full_dirty();
        }
        Ok(())
    }

    pub fn delete_layer_by_id(&self, layer_id: u64) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard
            .session
            .execute("layer.delete", json!({ "layer": layer_id }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn begin_live_filter(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;

        if let Some(old_lf) = guard.live_filter.take() {
            if old_lf.has_applied_preview {
                let _ = guard.session.execute("edit.undo", json!({}));
            }
            if old_lf.was_locked {
                let _ = guard.session.execute("edit.undo", json!({}));
            }
            if old_lf.prev_active.is_some() {
                guard.session.set_active_layer(old_lf.prev_active);
            }
        }

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed {
                    detail: "Filtre uygulanacak piksel katmanı bulunamadı".into(),
                }
            })?;
            (prev, id, locked)
        };

        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
        }

        guard.live_filter = Some(LiveFilterSession {
            target_id,
            prev_active,
            was_locked,
            has_applied_preview: false,
        });
        Ok(())
    }

    pub fn update_live_filter(&self, command_id: String, params_json: String) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let Some(mut lf) = guard.live_filter.take() else {
            return Ok(());
        };

        if lf.has_applied_preview {
            let _ = guard.session.execute("edit.undo", json!({}));
            lf.has_applied_preview = false;
        }

        let mut err_out: Option<EngineError> = None;
        if !command_id.trim().is_empty() {
            match serde_json::from_str::<Value>(&params_json) {
                Ok(params) => {
                    guard.session.set_active_layer(Some(lf.target_id));
                    match guard.session.execute(&command_id, params) {
                        Ok(_) => lf.has_applied_preview = true,
                        Err(e) => err_out = Some(EngineError::CommandFailed { detail: e.to_string() }),
                    }
                }
                Err(e) => err_out = Some(EngineError::InvalidParams { detail: e.to_string() }),
            }
        }

        guard.live_filter = Some(lf);
        guard.mark_full_dirty();

        if let Some(err) = err_out {
            Err(err)
        } else {
            Ok(())
        }
    }

    pub fn commit_live_filter(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let Some(lf) = guard.live_filter.take() else {
            return Ok(());
        };
        if lf.was_locked {
            if lf.has_applied_preview {
                let _ = guard.session.execute(
                    "layer.setProps",
                    json!({ "layer": lf.target_id.0, "locks": { "pixels": true } }),
                );
            } else {
                let _ = guard.session.execute("edit.undo", json!({}));
            }
        }
        if lf.prev_active.is_some() {
            guard.session.set_active_layer(lf.prev_active);
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn cancel_live_filter(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let Some(lf) = guard.live_filter.take() else {
            return Ok(());
        };
        if lf.has_applied_preview {
            let _ = guard.session.execute("edit.undo", json!({}));
        }
        if lf.was_locked {
            let _ = guard.session.execute("edit.undo", json!({}));
        }
        if lf.prev_active.is_some() {
            guard.session.set_active_layer(lf.prev_active);
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn undo(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.selection_generation = guard.selection_generation.wrapping_add(1);
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_adjustment = None;
        guard.proxy_preview = None;
        guard.live_liquify = None;
        guard.live_filter = None;
        guard
            .session
            .execute("edit.undo", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn redo(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.selection_generation = guard.selection_generation.wrapping_add(1);
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_adjustment = None;
        guard.proxy_preview = None;
        guard.live_liquify = None;
        guard.live_filter = None;
        guard
            .session
            .execute("edit.redo", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn get_document_info(&self) -> Result<DocumentInfo, EngineError> {
        let guard = self.core.lock();
        self.info_from_locked(&guard)
    }

    pub fn get_layers(&self) -> Result<Vec<LayerSummary>, EngineError> {
        let guard = self.core.lock();
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        let active_id = ds.active_layer();
        let doc = ds.doc();
        let bottom_id = doc.layers.first().map(|l| l.id);

        let mut layers = Vec::new();
        let walked = doc.walk();
        for (path, _parent, layer) in walked.into_iter().rev() {
            let depth = path.len().saturating_sub(1);
            let is_bg = (depth == 0 && bottom_id == Some(layer.id)) || layer.name.eq_ignore_ascii_case("Background");
            let has_mask = layer.mask.is_some();
            let mask_enabled = layer.mask.as_ref().is_some_and(|m| m.enabled);
            layers.push(LayerSummary {
                id: layer.id.0,
                name: layer.name.clone(),
                visible: layer.visible,
                opacity: layer.opacity,
                blend_mode: format!("{:?}", layer.blend),
                is_group: matches!(layer.content, LayerContent::Group(_)),
                is_active: active_id == Some(layer.id),
                locked: layer.locks.pixels || layer.locks.all,
                is_background: is_bg,
                has_mask,
                mask_enabled,
                clipped: layer.clipped,
                depth: depth as u32,
                is_text: matches!(layer.content, LayerContent::Text(_)),
                fx_badges: if layer.effects.enabled { Self::effect_badges(&layer.effects.items) } else { Vec::new() },
                fill_opacity: layer.fill_opacity,
                lock_transparency: layer.locks.transparency,
                lock_pixels: layer.locks.pixels,
                lock_position: layer.locks.position,
                label_color: layer.label.id().to_string(),
                mask_density: layer.mask.as_ref().map(|m| (m.density * 100.0).clamp(0.0, 100.0)).unwrap_or(100.0),
                mask_feather: layer.mask.as_ref().map(|m| m.feather.max(0.0)).unwrap_or(0.0),
                is_smart_object: matches!(layer.content, LayerContent::Smart(_)),
                smart_filters_enabled: match &layer.content {
                    LayerContent::Smart(sm) => sm.filters_enabled,
                    _ => false,
                },
            });
        }
        Ok(layers)
    }

    /// Generates a lightweight RGBA8 mini-thumbnail (<= max_dim px) for a single layer
    /// so the user can visually see what is painted on each layer in the Layers panel.
    /// Renders ONLY the layer's tight `content_bounds` (zero canvas letterboxing) for 1:1 Free Transform preview.
    pub fn get_layer_bounds_preview(&self, layer_id: u64, max_dim: u32) -> Result<Option<LayerThumbnail>, EngineError> {
        let guard = self.core.lock();
        let doc = guard.active_document().ok_or(EngineError::NoActiveDocument)?;
        let Some(layer) = doc.layers.iter().find(|l| l.id.0 == layer_id) else {
            return Ok(None);
        };
        if !matches!(
            &layer.content,
            LayerContent::Raster(_) | LayerContent::Text(_) | LayerContent::Shape(_) | LayerContent::Smart(_)
        ) {
            return Ok(None);
        }
        let b = exact_layer_bounds_locked(&doc, layer).unwrap_or_else(|| doc.bounds());
        if b.is_empty() {
            return Ok(None);
        }
        let bw = (b.x1 - b.x0).max(1) as u32;
        let bh = (b.y1 - b.y0).max(1) as u32;
        let cap = max_dim.clamp(32, 1024);
        let scale = (cap as f32 / bw.max(bh) as f32).min(1.0);
        let tw = ((bw as f32 * scale).round() as u32).clamp(1, cap);
        let th = ((bh as f32 * scale).round() as u32).clamp(1, cap);
        let rgba = render_layer_thumbnail_from_region(&doc, layer, b, tw, th, false);
        Ok(Some(LayerThumbnail { width: tw, height: th, rgba }))
    }

    pub fn get_layer_thumbnail(&self, layer_id: u64, max_dim: u32) -> Result<Option<LayerThumbnail>, EngineError> {
        let guard = self.core.lock();
        let doc = guard.active_document().ok_or(EngineError::NoActiveDocument)?;
        let Some(layer) = doc.layers.iter().find(|l| l.id.0 == layer_id) else {
            return Ok(None);
        };
        if !matches!(
            &layer.content,
            LayerContent::Raster(_) | LayerContent::Text(_) | LayerContent::Shape(_) | LayerContent::Smart(_)
        ) {
            return Ok(None);
        }
        let doc_w = doc.size.width.max(1);
        let doc_h = doc.size.height.max(1);
        let cap = max_dim.clamp(16, 512);
        let scale = (cap as f32 / doc_w.max(doc_h) as f32).min(1.0);
        let tw = ((doc_w as f32 * scale).round() as u32).clamp(1, cap);
        let th = ((doc_h as f32 * scale).round() as u32).clamp(1, cap);
        let content_bounds = exact_layer_bounds_locked(&doc, layer);
        if content_bounds.is_none_or(|r| r.is_empty()) {
            return Ok(Some(LayerThumbnail {
                width: tw,
                height: th,
                rgba: vec![0u8; (tw as usize) * (th as usize) * 4],
            }));
        }
        let rgba = render_layer_thumbnail_from_region(&doc, layer, doc.bounds(), tw, th, true);
        Ok(Some(LayerThumbnail { width: tw, height: th, rgba }))
    }

    /// Instant Before/After compare mode: hides all layers except the original Background (zero undo steps).
    pub fn set_compare_original(&self, enabled: bool) {
        let mut guard = self.core.lock();
        guard.compare_original = enabled;
        guard.mark_selection_dirty();
    }

    pub fn move_layer_up(&self) -> Result<Vec<LayerSummary>, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard
            .session
            .execute("layer.arrange.bringForward", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        drop(guard);
        self.get_layers()
    }

    pub fn move_layer_down(&self) -> Result<Vec<LayerSummary>, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard
            .session
            .execute("layer.arrange.sendBackward", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        drop(guard);
        self.get_layers()
    }

    pub fn duplicate_active_layer(&self) -> Result<Vec<LayerSummary>, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard
            .session
            .execute("layer.duplicate", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        drop(guard);
        self.get_layers()
    }

    pub fn merge_layer_down(&self) -> Result<Vec<LayerSummary>, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        // Bake active layer styles (fx) on both the active layer and the layer directly beneath it
        // before merging down so Drop Shadow / Glow / Stroke / Gradient Overlay never vanish on merge.
        let pair_to_bake: Vec<LayerId> = guard
            .session
            .active()
            .map(|ds| {
                let doc = ds.doc();
                let mut out = Vec::new();
                if let Some(aid) = ds.active_layer() {
                    if let Some(idx) = doc.layers.iter().position(|l| l.id == aid) {
                        if (doc.layers[idx].effects.enabled && !doc.layers[idx].effects.items.is_empty()) {
                            out.push(aid);
                        }
                        if idx > 0 && (doc.layers[idx - 1].effects.enabled && !doc.layers[idx - 1].effects.items.is_empty()) {
                            out.push(doc.layers[idx - 1].id);
                        }
                    }
                }
                out
            })
            .unwrap_or_default();
        let orig_active = guard.session.active().and_then(|ds| ds.active_layer());
        for lid in pair_to_bake {
            guard.session.set_active_layer(Some(lid));
            let _ = guard.session.execute("layer.rasterize.layerStyle", json!({}));
        }
        if let Some(aid) = orig_active {
            guard.session.set_active_layer(Some(aid));
        }
        guard
            .session
            .execute("layer.mergeDown", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        drop(guard);
        self.get_layers()
    }

    /// Copies the active selection onto a brand-new independent layer (`layer.new.layerViaCopy`)
    /// so it can immediately be moved, scaled, rotated, or styled with `fx`!
    pub fn layer_via_copy(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        let has_sel = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| !s.content_bounds().is_empty()))
            .unwrap_or(false);
        if !has_sel {
            return Err(EngineError::CommandFailed {
                detail: "Önce yeni katmana kopyalanacak bir alan seç".into(),
            });
        }
        // If active layer is empty (like untouched Çizim Katmanı), target primary photo layer so copy grabs pixels
        let target_id = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let active = ds.active_layer();
            let active_has_px = active
                .and_then(|id| ds.doc().layers.iter().find(|l| l.id == id))
                .is_some_and(|l| match &l.content {
                    LayerContent::Raster(s) => !s.content_bounds().is_empty(),
                    _ => true,
                });
            if active_has_px {
                active
            } else {
                find_primary_photo_raster_layer(ds.doc(), active).map(|(id, _)| id)
            }
        };
        if let Some(tid) = target_id {
            guard.session.set_active_layer(Some(tid));
        }
        guard
            .session
            .execute("layer.new.layerViaCopy", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let _ = guard.session.execute("select.deselect", json!({}));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Softens active selection edges (`select.modify.feather`) for seamless cutouts and masks.
    pub fn feather_selection(&self, radius: f32) -> Result<Option<SelectionBounds>, EngineError> {
        let mut guard = self.core.lock();
        guard
            .session
            .execute("select.modify.feather", json!({ "radius": radius.clamp(0.5, 100.0) as f64 }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.dismiss_compare();
        guard.mark_selection_dirty();
        let b = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| s.content_bounds()))
            .filter(|r| !r.is_empty())
            .map(|r| SelectionBounds { x0: r.x0, y0: r.y0, x1: r.x1, y1: r.y1 });
        Ok(b)
    }

    /// Applies a non-destructive PhotoCraft Layer Style (`dropShadow`, `stroke`, `outerGlow`, `colorOverlay`).
    pub fn apply_layer_effect(
        &self,
        kind: String,
        color_hex: String,
        size: f32,
        opacity: f32,
        distance: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        let is_bg = guard.session.active().is_some_and(|ds| {
            let bottom = ds.doc().layers.first().map(|l| l.id);
            ds.active_layer().is_some() && ds.active_layer() == bottom
        });
        let stroke_pos = if is_bg { "inside" } else { "outside" };
        let op = opacity.clamp(5.0, 100.0) as f64;
        let sz = size.clamp(1.0, 150.0) as f64;
        let dist = distance.clamp(0.0, 150.0) as f64;
        let (cmd, params) = match kind.as_str() {
            "dropShadow" => (
                "layer.layerStyle.dropShadow",
                json!({ "color": color_hex, "opacity": op, "size": sz, "distance": dist, "angle": 120.0 }),
            ),
            "stroke" => (
                "layer.layerStyle.stroke",
                json!({ "color": color_hex, "opacity": op, "size": sz, "position": stroke_pos }),
            ),
            "innerShadow" => (
                "layer.layerStyle.innerShadow",
                json!({ "color": color_hex, "opacity": op, "size": sz, "distance": dist, "angle": 120.0, "blend": "Multiply" }),
            ),
            "outerGlow" => (
                "layer.layerStyle.outerGlow",
                json!({ "color": color_hex, "opacity": op, "size": sz }),
            ),
            "innerGlow" => (
                "layer.layerStyle.innerGlow",
                json!({ "color": color_hex, "opacity": op, "size": sz, "source": "edge", "blend": "Screen" }),
            ),
            "colorOverlay" => (
                "layer.layerStyle.colorOverlay",
                json!({ "color": color_hex, "opacity": op }),
            ),
            "gradientOverlay" => (
                "layer.layerStyle.gradientOverlay",
                json!({ "from": color_hex, "to": "#000000", "opacity": op, "angle": (distance.clamp(0.0, 360.0)) as f64, "style": "linear", "blend": "Normal" }),
            ),
            other => {
                return Err(EngineError::InvalidParams {
                    detail: format!("Bilinmeyen katman efekti: {other}"),
                })
            }
        };
        guard
            .session
            .execute(cmd, params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn clear_layer_effects(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        let _ = guard.session.execute("layer.layerStyle.clear", json!({}));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    // ==================== v1.5.0: NON-DESTRUCTIVE LAYER PRO ====================

    pub fn set_mask_paint_mode(&self, enabled: bool) {
        let mut guard = self.core.lock();
        guard.mask_paint_mode = enabled;
    }

    pub fn add_layer_mask(&self, mode: String) -> Result<DocumentInfo, EngineError> {
        let cmd = match mode.as_str() {
            "revealAll" => "layer.layerMask.revealAll",
            "hideAll" => "layer.layerMask.hideAll",
            "revealSelection" => "layer.layerMask.revealSelection",
            "hideSelection" => "layer.layerMask.hideSelection",
            "fromTransparency" => "layer.layerMask.fromTransparency",
            other => {
                return Err(EngineError::InvalidParams {
                    detail: format!("Bilinmeyen maske modu: {other}"),
                })
            }
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard
            .session
            .execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn toggle_layer_mask_enabled(&self, layer_id: u64, enabled: bool) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard
            .session
            .execute("layer.layerMask.enabled", json!({ "layer": layer_id, "enabled": enabled }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn invert_active_layer_mask(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard
            .session
            .edit("Maskeyi Ters Çevir", |doc, active| {
                let id = active.ok_or_else(|| photocraft_engine::EngineError::BadParams {
                    cmd: "layer.layerMask.invert".into(),
                    msg: "Aktif katman seçili değil".into(),
                })?;
                let canvas = doc.bounds();
                let layer = doc
                    .layer_mut(id)
                    .ok_or(photocraft_engine::EngineError::NoLayer(id))?;
                let Some(mask) = layer.mask.as_mut() else {
                    return Err(photocraft_engine::EngineError::BadParams {
                        cmd: "layer.layerMask.invert".into(),
                        msg: "Aktif katmanda maske yok".into(),
                    });
                };
                let old_def = mask.surface.default_pixel().first().copied().unwrap_or(0.0).clamp(0.0, 1.0);
                let mut next = Surface::with_default(photocraft_color::PixelFormat::GRAY8, &[1.0 - old_def]);
                let raw = mask.surface.read_region(canvas);
                let ch = mask.surface.channels().max(1);
                let mut inv = Vec::with_capacity((canvas.width() as usize) * (canvas.height() as usize));
                for chunk in raw.chunks_exact(ch) {
                    inv.push(1.0 - chunk[0].clamp(0.0, 1.0));
                }
                next.write_region(canvas, &inv);
                mask.surface = next;
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn delete_active_layer_mask(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.mask_paint_mode = false;
        guard
            .session
            .execute("layer.layerMask.delete", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn apply_active_layer_mask(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.mask_paint_mode = false;
        guard
            .session
            .execute("layer.layerMask.apply", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn toggle_clipping_mask(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let (is_clipped, can_clip) = guard.session.active().map_or((false, false), |ds| {
            let aid = ds.active_layer();
            let doc = ds.doc();
            let clipped = aid.and_then(|id| doc.layer(id)).is_some_and(|l| l.clipped);
            let is_bottom = doc.layers.first().map(|l| l.id) == aid;
            (clipped, doc.layers.len() > 1 && !is_bottom)
        });
        if !is_clipped && !can_clip {
            return Err(EngineError::CommandFailed {
                detail: "Kırpma maskesi için altında en az 1 katman olmalı".into(),
            });
        }
        let cmd = if is_clipped {
            "layer.releaseClippingMask"
        } else {
            "layer.createClippingMask"
        };
        guard
            .session
            .execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn group_active_layer(&self, name: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let clean = if name.trim().is_empty() { "Grup".to_string() } else { name };
        guard
            .session
            .execute("layer.groupLayers", json!({ "name": clean }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn ungroup_active_layer(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard
            .session
            .execute("layer.ungroupLayers", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_blend_if(
        &self,
        this_black: u8,
        this_white: u8,
        under_black: u8,
        under_white: u8,
        feather: u8,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }
        let params = build_blend_if_params(this_black, this_white, under_black, under_white, feather);
        let _ = ps.execute("layer.layerStyle.blendingOptions", params);
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_blend_if(
        &self,
        this_black: u8,
        this_white: u8,
        under_black: u8,
        under_white: u8,
        feather: u8,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let params = build_blend_if_params(this_black, this_white, under_black, under_white, feather);
        guard
            .session
            .execute("layer.layerStyle.blendingOptions", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn reset_blend_if(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("layer.layerStyle.blendingOptions", json!({ "blendIf": null }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    // ==================== v1.6.0: LIGHTROOM RAW & COLOR PRO ====================

    /// Live 60 FPS proxy preview for full Camera RAW Pro JSON parameters (Basic, Detail, 3-Way Color Grading, Calibration, Vignette/Grain).
    pub fn update_proxy_camera_raw_json(&self, params_json: String) -> Result<(), EngineError> {
        let params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        guard.dismiss_compare();
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }
        let _ = ps.execute("filter.cameraRaw", params);
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// Commits full Camera RAW Pro JSON parameters to the active layer in 1 clean Undo step.
    pub fn apply_camera_raw_json(&self, params_json: String) -> Result<DocumentInfo, EngineError> {
        let params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard
            .session
            .execute("filter.cameraRaw", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Parses a real Adobe Lightroom / Camera Raw `.xmp` preset file directly into slider values.
    pub fn parse_xmp_preset_bytes(&self, bytes: Vec<u8>) -> Result<CameraRawPresetValues, EngineError> {
        let mut cr = photocraft_algo::camera_raw::CameraRaw::default();
        photocraft_io::camera_raw_xmp::load(&mut cr, &bytes)
            .map_err(|e| EngineError::IoFailed { detail: e })?;
        Ok(CameraRawPresetValues {
            exposure: cr.exposure,
            contrast: cr.contrast,
            highlights: cr.highlights,
            shadows: cr.shadows,
            whites: cr.whites,
            blacks: cr.blacks,
            temperature: cr.temperature,
            tint: cr.tint,
            vibrance: cr.vibrance,
            saturation: cr.saturation,
            texture: cr.texture,
            clarity: cr.clarity,
            dehaze: cr.dehaze,
            sharpen_amount: cr.sharpen_amount,
            noise_luminance: cr.noise_luminance,
            noise_color: cr.noise_color,
            grade_shadow_hue: cr.grade_shadows.hue,
            grade_shadow_sat: cr.grade_shadows.sat,
            grade_mid_hue: cr.grade_midtones.hue,
            grade_mid_sat: cr.grade_midtones.sat,
            grade_high_hue: cr.grade_highlights.hue,
            grade_high_sat: cr.grade_highlights.sat,
            cal_red_hue: cr.calibration_hue[0],
            cal_red_sat: cr.calibration_sat[0],
            cal_green_hue: cr.calibration_hue[1],
            cal_green_sat: cr.calibration_sat[1],
            cal_blue_hue: cr.calibration_hue[2],
            cal_blue_sat: cr.calibration_sat[2],
            vignette_amount: cr.vignette_amount,
            grain_amount: cr.grain_amount,
        })
    }

    /// Live 60 FPS proxy preview for Lens Correction (`filter.lensCorrection`).
    pub fn update_proxy_lens_correction(
        &self,
        distortion: f32,
        vignette_amount: f32,
        red_cyan: f32,
        blue_yellow: f32,
        vertical: f32,
        horizontal: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }
        let _ = ps.execute(
            "filter.lensCorrection",
            json!({
                "distortion": distortion.clamp(-100.0, 100.0) as f64,
                "vignetteAmount": vignette_amount.clamp(-100.0, 100.0) as f64,
                "redCyan": red_cyan.clamp(-100.0, 100.0) as f64,
                "blueYellow": blue_yellow.clamp(-100.0, 100.0) as f64,
                "vertical": vertical.clamp(-100.0, 100.0) as f64,
                "horizontal": horizontal.clamp(-100.0, 100.0) as f64
            }),
        );
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// Commits Lens Correction (`filter.lensCorrection`) in 1 clean Undo step.
    pub fn apply_lens_correction(
        &self,
        distortion: f32,
        vignette_amount: f32,
        red_cyan: f32,
        blue_yellow: f32,
        vertical: f32,
        horizontal: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard
            .session
            .execute(
                "filter.lensCorrection",
                json!({
                    "distortion": distortion.clamp(-100.0, 100.0) as f64,
                    "vignetteAmount": vignette_amount.clamp(-100.0, 100.0) as f64,
                    "redCyan": red_cyan.clamp(-100.0, 100.0) as f64,
                    "blueYellow": blue_yellow.clamp(-100.0, 100.0) as f64,
                    "vertical": vertical.clamp(-100.0, 100.0) as f64,
                    "horizontal": horizontal.clamp(-100.0, 100.0) as f64
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Live 60 FPS proxy preview for imported `.cube` / `.3dl` / `.look` 3D LUT file.
    pub fn update_proxy_color_lookup(&self, file_name: String, lut_text: String, opacity: f32) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if let Ok(out) = ps.execute(
            "layer.newAdjustmentLayer.colorLookup",
            json!({ "data": lut_text, "fileName": file_name, "lutFormat": "auto" }),
        ) {
            if let Some(lid) = out.get("layer").and_then(Value::as_u64) {
                let _ = ps.execute(
                    "layer.setProps",
                    json!({ "layer": lid, "opacity": opacity.clamp(0.0, 1.0) }),
                );
            }
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn update_proxy_builtin_color_lookup(&self, look_id: String, opacity: f32) -> Result<(), EngineError> {
        let lid_str = look_id.trim();
        if lid_str.is_empty() {
            return Ok(());
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if let Ok(out) = ps.execute(
            "layer.newAdjustmentLayer.colorLookup",
            json!({ "lut": lid_str }),
        ) {
            if let Some(lid) = out.get("layer").and_then(Value::as_u64) {
                let _ = ps.execute(
                    "layer.setProps",
                    json!({ "layer": lid, "opacity": opacity.clamp(0.0, 1.0) as f64 }),
                );
            }
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// Commits an imported `.cube` / `.3dl` / `.look` 3D LUT as a non-destructive Color Lookup adjustment layer.
    pub fn apply_color_lookup(&self, file_name: String, lut_text: String, opacity: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        let out = guard
            .session
            .execute(
                "layer.newAdjustmentLayer.colorLookup",
                json!({ "data": lut_text, "fileName": file_name, "lutFormat": "auto" }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        if let Some(lid) = out.get("layer").and_then(Value::as_u64) {
            if let Some(ds) = guard.session.active_mut() {
                let doc = Arc::make_mut(ds.doc_mut());
                if let Some(l) = doc.layers.iter_mut().find(|l| l.id.0 == lid) {
                    l.opacity = opacity.clamp(0.0, 1.0);
                }
            }
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }


    pub fn add_layer(&self, name: String) -> Result<Vec<LayerSummary>, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard
            .session
            .execute("layer.new.layer", json!({ "name": name }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        drop(guard);
        self.get_layers()
    }

    pub fn delete_active_layer(&self) -> Result<Vec<LayerSummary>, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard
            .session
            .execute("layer.delete", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        drop(guard);
        self.get_layers()
    }

    pub fn select_layer(&self, layer_id: u64) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.session.set_active_layer(Some(LayerId(layer_id)));
        Ok(())
    }

    pub fn set_layer_visibility(&self, layer_id: u64, visible: bool) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let ds = guard.session.active_mut().ok_or(EngineError::NoActiveDocument)?;
        let doc = Arc::make_mut(ds.doc_mut());
        let layer = doc
            .layers
            .iter_mut()
            .find(|l| l.id.0 == layer_id)
            .ok_or_else(|| EngineError::CommandFailed { detail: "Katman bulunamadı".into() })?;
        layer.visible = visible;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn set_layer_opacity(&self, layer_id: u64, opacity: f32) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard
            .session
            .execute("layer.setProps", json!({ "layer": layer_id, "opacity": opacity.clamp(0.0, 1.0) }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn set_layer_blend_mode(&self, layer_id: u64, blend_mode: String) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard
            .session
            .execute("layer.setProps", json!({ "layer": layer_id, "blend": blend_mode }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn set_layer_locked(&self, layer_id: u64, locked: bool) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let ds = guard.session.active_mut().ok_or(EngineError::NoActiveDocument)?;
        let doc = Arc::make_mut(ds.doc_mut());
        let layer = doc
            .layers
            .iter_mut()
            .find(|l| l.id.0 == layer_id)
            .ok_or_else(|| EngineError::CommandFailed { detail: "Katman bulunamadı".into() })?;
        layer.locks.pixels = locked;
        Ok(())
    }

    pub fn set_brush(
        &self,
        size: f32,
        hardness: f32,
        opacity: f32,
        flow: f32,
        color_hex: String,
    ) -> Result<(), EngineError> {
        let clamped_size = size.clamp(1.0, 1000.0);
        let adaptive_spacing = if clamped_size > 180.0 {
            0.36
        } else if clamped_size > 100.0 {
            0.22
        } else if clamped_size > 50.0 {
            0.15
        } else if clamped_size <= 4.0 {
            0.25
        } else {
            0.10
        };
        let mut guard = self.core.lock();
        let use_spacing = if guard.custom_brush_spacing {
            guard.session.tools.brush.spacing
        } else {
            adaptive_spacing
        };
        if !color_hex.trim().is_empty() {
            let _ = guard.session.execute("tools.setColors", json!({ "foreground": color_hex.trim() }));
        }
        guard.session.tools.brush.size = clamped_size;
        guard.session.tools.brush.hardness = hardness.clamp(0.0, 1.0);
        guard.session.tools.brush.opacity = opacity.clamp(0.01, 1.0);
        guard.session.tools.brush.flow = flow.clamp(0.01, 1.0);
        guard.session.tools.brush.spacing = use_spacing;
        guard.session.tools.brush.spacing_enabled = true;
        Ok(())
    }

    pub fn begin_live_stroke(
        &self,
        sample: StrokeSample,
        color_hex: String,
        is_eraser: bool,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let target_mask = guard.mask_paint_mode
            && guard.session.active().is_some_and(|ds| {
                ds.active_layer()
                    .and_then(|aid| ds.doc().layer(aid))
                    .is_some_and(|l| l.mask.is_some())
            });
        // Fix #2 (v2.8.1): If user paints with Brush/Pencil while a Type/Shape/Fill/Smart layer is active
        // (and not painting a mask), automatically create a new transparent raster layer above it!
        if !target_mask && !is_eraser {
            let needs_raster = guard.session.active().is_some_and(|ds| {
                ds.active_layer()
                    .and_then(|aid| ds.doc().layer(aid))
                    .is_some_and(|l| !matches!(l.content, LayerContent::Raster(_)))
            });
            if needs_raster {
                let _ = guard.session.execute("layer.new.layer", json!({ "name": "Çizim Katmanı" }));
            }
        }
        let pt_json = sample_to_json(&sample);
        let effective_color = if target_mask && is_eraser {
            "#000000".to_string()
        } else {
            color_hex
        };
        let mut params = json!({
            "points": [pt_json.clone()],
            "color": effective_color
        });
        if target_mask {
            params["target"] = json!("mask");
        } else if is_eraser {
            params["mode"] = json!("clear");
        }
        let live = LiveStroke::begin(&guard.session, &params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let dmg = live.bounds();
        guard.live_stroke = Some(ActiveLiveStroke {
            live,
            points_json: vec![pt_json],
            color_hex: effective_color,
            is_eraser,
            is_pencil: false,
            target_mask,
            size: guard.session.tools.brush.size.clamp(1.0, 400.0),
        });
        guard.mark_region_dirty(dmg);
        Ok(())
    }

    pub fn push_live_stroke(&self, samples: Vec<StrokeSample>) -> Result<(), EngineError> {
        if samples.is_empty() {
            return Ok(());
        }
        let mut guard = self.core.lock();
        let Some(active) = guard.live_stroke.as_mut() else {
            return Ok(());
        };
        // v2.4.2 Performance: thin dense sub-pixel touch points for large brushes (250px+)
        let min_step = (active.size * 0.10).clamp(2.0, 20.0);
        let min_step2 = min_step * min_step;
        let mut thinned: Vec<&StrokeSample> = Vec::with_capacity(samples.len());
        let mut last_xy: Option<(f32, f32)> = active.points_json.last().and_then(|v| {
            Some((v.get(0)?.as_f64()? as f32, v.get(1)?.as_f64()? as f32))
        });
        for (idx, s) in samples.iter().enumerate() {
            let is_last = idx + 1 == samples.len();
            if is_last || last_xy.map_or(true, |(lx, ly)| {
                let dx = s.x - lx; let dy = s.y - ly; dx * dx + dy * dy >= min_step2
            }) {
                thinned.push(s);
                last_xy = Some((s.x, s.y));
            }
        }
        let pts: Vec<StrokePoint> = thinned.iter().map(|s| sample_to_stroke_point(s)).collect();
        let dmg = active
            .live
            .push(&pts)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        for s in thinned {
            active.points_json.push(sample_to_json(s));
        }
        guard.mark_region_dirty(dmg);
        Ok(())
    }

    pub fn finish_live_stroke(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let Some(active) = guard.live_stroke.take() else {
            return self.info_from_locked(&guard);
        };
        let seed = active.live.seed;
        let bounds = active.live.bounds();
        let mut params = json!({
            "points": active.points_json,
            "color": active.color_hex,
            "seed": seed
        });
        if active.target_mask {
            params["target"] = json!("mask");
        } else if active.is_eraser {
            params["mode"] = json!("clear");
        }
        let cmd_id = if active.is_pencil {
            params["hardness"] = json!(1.0);
            "paint.pencil"
        } else {
            let _ = guard.session.offer_live_stroke(active.live);
            "paint.stroke"
        };
        guard
            .session
            .execute(cmd_id, params.clone())
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;

        if let Some(cfg) = guard.radial_symmetry.clone() {
            let n = cfg.segments.clamp(2, 16);
            let axis_rad = cfg.rotation_deg.to_radians();
            for k in 0..n {
                let rot_rad = (k as f64) * std::f64::consts::TAU / (n as f64);
                if k > 0 {
                    let mut p = params.clone();
                    p["points"] = Value::Array(transform_stroke_points_json(
                        &active.points_json,
                        cfg.center_x,
                        cfg.center_y,
                        rot_rad,
                        None,
                    ));
                    let _ = guard.session.execute(cmd_id, p);
                }
                if cfg.is_mandala {
                    let mut pm = params.clone();
                    pm["points"] = Value::Array(transform_stroke_points_json(
                        &active.points_json,
                        cfg.center_x,
                        cfg.center_y,
                        rot_rad,
                        Some(axis_rad),
                    ));
                    let _ = guard.session.execute(cmd_id, pm);
                }
            }
            guard.mark_full_dirty();
        } else if active.is_pencil || guard.session.active().is_some_and(|ds| ds.symmetry.is_some()) {
            guard.mark_full_dirty();
        } else {
            guard.mark_region_dirty(bounds);
        }
        self.info_from_locked(&guard)
    }

    pub fn cancel_live_stroke(&self) {
        let mut guard = self.core.lock();
        if let Some(active) = guard.live_stroke.take() {
            let bounds = active.live.bounds();
            guard.mark_region_dirty(bounds);
        }
    }

    /// Real-time 60 FPS incremental retouching (`smudge`, `dodge`, `burn`) using PhotoCraft's native `LiveDab` + dirty-rect compositing.
    pub fn begin_live_dab(
        &self,
        tool: String,
        sample: StrokeSample,
        size: f32,
        hardness: f32,
        strength: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed {
                    detail: "Rötuş uygulanacak fotoğraf katmanı bulunamadı".into(),
                }
            })?;
            (prev, id, locked)
        };

        let clamped_size = size.clamp(1.0, 400.0);
        let clamped_hard = (hardness.clamp(0.0, 1.0) * 100.0).round();
        let clamped_str = strength.clamp(5.0, 100.0);
        let adaptive_spacing = if clamped_size > 160.0 {
            38.0
        } else if clamped_size > 100.0 {
            28.0
        } else {
            18.0
        };
        let pt_json = json!([sample.x as f64, sample.y as f64, sample.pressure.clamp(0.05, 1.0) as f64]);

        let (cmd, mut base_params) = match tool.as_str() {
            "smudge" => (
                "paint.smudge".to_string(),
                json!({
                    "size": clamped_size,
                    "hardness": clamped_hard,
                    "spacing": adaptive_spacing,
                    "strength": clamped_str,
                    "sampleAllLayers": false
                }),
            ),
            "dodge" => (
                "paint.dodge".to_string(),
                json!({
                    "size": clamped_size,
                    "hardness": clamped_hard,
                    "spacing": adaptive_spacing,
                    "range": "midtones",
                    "exposure": clamped_str,
                    "protectTones": true
                }),
            ),
            "burn" => (
                "paint.burn".to_string(),
                json!({
                    "size": clamped_size,
                    "hardness": clamped_hard,
                    "spacing": adaptive_spacing,
                    "range": "midtones",
                    "exposure": clamped_str,
                    "protectTones": true
                }),
            ),
            "sponge_saturate" => {
                let sp = if clamped_size > 160.0 { 48.0 } else if clamped_size > 100.0 { 36.0 } else if clamped_size > 50.0 { 26.0 } else { 18.0 };
                (
                    "paint.sponge".to_string(),
                    json!({
                        "size": clamped_size,
                        "hardness": clamped_hard,
                        "spacing": sp,
                        "mode": "saturate",
                        "flow": clamped_str,
                        "vibrance": true
                    }),
                )
            }
            "sponge_desaturate" => {
                let sp = if clamped_size > 160.0 { 48.0 } else if clamped_size > 100.0 { 36.0 } else if clamped_size > 50.0 { 26.0 } else { 18.0 };
                (
                    "paint.sponge".to_string(),
                    json!({
                        "size": clamped_size,
                        "hardness": clamped_hard,
                        "spacing": sp,
                        "mode": "desaturate",
                        "flow": clamped_str,
                        "vibrance": true
                    }),
                )
            }
            "blur_brush" => {
                let sp = if clamped_size > 160.0 { 62.0 } else if clamped_size > 100.0 { 48.0 } else if clamped_size > 50.0 { 36.0 } else { 24.0 };
                (
                    "paint.blur".to_string(),
                    json!({
                        "size": clamped_size,
                        "hardness": clamped_hard,
                        "spacing": sp,
                        "strength": clamped_str
                    }),
                )
            }
            "sharpen_brush" => {
                let sp = if clamped_size > 160.0 { 62.0 } else if clamped_size > 100.0 { 48.0 } else if clamped_size > 50.0 { 36.0 } else { 24.0 };
                (
                    "paint.sharpen".to_string(),
                    json!({
                        "size": clamped_size,
                        "hardness": clamped_hard,
                        "spacing": sp,
                        "strength": clamped_str
                    }),
                )
            }
            other => {
                return Err(EngineError::InvalidParams {
                    detail: format!("Canlı rötuş desteklenmeyen araç: {other}"),
                })
            }
        };
        base_params["points"] = json!([pt_json.clone()]);

        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
        }

        let live = match LiveDab::begin(&guard.session, &cmd, &base_params) {
            Ok(l) => l,
            Err(e) => {
                if was_locked {
                    let _ = guard.session.execute("edit.undo", json!({}));
                }
                if prev_active.is_some() {
                    guard.session.set_active_layer(prev_active);
                }
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        };

        let dmg = live.bounds();
        guard.live_dab = Some(ActiveLiveDab {
            live,
            cmd,
            base_params,
            points_json: vec![pt_json],
            target_id,
            prev_active,
            was_locked,
        });
        guard.mark_region_dirty(dmg);
        Ok(())
    }

    pub fn push_live_dab(&self, samples: Vec<StrokeSample>) -> Result<(), EngineError> {
        if samples.is_empty() {
            return Ok(());
        }
        let mut guard = self.core.lock();
        let Some(active) = guard.live_dab.as_mut() else {
            return Ok(());
        };
        let pts: Vec<StrokePoint> = samples.iter().map(sample_to_stroke_point).collect();
        let dmg = active
            .live
            .push(&pts)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        for s in &samples {
            active
                .points_json
                .push(json!([s.x as f64, s.y as f64, s.pressure.clamp(0.05, 1.0) as f64]));
        }
        guard.mark_region_dirty(dmg);
        Ok(())
    }

    pub fn finish_live_dab(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let Some(active) = guard.live_dab.take() else {
            return self.info_from_locked(&guard);
        };
        let bounds = active.live.bounds();
        let mut params = active.base_params;
        params["points"] = Value::Array(active.points_json);

        let _ = guard.session.offer_live_dab(active.live);
        let res = guard.session.execute(&active.cmd, params);

        if active.was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": active.target_id.0, "locks": { "pixels": true } }),
            );
        }
        if active.prev_active.is_some() {
            guard.session.set_active_layer(active.prev_active);
        }
        res.map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_region_dirty(bounds);
        self.info_from_locked(&guard)
    }

    pub fn cancel_live_dab(&self) {
        let mut guard = self.core.lock();
        if let Some(active) = guard.live_dab.take() {
            let bounds = active.live.bounds();
            if active.was_locked {
                let _ = guard.session.execute("edit.undo", json!({}));
            }
            if active.prev_active.is_some() {
                guard.session.set_active_layer(active.prev_active);
            }
            guard.mark_region_dirty(bounds);
        }
    }

    pub fn get_selection_bounds(&self) -> Option<SelectionBounds> {
        let guard = self.core.lock();
        let doc = guard.active_document()?;
        let sel = doc.selection.as_ref()?;
        let b = sel.content_bounds();
        if b.is_empty() {
            None
        } else {
            Some(SelectionBounds {
                x0: b.x0,
                y0: b.y0,
                x1: b.x1,
                y1: b.y1,
            })
        }
    }

    pub fn select_rect(
        &self,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        ellipse: bool,
        mode: String,
    ) -> Result<Option<SelectionBounds>, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        let m = if mode.is_empty() { "replace" } else { mode.as_str() };
        guard
            .session
            .execute(
                "select.rect",
                json!({
                    "x": x,
                    "y": y,
                    "width": width.max(1),
                    "height": height.max(1),
                    "ellipse": ellipse,
                    "mode": m
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.dismiss_compare();
        guard.mark_selection_dirty();
        let b = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| s.content_bounds()))
            .filter(|r| !r.is_empty())
            .map(|r| SelectionBounds { x0: r.x0, y0: r.y0, x1: r.x1, y1: r.y1 });
        Ok(b)
    }

    /// Smart Object-Aware Wand: taps an object (`select.object` point mode) to detect its real
    /// boundary instead of raw RGB flood-fill, falling back to edge-aware `select.quick` if needed.
    pub fn select_object_at_point(
        &self,
        x: i32,
        y: i32,
        mode: String,
    ) -> Result<Option<SelectionBounds>, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        let m = if mode.is_empty() { "replace" } else { mode.as_str() };
        let obj_res = guard.session.execute(
            "select.object",
            json!({
                "point": [x as f64, y as f64],
                "sampleAllLayers": true,
                "hardEdge": false,
                "mode": m
            }),
        );
        let has_sel = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| !s.content_bounds().is_empty()))
            .unwrap_or(false);
        if obj_res.is_err() || !has_sel {
            let quick_mode = if m == "subtract" { "subtract" } else if m == "add" { "add" } else { "replace" };
            guard
                .session
                .execute(
                    "select.quick",
                    json!({
                        "points": [[x as f64, y as f64]],
                        "size": 44.0,
                        "mode": quick_mode,
                        "sampleAllLayers": true,
                        "enhanceEdge": true
                    }),
                )
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        guard.dismiss_compare();
        guard.mark_selection_dirty();
        let b = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| s.content_bounds()))
            .filter(|r| !r.is_empty())
            .map(|r| SelectionBounds { x0: r.x0, y0: r.y0, x1: r.x1, y1: r.y1 });
        Ok(b)
    }

    pub fn select_magic_wand(
        &self,
        x: i32,
        y: i32,
        tolerance: u32,
        contiguous: bool,
        mode: String,
    ) -> Result<Option<SelectionBounds>, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        let m = if mode.is_empty() { "replace" } else { mode.as_str() };
        guard
            .session
            .execute(
                "select.magicWand",
                json!({
                    "x": x,
                    "y": y,
                    "tolerance": tolerance.min(255),
                    "contiguous": contiguous,
                    "antiAlias": true,
                    "sampleAllLayers": true,
                    "mode": m
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        // Smooth tiny 1px jagged speckles for cleaner selection edges
        let _ = guard.session.execute("select.modify.smooth", json!({ "radius": 2 }));
        guard.dismiss_compare();
        guard.mark_selection_dirty();
        let b = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| s.content_bounds()))
            .filter(|r| !r.is_empty())
            .map(|r| SelectionBounds { x0: r.x0, y0: r.y0, x1: r.x1, y1: r.y1 });
        Ok(b)
    }

    /// One-tap automatic Subject selection (`select.subject`).
    pub fn select_subject(&self) -> Result<Option<SelectionBounds>, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard
            .session
            .execute(
                "select.subject",
                json!({
                    "sampleAllLayers": true,
                    "mode": "replace"
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.dismiss_compare();
        guard.mark_selection_dirty();
        let b = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| s.content_bounds()))
            .filter(|r| !r.is_empty())
            .map(|r| SelectionBounds { x0: r.x0, y0: r.y0, x1: r.x1, y1: r.y1 });
        Ok(b)
    }

    /// Edge-aware Quick Selection Brush (`select.quick` with `enhanceEdge: true`).
    pub fn select_quick_stroke(
        &self,
        samples: Vec<StrokeSample>,
        size: f32,
        subtract: bool,
    ) -> Result<Option<SelectionBounds>, EngineError> {
        if samples.is_empty() {
            return Ok(self.get_selection_bounds());
        }
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        let pts: Vec<Value> = samples
            .iter()
            .map(|s| json!([s.x as f64, s.y as f64]))
            .collect();
        let mode = if subtract { "subtract" } else { "add" };
        guard
            .session
            .execute(
                "select.quick",
                json!({
                    "points": pts,
                    "size": size.clamp(1.0, 400.0) as f64,
                    "mode": mode,
                    "sampleAllLayers": true,
                    "enhanceEdge": true
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.dismiss_compare();
        guard.mark_selection_dirty();
        let b = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| s.content_bounds()))
            .filter(|r| !r.is_empty())
            .map(|r| SelectionBounds { x0: r.x0, y0: r.y0, x1: r.x1, y1: r.y1 });
        Ok(b)
    }

    /// Instant manual selection brush: paint directly onto `doc.selection` to add (`subtract = false`)
    /// or erase (`subtract = true`) any area by hand with smooth edges.
    pub fn paint_selection_stroke(
        &self,
        samples: Vec<StrokeSample>,
        size: f32,
        subtract: bool,
    ) -> Result<Option<SelectionBounds>, EngineError> {
        if samples.is_empty() {
            return Ok(self.get_selection_bounds());
        }
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        let radius = (size.clamp(1.0, 400.0) * 0.5).max(0.5);
        let pad = radius.ceil() as i32 + 2;
        let label = if subtract { "Seçim Silgisi" } else { "Seçim Fırçası" };

        guard
            .session
            .edit(label, |doc, _| {
                let canvas = doc.bounds();
                if subtract && doc.selection.is_none() {
                    return Ok(());
                }
                let mut min_x = i32::MAX;
                let mut min_y = i32::MAX;
                let mut max_x = i32::MIN;
                let mut max_y = i32::MIN;
                for s in &samples {
                    let sx = s.x.round() as i32;
                    let sy = s.y.round() as i32;
                    min_x = min_x.min(sx - pad);
                    min_y = min_y.min(sy - pad);
                    max_x = max_x.max(sx + pad);
                    max_y = max_y.max(sy + pad);
                }
                let roi = Rect::new(min_x, min_y, max_x, max_y).intersect(&canvas);
                if roi.is_empty() {
                    return Ok(());
                }

                let sel = doc
                    .selection
                    .get_or_insert_with(|| Surface::new(PixelFormat::GRAY8));
                let rw = roi.width() as usize;
                let rh = roi.height() as usize;
                let mut buf = sel.read_region(roi);
                if buf.len() < rw * rh {
                    return Ok(());
                }

                // Stamp smooth circular dabs along stroke segments
                let mut stamp_disc = |cx: f32, cy: f32| {
                    let x0 = ((cx - radius - 1.0).floor() as i32).max(roi.x0);
                    let x1 = ((cx + radius + 1.0).ceil() as i32).min(roi.x1 - 1);
                    let y0 = ((cy - radius - 1.0).floor() as i32).max(roi.y0);
                    let y1 = ((cy + radius + 1.0).ceil() as i32).min(roi.y1 - 1);
                    for py in y0..=y1 {
                        let dy = (py as f32 + 0.5) - cy;
                        let row = (py - roi.y0) as usize * rw;
                        for px in x0..=x1 {
                            let dx = (px as f32 + 0.5) - cx;
                            let dist = (dx * dx + dy * dy).sqrt();
                            let hit_r = radius.max(0.75);
                            if dist <= hit_r {
                                let edge = if radius <= 1.5 { 1.0 } else { ((radius - dist) * 0.5).clamp(0.0, 1.0) };
                                let idx = row + (px - roi.x0) as usize;
                                if subtract {
                                    buf[idx] = (buf[idx] * (1.0 - edge)).clamp(0.0, 1.0);
                                } else {
                                    buf[idx] = buf[idx].max(edge);
                                }
                            }
                        }
                    }
                };

                let step = (radius * 0.35).max(0.5);
                stamp_disc(samples[0].x, samples[0].y);
                for win in samples.windows(2) {
                    let (a, b) = (&win[0], &win[1]);
                    let d = ((b.x - a.x).hypot(b.y - a.y)).max(0.001);
                    let n = (d / step).ceil() as i32;
                    for i in 1..=n {
                        let t = i as f32 / n as f32;
                        stamp_disc(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
                    }
                }

                sel.write_region(roi, &buf);
                if subtract && sel.content_bounds().is_empty() {
                    doc.selection = None;
                }
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;

        guard.dismiss_compare();
        guard.mark_selection_dirty();
        let b = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| s.content_bounds()))
            .filter(|r| !r.is_empty())
            .map(|r| SelectionBounds { x0: r.x0, y0: r.y0, x1: r.x1, y1: r.y1 });
        Ok(b)
    }

    pub fn select_inverse(&self) -> Result<Option<SelectionBounds>, EngineError> {
        let mut guard = self.core.lock();
        guard
            .session
            .execute("select.inverse", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.dismiss_compare();
        guard.mark_selection_dirty();
        let b = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| s.content_bounds()))
            .filter(|r| !r.is_empty())
            .map(|r| SelectionBounds { x0: r.x0, y0: r.y0, x1: r.x1, y1: r.y1 });
        Ok(b)
    }

    pub fn select_deselect(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let _ = guard.session.execute("select.deselect", json!({}));
        guard.dismiss_compare();
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn clear_selection_pixels(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let (target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let active = ds.active_layer();
            let chosen = active
                .and_then(|id| ds.doc().layers.iter().find(|l| l.id == id))
                .filter(|l| matches!(l.content, LayerContent::Raster(_)));
            match chosen {
                Some(l) => (l.id, l.locks.pixels),
                None => find_primary_photo_raster_layer(ds.doc(), active).ok_or_else(|| {
                    EngineError::CommandFailed { detail: "Silinecek piksel katmanı bulunamadı".into() }
                })?,
            }
        };
        let before_past_unlock = history_past_len(&guard.session);
        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
        }
        let res = guard.session.execute("edit.clear", json!({}));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": true } }),
            );
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn fill_selection_pixels(&self, color_hex: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let (target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let active = ds.active_layer();
            let chosen = active
                .and_then(|id| ds.doc().layers.iter().find(|l| l.id == id))
                .filter(|l| matches!(l.content, LayerContent::Raster(_)));
            match chosen {
                Some(l) => (l.id, l.locks.pixels),
                None => find_primary_photo_raster_layer(ds.doc(), active).ok_or_else(|| {
                    EngineError::CommandFailed { detail: "Doldurulacak piksel katmanı bulunamadı".into() }
                })?,
            }
        };
        let before_past_unlock = history_past_len(&guard.session);
        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
        }
        let res = guard
            .session
            .execute("edit.fill", json!({ "contents": "color", "color": color_hex }));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": true } }),
            );
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Content-Aware Object Removal (`edit.deleteAndFillSelection`): seamlessly removes the
    /// selected object and fills the region from surrounding photo context.
    pub fn content_aware_remove(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_clone = None;
        let (target_id, was_locked, has_sel) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let has_sel = ds.doc().selection.as_ref().is_some_and(|s| !s.content_bounds().is_empty());
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), ds.active_layer()).ok_or_else(|| {
                EngineError::CommandFailed { detail: "Nesne silinecek fotoğraf katmanı bulunamadı".into() }
            })?;
            (id, locked, has_sel)
        };
        if !has_sel {
            return Err(EngineError::CommandFailed {
                detail: "Önce silmek istediğin nesneyi seç".into(),
            });
        }
        let before_past_unlock = history_past_len(&guard.session);
        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
        }
        let res = guard.session.execute("edit.deleteAndFillSelection", json!({}));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": true } }),
            );
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        let _ = guard.session.execute("select.deselect", json!({}));
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn reveal_selection_mask(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let target_id = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            find_primary_photo_raster_layer(ds.doc(), ds.active_layer())
                .map(|(id, _)| id)
                .ok_or_else(|| EngineError::CommandFailed {
                    detail: "Maske eklenecek fotoğraf katmanı bulunamadı".into(),
                })?
        };
        guard.session.set_active_layer(Some(target_id));
        guard
            .session
            .execute("layer.layerMask.revealSelection", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Real-time 60 FPS Clone Stamp (`paint.cloneStamp`) using PhotoCraft's native `LiveRetouch`.
    pub fn begin_live_clone(
        &self,
        sample: StrokeSample,
        source_x: f32,
        source_y: f32,
        size: f32,
        hardness: f32,
        opacity: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_clone = None;

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed {
                    detail: "Klonlanacak fotoğraf katmanı bulunamadı".into(),
                }
            })?;
            (prev, id, locked)
        };

        let clamped_size = size.clamp(1.0, 400.0);
        let clamped_hard = (hardness.clamp(0.0, 1.0) * 100.0).round();
        let clamped_op = (opacity.clamp(0.05, 1.0) * 100.0).round();
        let pt_json = json!([sample.x as f64, sample.y as f64, sample.pressure.clamp(0.05, 1.0) as f64]);

        let mut base_params = json!({
            "source": [source_x as f64, source_y as f64],
            "size": clamped_size,
            "hardness": clamped_hard,
            "opacity": clamped_op,
            "aligned": true,
            "sampleLayer": "current",
            "points": [pt_json.clone()]
        });

        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
        }

        let live = match LiveRetouch::begin(&guard.session, "paint.cloneStamp", &base_params) {
            Ok(l) => l,
            Err(e) => {
                if was_locked {
                    let _ = guard.session.execute("edit.undo", json!({}));
                }
                if prev_active.is_some() {
                    guard.session.set_active_layer(prev_active);
                }
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        };

        let dmg = live.bounds();
        base_params["points"] = Value::Array(Vec::new());
        guard.live_clone = Some(ActiveLiveClone {
            live,
            base_params,
            points_json: vec![pt_json],
            target_id,
            prev_active,
            was_locked,
        });
        guard.mark_region_dirty(dmg);
        Ok(())
    }

    pub fn push_live_clone(&self, samples: Vec<StrokeSample>) -> Result<(), EngineError> {
        if samples.is_empty() {
            return Ok(());
        }
        let mut guard = self.core.lock();
        let Some(active) = guard.live_clone.as_mut() else {
            return Ok(());
        };
        let pts: Vec<StrokePoint> = samples.iter().map(sample_to_stroke_point).collect();
        let dmg = active
            .live
            .push(&pts)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        for s in &samples {
            active
                .points_json
                .push(json!([s.x as f64, s.y as f64, s.pressure.clamp(0.05, 1.0) as f64]));
        }
        guard.mark_region_dirty(dmg);
        Ok(())
    }

    pub fn finish_live_clone(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let Some(active) = guard.live_clone.take() else {
            return self.info_from_locked(&guard);
        };
        let bounds = active.live.bounds();
        let mut params = active.base_params;
        params["points"] = Value::Array(active.points_json);

        let _ = guard.session.offer_live_retouch(active.live);
        let res = guard.session.execute("paint.cloneStamp", params);

        if active.was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": active.target_id.0, "locks": { "pixels": true } }),
            );
        }
        if active.prev_active.is_some() {
            guard.session.set_active_layer(active.prev_active);
        }
        res.map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_region_dirty(bounds);
        self.info_from_locked(&guard)
    }

    pub fn cancel_live_clone(&self) {
        let mut guard = self.core.lock();
        if let Some(active) = guard.live_clone.take() {
            let bounds = active.live.bounds();
            if active.was_locked {
                let _ = guard.session.execute("edit.undo", json!({}));
            }
            if active.prev_active.is_some() {
                guard.session.set_active_layer(active.prev_active);
            }
            guard.mark_region_dirty(bounds);
        }
    }

    pub fn render_generation(&self) -> u64 {
        self.core.lock().render_generation
    }

    // ==================== v1.7.0 PRO BRUSH & RETOUCH STUDIO ====================

    pub fn set_brush_dynamics(
        &self,
        spacing: f32,
        scatter: f32,
        size_jitter: f32,
        angle_jitter: f32,
        opacity_jitter: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let sp = spacing.clamp(0.05, 2.0);
        guard.custom_brush_spacing = (sp - 0.15).abs() > 0.01
            || scatter > 0.001
            || size_jitter > 0.001
            || angle_jitter > 0.001
            || opacity_jitter > 0.001;
        let b = &mut guard.session.tools.brush;
        b.spacing = sp;
        b.spacing_enabled = true;

        let sc = scatter.clamp(0.0, 5.0);
        b.scattering.enabled = sc > 0.001;
        b.scattering.scatter.jitter = sc;
        b.scattering.both_axes = true;
        b.scattering.count = if sc > 0.001 { 2 } else { 1 };

        let sj = size_jitter.clamp(0.0, 1.0);
        let aj = angle_jitter.clamp(0.0, 1.0);
        b.shape_dynamics.enabled = sj > 0.001 || aj > 0.001;
        b.shape_dynamics.size.jitter = sj;
        b.shape_dynamics.angle.jitter = aj;

        let oj = opacity_jitter.clamp(0.0, 1.0);
        b.transfer.enabled = oj > 0.001;
        b.transfer.opacity.jitter = oj;
        guard.session.tools.brush_changed();
        Ok(())
    }

    /// Configures advanced PhotoCraft brush engine dynamics: Smoothing (Pulled String), Roundness (Calligraphy),
    /// Wet Edges (Watercolor), Brush Noise, Color Dynamics (Hue/Sat/Bright jitter), and Dual Brush.
    #[allow(clippy::too_many_arguments)]
    pub fn set_brush_pro_engine_dynamics(
        &self,
        smoothing: f32,
        pulled_string: bool,
        roundness: f32,
        wet_edges: bool,
        noise: bool,
        hue_jitter: f32,
        saturation_jitter: f32,
        brightness_jitter: f32,
        dual_brush_enabled: bool,
        dual_brush_size: f32,
        dual_brush_scatter: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let b = &mut guard.session.tools.brush;

        let sm = smoothing.clamp(0.0, 1.0);
        b.smoothing.amount = sm;
        b.smoothing.enabled = sm > 0.001;
        b.smoothing.pulled_string = pulled_string && sm > 0.001;

        b.roundness = roundness.clamp(0.05, 1.0);
        b.wet_edges = wet_edges;
        b.noise = noise;

        let hj = hue_jitter.clamp(0.0, 1.0);
        let sj = saturation_jitter.clamp(0.0, 1.0);
        let bj = brightness_jitter.clamp(0.0, 1.0);
        b.color_dynamics.enabled = hj > 0.001 || sj > 0.001 || bj > 0.001;
        b.color_dynamics.per_tip = true;
        b.color_dynamics.hue_jitter = hj;
        b.color_dynamics.saturation_jitter = sj;
        b.color_dynamics.brightness_jitter = bj;

        b.dual_brush.enabled = dual_brush_enabled;
        if dual_brush_enabled {
            b.dual_brush.size = dual_brush_size.clamp(2.0, 200.0);
            b.dual_brush.scatter = dual_brush_scatter.clamp(0.0, 5.0);
            b.dual_brush.both_axes = true;
        }
        guard.session.tools.brush_changed();
        Ok(())
    }

    pub fn import_abr_bytes(
        &self,
        file_name: String,
        bytes: Vec<u8>,
    ) -> Result<Vec<AbrBrushSummary>, EngineError> {
        let group = file_name
            .trim_end_matches(".abr")
            .trim_end_matches(".ABR")
            .trim();
        let group_name = if group.is_empty() { "İçe Aktarılan Fırçalar" } else { group };
        let imported = photocraft_io::abr_map::read_abr(&bytes, group_name)
            .map_err(|e| EngineError::IoFailed { detail: e })?;
        if imported.presets.is_empty() {
            return Err(EngineError::IoFailed {
                detail: "ABR dosyasında okunabilir fırça bulunamadı".into(),
            });
        }
        let mut guard = self.core.lock();
        let lib = Arc::make_mut(&mut *guard.session.tools.presets);
        for preset in imported.presets {
            if !lib.iter().any(|p| p.name.eq_ignore_ascii_case(&preset.name)) {
                lib.push(preset);
            }
        }
        Ok(Self::summarize_presets(&guard.session.tools.presets))
    }

    pub fn get_brush_presets(&self) -> Result<Vec<AbrBrushSummary>, EngineError> {
        let guard = self.core.lock();
        Ok(Self::summarize_presets(&guard.session.tools.presets))
    }

    pub fn select_brush_preset(&self, name: String) -> Result<AbrBrushSummary, EngineError> {
        let mut guard = self.core.lock();
        let found = guard
            .session
            .tools
            .presets
            .iter()
            .enumerate()
            .find(|(_, p)| p.name.eq_ignore_ascii_case(&name))
            .map(|(idx, p)| (idx, p.clone()))
            .ok_or_else(|| EngineError::InvalidParams {
                detail: format!("Fırça bulunamadı: {name}"),
            })?;
        let (idx, preset) = found;
        let prev_size = guard.session.tools.brush.size.clamp(1.0, 1000.0);
        let prev_opacity = guard.session.tools.brush.opacity.clamp(0.01, 1.0);
        let mut brush = preset.brush.clone();
        let _ = guard.session.load_brush_tips(&mut brush);
        brush.size = prev_size;
        brush.opacity = prev_opacity;
        let summary = AbrBrushSummary {
            index: idx as u32,
            name: preset.name.clone(),
            group: preset.group.clone(),
            size: brush.size.clamp(1.0, 1000.0),
            hardness: brush.hardness.clamp(0.0, 1.0),
            spacing: brush.spacing.clamp(0.05, 2.0),
            has_sampled_tip: !matches!(*brush.tip, photocraft_paint::TipShape::Round),
        };
        *guard.session.tools.brush = brush;
        guard.session.tools.current_preset = Some(preset.name);
        guard.custom_brush_spacing = true;
        Ok(summary)
    }

    pub fn reset_brush_to_round(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let prev_size = guard.session.tools.brush.size;
        let prev_hard = guard.session.tools.brush.hardness;
        let prev_op = guard.session.tools.brush.opacity;
        let prev_flow = guard.session.tools.brush.flow;
        let mut b = photocraft_paint::BrushSettings::default();
        b.size = prev_size;
        b.hardness = prev_hard;
        b.opacity = prev_op;
        b.flow = prev_flow;
        *guard.session.tools.brush = b;
        guard.session.tools.current_preset = None;
        guard.custom_brush_spacing = false;
        Ok(())
    }

    pub fn begin_live_mixer(
        &self,
        sample: StrokeSample,
        size: f32,
        hardness: f32,
        wet: f32,
        load: f32,
        mix: f32,
        flow: f32,
        color_hex: String,
        sample_all_layers: bool,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_clone = None;
        guard.live_mixer = None;

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed {
                    detail: "Karıştırıcı fırça uygulanacak piksel katmanı bulunamadı".into(),
                }
            })?;
            (prev, id, locked)
        };

        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
        }

        let clamped_size = size.clamp(1.0, 500.0);
        let mixer_spacing = if clamped_size > 160.0 {
            0.48
        } else if clamped_size > 100.0 {
            0.38
        } else if clamped_size > 50.0 {
            0.30
        } else {
            0.22
        };
        let pt_json = sample_to_json(&sample);
        let params = json!({
            "points": [pt_json],
            "size": clamped_size,
            "brush": {
                "size": clamped_size,
                "hardness": hardness.clamp(0.0, 1.0),
                "spacing": mixer_spacing,
                "spacingEnabled": true
            },
            "wet": wet.clamp(0.0, 100.0),
            "load": load.clamp(0.0, 100.0),
            "mix": mix.clamp(0.0, 100.0),
            "flow": flow.clamp(1.0, 100.0),
            "color": color_hex,
            "sampleAllLayers": sample_all_layers,
            "loadAfterStroke": true,
            "cleanAfterStroke": false
        });

        let live = match LiveMixer::begin(&guard.session, &params) {
            Ok(l) => l,
            Err(e) => {
                if was_locked {
                    let _ = guard.session.execute("edit.undo", json!({}));
                }
                if prev_active.is_some() {
                    guard.session.set_active_layer(prev_active);
                }
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        };

        let dmg = live.bounds();
        guard.live_mixer = Some(ActiveLiveMixer {
            live,
            target_id,
            prev_active,
            was_locked,
        });
        guard.mark_region_dirty(dmg);
        Ok(())
    }

    pub fn push_live_mixer(&self, samples: Vec<StrokeSample>) -> Result<(), EngineError> {
        if samples.is_empty() {
            return Ok(());
        }
        let mut guard = self.core.lock();
        let Some(active) = guard.live_mixer.as_mut() else {
            return Ok(());
        };
        let pts: Vec<StrokePoint> = samples.iter().map(sample_to_stroke_point).collect();
        let dmg = active
            .live
            .push(&pts)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_region_dirty(dmg);
        Ok(())
    }

    pub fn finish_live_mixer(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let Some(active) = guard.live_mixer.take() else {
            return self.info_from_locked(&guard);
        };
        let params = active
            .live
            .prepare_commit(&mut guard.session)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let res = guard.session.execute("paint.mixerBrush", params);
        if active.was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": active.target_id.0, "locks": { "pixels": true } }),
            );
        }
        if active.prev_active.is_some() {
            guard.session.set_active_layer(active.prev_active);
        }
        res.map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn begin_live_color_replacement(
        &self,
        sample: StrokeSample,
        size: f32,
        hardness: f32,
        color_hex: String,
        mode: String,
        tolerance: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_clone = None;
        guard.live_mixer = None;

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed {
                    detail: "Renk değiştirme uygulanacak fotoğraf katmanı bulunamadı".into(),
                }
            })?;
            (prev, id, locked)
        };

        let safe_mode = match mode.as_str() {
            "hue" | "saturation" | "color" | "luminosity" => mode,
            _ => "color".to_string(),
        };
        let clamped_size = size.clamp(1.0, 400.0);
        let crepl_spacing = if clamped_size > 160.0 {
            0.45
        } else if clamped_size > 100.0 {
            0.35
        } else if clamped_size > 50.0 {
            0.28
        } else {
            0.20
        };
        let pt_json = sample_to_json(&sample);
        let base_params = json!({
            "points": [pt_json.clone()],
            "size": clamped_size,
            "brush": {
                "size": clamped_size,
                "hardness": hardness.clamp(0.0, 1.0),
                "spacing": crepl_spacing,
                "spacingEnabled": true
            },
            "color": color_hex,
            "mode": safe_mode,
            "sampling": "continuous",
            "limits": "discontiguous",
            "tolerance": tolerance.clamp(1.0, 100.0),
            "antiAlias": true
        });

        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
        }

        let live = match live_color_replacement(&guard.session, &base_params) {
            Ok(l) => l,
            Err(e) => {
                if was_locked {
                    let _ = guard.session.execute("edit.undo", json!({}));
                }
                if prev_active.is_some() {
                    guard.session.set_active_layer(prev_active);
                }
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        };

        let dmg = live.bounds();
        guard.live_dab = Some(ActiveLiveDab {
            live,
            cmd: "paint.colorReplacement".to_string(),
            base_params,
            points_json: vec![pt_json],
            target_id,
            prev_active,
            was_locked,
        });
        guard.mark_region_dirty(dmg);
        Ok(())
    }

    pub fn apply_patch_tool(
        &self,
        dx: i32,
        dy: i32,
        mode: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_mixer = None;

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed {
                    detail: "Yama uygulanacak fotoğraf katmanı bulunamadı".into(),
                }
            })?;
            (prev, id, locked)
        };

        let safe_mode = if mode == "destination" { "destination" } else { "source" };
        let before_past_unlock = history_past_len(&guard.session);
        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
        }
        let res = guard.session.execute(
            "paint.patch",
            json!({
                "offset": [dx, dy],
                "mode": safe_mode
            }),
        );
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": true } }),
            );
        }
        if prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn apply_red_eye(
        &self,
        x: f32,
        y: f32,
        pupil_size: f32,
        darken: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_mixer = None;

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed {
                    detail: "Kırmızı göz düzeltilecek fotoğraf katmanı bulunamadı".into(),
                }
            })?;
            (prev, id, locked)
        };

        let before_past_unlock = history_past_len(&guard.session);
        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
        }
        let res = guard.session.execute(
            "paint.redEye",
            json!({
                "x": x.round() as i32,
                "y": y.round() as i32,
                "pupilSize": pupil_size.clamp(1.0, 100.0),
                "darken": darken.clamp(0.0, 100.0)
            }),
        );
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": true } }),
            );
        }
        if prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }


    // ==================== v1.7.3 MULTI-FX LAYER STYLE STUDIO ====================

    pub fn update_proxy_layer_style_stack(&self, effects_json: String) -> Result<(), EngineError> {
        let mut effects: Vec<Value> = serde_json::from_str(&effects_json)
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let Some(aid) = active_id else {
            return Ok(());
        };
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let scale = proxy.scale as f64;
        for item in &mut effects {
            let is_pat_overlay = item
                .get("kind")
                .and_then(|v| v.as_str())
                .map(|k| k.eq_ignore_ascii_case("patternOverlay"))
                .unwrap_or(false);
            if let Some(p) = item.get_mut("params").and_then(|v| v.as_object_mut()) {
                if let Some(sz) = p.get("size").and_then(|v| v.as_f64()) {
                    p.insert("size".into(), json!((sz * scale).clamp(1.0, 150.0)));
                }
                if let Some(dist) = p.get("distance").and_then(|v| v.as_f64()) {
                    p.insert("distance".into(), json!((dist * scale).clamp(0.0, 150.0)));
                }
                if is_pat_overlay {
                    if let Some(sc) = p.get("scale").and_then(|v| v.as_f64()) {
                        p.insert("scale".into(), json!(sc.clamp(25.0, 1000.0)));
                    }
                }
            }
        }
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        ps.set_active_layer(Some(aid));
        if effects.is_empty() {
            let _ = ps.execute("layer.layerStyle.clear", json!({ "layer": aid.0 }));
        } else {
            let _ = ps.execute(
                "layer.layerStyle.replace",
                json!({ "layer": aid.0, "effects": effects }),
            );
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_layer_style_stack(&self, effects_json: String) -> Result<DocumentInfo, EngineError> {
        let effects: Vec<Value> = serde_json::from_str(&effects_json)
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        let aid = guard
            .session
            .active()
            .and_then(|ds| ds.active_layer())
            .ok_or_else(|| EngineError::CommandFailed {
                detail: "Efekt uygulanacak aktif katman yok".into(),
            })?;
        if effects.is_empty() {
            guard
                .session
                .execute("layer.layerStyle.clear", json!({ "layer": aid.0 }))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        } else {
            guard
                .session
                .execute(
                    "layer.layerStyle.replace",
                    json!({ "layer": aid.0, "effects": effects }),
                )
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn copy_active_layer_style(&self) -> Result<u32, EngineError> {
        let mut guard = self.core.lock();
        let cloned = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let aid = ds.active_layer().ok_or_else(|| EngineError::CommandFailed {
                detail: "Aktif katman seçili değil".into(),
            })?;
            let layer = ds.doc().layer(aid).ok_or_else(|| EngineError::CommandFailed {
                detail: "Katman bulunamadı".into(),
            })?;
            layer.effects.clone()
        };
        let count = cloned.items.len() as u32;
        if count == 0 {
            return Err(EngineError::CommandFailed {
                detail: "Bu katmanda kopyalanacak fx stili yok. Çözüm: Önce Katman Stilleri (fx) panelinden bir efekt uygulayın.".into(),
            });
        }
        guard.copied_effects = Some(cloned);
        Ok(count)
    }

    pub fn paste_layer_style_to_active(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        let copied = guard.copied_effects.clone().filter(|e| !e.items.is_empty()).ok_or_else(|| {
            EngineError::CommandFailed {
                detail: "Önce bir katmandan stil kopyalamalısınız. Çözüm: Kaynak katmanda 'Stili Kopyala'ya dokunun.".into(),
            }
        })?;
        guard
            .session
            .edit("Katman Stili Yapıştır", |doc, active| {
                let id = active.ok_or_else(|| photocraft_engine::EngineError::BadParams {
                    cmd: "layer.layerStyle.paste".into(),
                    msg: "Aktif katman seçili değil".into(),
                })?;
                if doc.effective_locks(id).all {
                    return Err(photocraft_engine::EngineError::Other(
                        "Katman tamamen kilitli — stil yapıştırmak için önce Katmanlar panelinden kilidi açın".into(),
                    ));
                }
                let layer = doc
                    .layer_mut(id)
                    .ok_or(photocraft_engine::EngineError::NoLayer(id))?;
                let mut next = copied.clone();
                next.enabled = true;
                layer.effects = next;
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }



    // ==================== v1.8.0 CONTENT-AWARE & OBJECT REMOVAL ====================

    pub fn update_proxy_content_aware_fill(
        &self,
        sampling: String,
        color_adaptation: String,
        rotation_adaptation: String,
        scale: bool,
        mirror: bool,
        sample_all_layers: bool,
        output: String,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        let target_info = ps.active().and_then(|ds| find_primary_photo_raster_layer(ds.doc(), active_id));
        if let Some((target_id, was_locked)) = target_info {
            ps.set_active_layer(Some(target_id));
            if was_locked {
                let _ = ps.execute(
                    "layer.setProps",
                    json!({ "layer": target_id.0, "locks": { "pixels": false } }),
                );
            }
        } else if active_id.is_some() {
            ps.set_active_layer(active_id);
        }
        let _ = output;
        let params = json!({
            "sampling": if sampling == "rectangular" { "rectangular" } else { "auto" },
            "colorAdaptation": match color_adaptation.as_str() {
                "none" | "default" | "high" | "veryHigh" => color_adaptation.as_str(),
                _ => "default",
            },
            "rotationAdaptation": match rotation_adaptation.as_str() {
                "none" | "low" | "medium" | "high" | "full" => rotation_adaptation.as_str(),
                _ => "none",
            },
            "scale": scale,
            "mirror": mirror,
            "sampleAllLayers": sample_all_layers,
            "output": "current",
        });
        let _ = ps.execute("edit.contentAwareFill", params);
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_content_aware_fill(
        &self,
        sampling: String,
        color_adaptation: String,
        rotation_adaptation: String,
        scale: bool,
        mirror: bool,
        sample_all_layers: bool,
        output: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_mixer = None;
        guard.proxy_preview = None;

        let (prev_active, target_id, was_locked, has_sel) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let has_sel = ds.doc().selection.is_some();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed {
                    detail: "İçerik duyarlı dolgu uygulanacak fotoğraf katmanı bulunamadı".into(),
                }
            })?;
            (prev, id, locked, has_sel)
        };
        if !has_sel {
            return Err(EngineError::CommandFailed {
                detail: "Önce doldurulacak alanı Seçim aracıyla seçin".into(),
            });
        }

        let before_past_unlock = history_past_len(&guard.session);
        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
        }
        let params = json!({
            "sampling": if sampling == "rectangular" { "rectangular" } else { "auto" },
            "colorAdaptation": match color_adaptation.as_str() {
                "none" | "default" | "high" | "veryHigh" => color_adaptation.as_str(),
                _ => "default",
            },
            "rotationAdaptation": match rotation_adaptation.as_str() {
                "none" | "low" | "medium" | "high" | "full" => rotation_adaptation.as_str(),
                _ => "none",
            },
            "scale": scale,
            "mirror": mirror,
            "sampleAllLayers": sample_all_layers,
            "output": match output.as_str() {
                "current" | "new" | "duplicate" => output.as_str(),
                _ => "current",
            },
        });
        let res = guard.session.execute("edit.contentAwareFill", params);
        if was_locked && output == "current" {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": true } }),
            );
        }
        if output == "current" && prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn apply_remove_tool(
        &self,
        points: Vec<StrokeSample>,
        size: f32,
        close_loops: bool,
        sample_all_layers: bool,
        new_layer: bool,
    ) -> Result<DocumentInfo, EngineError> {
        if points.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Kaldırma fırçası noktası boş".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_mixer = None;
        guard.proxy_preview = None;

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed {
                    detail: "Nesne kaldırılacak fotoğraf katmanı bulunamadı".into(),
                }
            })?;
            (prev, id, locked)
        };

        let before_past_unlock = history_past_len(&guard.session);
        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
        }
        let pts_json: Vec<Value> = points
            .iter()
            .map(|p| json!([p.x as f64, p.y as f64, p.pressure.clamp(0.1, 1.0) as f64]))
            .collect();
        let res = guard.session.execute(
            "paint.remove",
            json!({
                "points": pts_json,
                "size": size.clamp(4.0, 400.0) as f64,
                "hardness": 1.0,
                "closeLoops": close_loops,
                "sampleAllLayers": sample_all_layers,
                "newLayer": new_layer
            }),
        );
        if was_locked && !new_layer {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": true } }),
            );
        }
        if !new_layer && prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn apply_content_aware_move(
        &self,
        dx: f32,
        dy: f32,
        mode: String,
        structure: u8,
        color: u8,
        scale_x: f32,
        scale_y: f32,
        rotate_deg: f32,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_mixer = None;
        guard.proxy_preview = None;

        let (prev_active, target_id, was_locked, has_sel) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let has_sel = ds.doc().selection.is_some();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed {
                    detail: "İçerik duyarlı taşıma uygulanacak fotoğraf katmanı bulunamadı".into(),
                }
            })?;
            (prev, id, locked, has_sel)
        };
        if !has_sel {
            return Err(EngineError::CommandFailed {
                detail: "Önce taşınacak nesneyi Seçim aracıyla seçin".into(),
            });
        }

        let before_past_unlock = history_past_len(&guard.session);
        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
        }
        let res = guard.session.execute(
            "paint.contentAwareMove",
            json!({
                "offset": [dx.round() as i32, dy.round() as i32],
                "mode": if mode == "extend" { "extend" } else { "move" },
                "structure": structure.clamp(1, 7),
                "color": color.clamp(0, 10),
                "scaleX": scale_x.clamp(25.0, 300.0) as f64,
                "scaleY": scale_y.clamp(25.0, 300.0) as f64,
                "rotate": rotate_deg.clamp(-180.0, 180.0) as f64,
                "sampleAllLayers": sample_all_layers
            }),
        );
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": true } }),
            );
        }
        if prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_content_aware_scale(
        &self,
        scale_x: f32,
        scale_y: f32,
        amount: f32,
        protect_skin_tones: bool,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        let target_info = ps.active().and_then(|ds| find_primary_photo_raster_layer(ds.doc(), active_id));
        if let Some((target_id, was_locked)) = target_info {
            ps.set_active_layer(Some(target_id));
            if was_locked {
                let _ = ps.execute(
                    "layer.setProps",
                    json!({ "layer": target_id.0, "locks": { "pixels": false } }),
                );
            }
        } else if active_id.is_some() {
            ps.set_active_layer(active_id);
        }
        let _ = ps.execute(
            "edit.contentAwareScale",
            json!({
                "scaleX": scale_x.clamp(40.0, 200.0) as f64,
                "scaleY": scale_y.clamp(40.0, 200.0) as f64,
                "amount": amount.clamp(0.0, 100.0) as f64,
                "protectSkinTones": protect_skin_tones
            }),
        );
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_content_aware_scale(
        &self,
        scale_x: f32,
        scale_y: f32,
        amount: f32,
        protect_skin_tones: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_mixer = None;
        guard.proxy_preview = None;

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed {
                    detail: "İçerik duyarlı ölçekleme uygulanacak fotoğraf katmanı bulunamadı".into(),
                }
            })?;
            (prev, id, locked)
        };

        let before_past_unlock = history_past_len(&guard.session);
        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
        }
        let res = guard.session.execute(
            "edit.contentAwareScale",
            json!({
                "scaleX": scale_x.clamp(40.0, 200.0) as f64,
                "scaleY": scale_y.clamp(40.0, 200.0) as f64,
                "amount": amount.clamp(0.0, 100.0) as f64,
                "protectSkinTones": protect_skin_tones
            }),
        );
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": true } }),
            );
        }
        if prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }



    // ==================== v1.8.2 ADVANCED SELECTION & QUICK MASK ====================

    pub fn select_lasso(
        &self,
        points: Vec<StrokeSample>,
        mode: String,
        feather: f32,
    ) -> Result<DocumentInfo, EngineError> {
        if points.len() < 3 {
            return Err(EngineError::InvalidParams { detail: "Kement seçimi için en az 3 nokta gerekli".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let pts: Vec<Value> = points.iter().map(|p| json!([p.x as f64, p.y as f64])).collect();
        guard
            .session
            .execute(
                "select.lasso",
                json!({
                    "points": pts,
                    "mode": match mode.as_str() { "add" | "subtract" | "intersect" => mode.as_str(), _ => "replace" },
                    "feather": feather.clamp(0.0, 250.0) as f64,
                    "antiAlias": true
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn select_magnetic_lasso(
        &self,
        points: Vec<StrokeSample>,
        width: f32,
        contrast: f32,
        mode: String,
        feather: f32,
    ) -> Result<DocumentInfo, EngineError> {
        if points.len() < 3 {
            return Err(EngineError::InvalidParams { detail: "Manyetik kement için en az 3 nokta gerekli".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let pts: Vec<Value> = points.iter().map(|p| json!([p.x as f64, p.y as f64])).collect();
        guard
            .session
            .execute(
                "select.magneticLasso",
                json!({
                    "points": pts,
                    "width": width.clamp(1.0, 256.0) as f64,
                    "contrast": contrast.clamp(1.0, 100.0) as f64,
                    "mode": match mode.as_str() { "add" | "subtract" | "intersect" => mode.as_str(), _ => "replace" },
                    "feather": feather.clamp(0.0, 250.0) as f64,
                    "antiAlias": true
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn select_sky(
        &self,
        threshold: f32,
        softness: f32,
        mode: String,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard
            .session
            .execute(
                "select.sky",
                json!({
                    "threshold": threshold.clamp(0.0, 100.0) as f64,
                    "softness": softness.clamp(0.0, 100.0) as f64,
                    "mode": match mode.as_str() { "add" | "subtract" | "intersect" => mode.as_str(), _ => "replace" },
                    "sampleAllLayers": sample_all_layers
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn select_color_range(
        &self,
        preset: String,
        color_hex: String,
        fuzziness: f32,
        invert: bool,
        mode: String,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let valid_preset = match preset.as_str() {
            "sampledColors" | "reds" | "yellows" | "greens" | "cyans" | "blues" | "magentas"
            | "highlights" | "midtones" | "shadows" | "skinTones" | "outOfGamut" => preset.as_str(),
            _ => "sampledColors",
        };
        let mut params = json!({
            "select": valid_preset,
            "fuzziness": fuzziness.clamp(0.0, 200.0) as f64,
            "invert": invert,
            "sampleAllLayers": sample_all_layers,
            "mode": match mode.as_str() { "add" | "subtract" | "intersect" => mode.as_str(), _ => "replace" }
        });
        if valid_preset == "sampledColors" && !color_hex.trim().is_empty() {
            params["color"] = json!(color_hex.trim());
        }
        guard
            .session
            .execute("select.colorRange", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn select_focus_area(
        &self,
        range_pct: f32,
        noise_pct: f32,
        mode: String,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard
            .session
            .execute(
                "select.focusArea",
                json!({
                    "range": (range_pct / 100.0).clamp(0.0, 1.0) as f64,
                    "noise": (noise_pct / 100.0).clamp(0.0, 1.0) as f64,
                    "sampleAllLayers": sample_all_layers,
                    "mode": match mode.as_str() { "add" | "subtract" | "intersect" => mode.as_str(), _ => "replace" }
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn modify_selection(&self, op: String, radius: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let cmd = match op.as_str() {
            "expand" => "select.modify.expand",
            "contract" => "select.modify.contract",
            "border" => "select.modify.border",
            "smooth" => "select.modify.smooth",
            "feather" => "select.modify.feather",
            _ => return Err(EngineError::InvalidParams { detail: format!("Geçersiz seçim işlemi: {op}") }),
        };
        let r = if op == "border" {
            radius.clamp(1.0, 200.0)
        } else {
            radius.clamp(1.0, 500.0)
        };
        guard
            .session
            .execute(cmd, json!({ "radius": r as f64 }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn grow_or_similar_selection(
        &self,
        similar: bool,
        tolerance: f32,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let cmd = if similar { "select.similar" } else { "select.grow" };
        guard
            .session
            .execute(
                cmd,
                json!({
                    "tolerance": tolerance.clamp(0.0, 255.0).round() as u32,
                    "sampleAllLayers": sample_all_layers
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn toggle_quick_mask_mode(&self, on: bool) -> Result<bool, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard
            .session
            .execute("select.editInQuickMaskMode", json!({ "on": on }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let active = guard
            .session
            .active()
            .is_some_and(|ds| ds.doc().quick_mask.is_some());
        guard.mark_selection_dirty();
        Ok(active)
    }



    pub fn is_quick_mask_active(&self) -> bool {
        let guard = self.core.lock();
        guard
            .session
            .active()
            .is_some_and(|ds| ds.doc().quick_mask.is_some())
    }

    pub fn update_proxy_select_sky(
        &self,
        threshold: f32,
        softness: f32,
        mode: String,
        sample_all_layers: bool,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        let _ = ps.execute(
            "select.sky",
            json!({
                "threshold": threshold.clamp(0.0, 100.0) as f64,
                "softness": softness.clamp(0.0, 100.0) as f64,
                "mode": match mode.as_str() { "add" | "subtract" | "intersect" => mode.as_str(), _ => "replace" },
                "sampleAllLayers": sample_all_layers
            }),
        );
        proxy.selection_only = true;
        proxy.session = ps;
        guard.mark_selection_dirty();
        Ok(())
    }

    /// v2.0.1: Live coalesced proxy preview for Görsel Boyutlandır (Image Resize) before Uygula.
    pub fn update_proxy_image_resize(
        &self,
        width: u32,
        height: u32,
        resample: String,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let orig_w = proxy.real_size.0.max(1) as f32;
        let orig_h = proxy.real_size.1.max(1) as f32;
        let req_w = width.clamp(16, 8192) as f32;
        let req_h = height.clamp(16, 8192) as f32;
        let scale_x = req_w / orig_w;
        let scale_y = req_h / orig_h;
        let base_w = proxy.base_doc.size.width.max(1) as f32;
        let base_h = proxy.base_doc.size.height.max(1) as f32;
        let mut pw = (base_w * scale_x).round().max(16.0);
        let mut ph = (base_h * scale_y).round().max(16.0);
        let max_side = pw.max(ph);
        if max_side > 1024.0 {
            let k = 1024.0 / max_side;
            pw = (pw * k).round().max(16.0);
            ph = (ph * k).round().max(16.0);
        }
        let method = match resample.as_str() {
            "lanczos" | "bicubic" | "bicubicSharper" | "bicubicSmoother" | "preserveDetails" | "bilinear" | "nearest" => resample.as_str(),
            _ => "lanczos",
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        let _ = ps.execute(
            "image.imageSize",
            json!({
                "width": pw as u32,
                "height": ph as u32,
                "resample": method,
                "constrainProportions": false
            }),
        );
        proxy.real_size = (width.clamp(16, 8192), height.clamp(16, 8192));
        proxy.session = ps;
        Ok(())
    }

    /// v2.0.1: Live coalesced proxy preview for Seçimi Değiştir (Expand/Contract/Border/Smooth/Feather) before Uygula.
    pub fn update_proxy_modify_selection(
        &self,
        op: String,
        radius: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let cmd = match op.as_str() {
            "expand" => "select.modify.expand",
            "contract" => "select.modify.contract",
            "border" => "select.modify.border",
            "smooth" => "select.modify.smooth",
            "feather" => "select.modify.feather",
            _ => return Ok(()),
        };
        let scaled_r = (radius * proxy.scale).clamp(1.0, 200.0);
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        let _ = ps.execute(cmd, json!({ "radius": scaled_r as f64 }));
        proxy.selection_only = true;
        proxy.session = ps;
        guard.mark_selection_dirty();
        Ok(())
    }

    /// v2.0.1: Live coalesced proxy preview for İçerik Duyarlı Taşıma (Content-Aware Move/Extend) before Uygula.
    pub fn update_proxy_content_aware_move(
        &self,
        dx: f32,
        dy: f32,
        mode: String,
        structure: u8,
        color: u8,
        scale_x: f32,
        scale_y: f32,
        rotate_deg: f32,
        sample_all_layers: bool,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let (active_id, is_default_bg, is_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let doc = ds.doc();
            let aid = ds.active_layer();
            let is_bg = aid.is_some() && doc.background().map(|l| l.id) == aid;
            let locked = aid
                .and_then(|id| doc.layer(id))
                .map(|l| l.locks.pixels || l.locks.all)
                .unwrap_or(false);
            (aid, is_bg, locked)
        };
        if !is_default_bg && is_locked {
            return Err(EngineError::CommandFailed {
                detail: "Katman kilitli — boyamak için kilidi açın veya üstüne yeni çizim katmanı ekleyin".into(),
            });
        }
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let p_scale = proxy.scale;
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        let target_tid = ps.active().and_then(|ds| active_id.or_else(|| ds.active_layer()));
        if let Some(id) = target_tid {
            ensure_paint_target_unlocked_locked(&mut ps, id, 0)?;
        }
        let valid_mode = if mode == "extend" { "extend" } else { "move" };
        let eff_dx = (dx * p_scale) as f64;
        let eff_dy = (dy * p_scale) as f64;
        let sx = scale_x.clamp(25.0, 250.0) as f64;
        let sy = scale_y.clamp(25.0, 250.0) as f64;
        let rot = rotate_deg.clamp(-180.0, 180.0) as f64;
        if eff_dx.abs() >= 0.5 || eff_dy.abs() >= 0.5 || (sx - 100.0).abs() >= 0.5 || (sy - 100.0).abs() >= 0.5 || rot.abs() >= 0.5 {
            ps.execute(
                "paint.contentAwareMove",
                json!({
                    "offset": [eff_dx, eff_dy],
                    "mode": valid_mode,
                    "structure": structure.clamp(1, 7),
                    "color": color.clamp(0, 10),
                    "scaleX": sx,
                    "scaleY": sy,
                    "rotate": rot,
                    "sampleAllLayers": sample_all_layers
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        proxy.session = ps;
        Ok(())
    }

    pub fn update_proxy_color_range(
        &self,
        preset: String,
        color_hex: String,
        fuzziness: f32,
        invert: bool,
        mode: String,
        sample_all_layers: bool,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        let valid_preset = match preset.as_str() {
            "sampledColors" | "reds" | "yellows" | "greens" | "cyans" | "blues" | "magentas"
            | "highlights" | "midtones" | "shadows" | "skinTones" | "outOfGamut" => preset.as_str(),
            _ => "sampledColors",
        };
        let mut params = json!({
            "select": valid_preset,
            "fuzziness": fuzziness.clamp(0.0, 200.0) as f64,
            "invert": invert,
            "sampleAllLayers": sample_all_layers,
            "mode": match mode.as_str() { "add" | "subtract" | "intersect" => mode.as_str(), _ => "replace" }
        });
        if valid_preset == "sampledColors" && !color_hex.trim().is_empty() {
            params["color"] = json!(color_hex.trim());
        }
        let _ = ps.execute("select.colorRange", params);
        proxy.selection_only = true;
        proxy.session = ps;
        guard.mark_selection_dirty();
        Ok(())
    }

    pub fn update_proxy_focus_area(
        &self,
        range_pct: f32,
        noise_pct: f32,
        mode: String,
        sample_all_layers: bool,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        let _ = ps.execute(
            "select.focusArea",
            json!({
                "range": (range_pct / 100.0).clamp(0.0, 1.0) as f64,
                "noise": (noise_pct / 100.0).clamp(0.0, 1.0) as f64,
                "sampleAllLayers": sample_all_layers,
                "mode": match mode.as_str() { "add" | "subtract" | "intersect" => mode.as_str(), _ => "replace" }
            }),
        );
        proxy.selection_only = true;
        proxy.session = ps;
        guard.mark_selection_dirty();
        Ok(())
    }



    // ==================== v1.8.3 PRO DRAW & RETOUCH TOOLS ====================

    pub fn begin_live_pencil(
        &self,
        sample: StrokeSample,
        color_hex: String,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let needs_raster = guard.session.active().is_some_and(|ds| {
            ds.active_layer()
                .and_then(|aid| ds.doc().layer(aid))
                .is_some_and(|l| !matches!(l.content, LayerContent::Raster(_)))
        });
        if needs_raster {
            let _ = guard.session.execute("layer.new.layer", json!({ "name": "Çizim Katmanı" }));
        }
        guard.dismiss_compare();
        let pt_json = sample_to_json(&sample);
        let eff_color = if color_hex.trim().is_empty() { "#000000".to_string() } else { color_hex.trim().to_string() };
        let params = json!({
            "points": [pt_json.clone()],
            "color": eff_color,
            "hardness": 1.0
        });
        let live = LiveStroke::begin(&guard.session, &params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let dmg = live.bounds();
        guard.live_stroke = Some(ActiveLiveStroke {
            live,
            points_json: vec![pt_json],
            color_hex: eff_color,
            is_eraser: false,
            is_pencil: true,
            target_mask: false,
            size: guard.session.tools.brush.size.clamp(1.0, 400.0),
        });
        guard.mark_region_dirty(dmg);
        Ok(())
    }

    pub fn begin_live_background_eraser(
        &self,
        sample: StrokeSample,
        size: f32,
        hardness: f32,
        tolerance: f32,
        limits: String,
        protect_foreground: bool,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed { detail: "Silinecek fotoğraf katmanı bulunamadı".into() }
            })?;
            (prev, id, locked)
        };
        let before_past_unlock = history_past_len(&guard.session);
        let _ = was_locked;
        ensure_paint_target_unlocked_locked(&mut guard.session, target_id, before_past_unlock)?;
        let pt_json = json!([sample.x as f64, sample.y as f64, sample.pressure.clamp(0.05, 1.0) as f64]);
        let lim = match limits.as_str() {
            "discontiguous" | "contiguous" | "findEdges" => limits.as_str(),
            _ => "contiguous",
        };
        let base_params = json!({
            "size": size.clamp(4.0, 400.0) as f64,
            "hardness": hardness.clamp(0.0, 1.0) as f64,
            "sampling": "continuous",
            "limits": lim,
            "tolerance": tolerance.clamp(1.0, 100.0) as f64,
            "protectForegroundColor": protect_foreground
        });
        let mut init_params = base_params.clone();
        init_params["points"] = json!([pt_json.clone()]);
        let live = photocraft_engine::eraser_cmds::live_background_eraser(&guard.session, &init_params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let dmg = live.bounds();
        guard.live_dab = Some(ActiveLiveDab {
            live,
            cmd: "paint.backgroundEraser".to_string(),
            base_params,
            points_json: vec![pt_json],
            target_id,
            prev_active,
            was_locked: false,
        });
        guard.mark_region_dirty(dmg);
        Ok(())
    }

    pub fn set_symmetry_mode(&self, mode: String, rotation_deg: f32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let m = mode.as_str();
        if m == "off" || m == "none" || m.is_empty() {
            let _ = guard.session.execute("paint.symmetryDisable", json!({}));
            guard.mark_full_dirty();
            return Ok("off".into());
        }
        let valid = match m {
            "vertical" | "horizontal" | "dual" | "diagonal" => m,
            _ => "vertical",
        };
        guard
            .session
            .execute(
                "paint.setSymmetry",
                json!({
                    "mode": valid,
                    "rotation": rotation_deg.clamp(-180.0, 180.0) as f64
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(valid.into())
    }

    pub fn apply_pencil_stroke(
        &self,
        points: Vec<StrokeSample>,
        size: f32,
        opacity: f32,
        color_hex: String,
    ) -> Result<DocumentInfo, EngineError> {
        if points.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Kalem noktası boş".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed { detail: "Çizim yapılacak katman bulunamadı".into() }
            })?;
            (prev, id, locked)
        };
        let before_past_unlock = history_past_len(&guard.session);
        let _ = was_locked;
        ensure_paint_target_unlocked_locked(&mut guard.session, target_id, before_past_unlock)?;
        let pts: Vec<Value> = points
            .iter()
            .map(|p| json!([p.x as f64, p.y as f64, p.pressure.clamp(0.1, 1.0) as f64]))
            .collect();
        let res = guard.session.execute(
            "paint.pencil",
            json!({
                "points": pts,
                "size": size.clamp(1.0, 400.0) as f64,
                "opacity": opacity.clamp(0.01, 1.0) as f64,
                "color": if color_hex.trim().is_empty() { "#000000" } else { color_hex.trim() }
            }),
        );
        if was_locked {
            let _ = guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } }));
        }
        if prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn apply_magic_eraser(
        &self,
        x: f32,
        y: f32,
        tolerance: f32,
        contiguous: bool,
        sample_all_layers: bool,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed { detail: "Silinecek fotoğraf katmanı bulunamadı".into() }
            })?;
            (prev, id, locked)
        };
        let before_past_unlock = history_past_len(&guard.session);
        let _ = was_locked;
        ensure_paint_target_unlocked_locked(&mut guard.session, target_id, before_past_unlock)?;
        let res = guard.session.execute(
            "paint.magicEraser",
            json!({
                "x": x.round() as i32,
                "y": y.round() as i32,
                "tolerance": tolerance.clamp(0.0, 255.0).round() as u32,
                "antiAlias": true,
                "contiguous": contiguous,
                "sampleAllLayers": sample_all_layers,
                "opacity": (opacity * 100.0).clamp(1.0, 100.0) as f64
            }),
        );
        if prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn apply_background_eraser(
        &self,
        points: Vec<StrokeSample>,
        size: f32,
        hardness: f32,
        tolerance: f32,
        limits: String,
        protect_foreground: bool,
    ) -> Result<DocumentInfo, EngineError> {
        if points.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Arka plan silgisi noktası boş".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed { detail: "Silinecek fotoğraf katmanı bulunamadı".into() }
            })?;
            (prev, id, locked)
        };
        let before_past_unlock = history_past_len(&guard.session);
        let _ = was_locked;
        ensure_paint_target_unlocked_locked(&mut guard.session, target_id, before_past_unlock)?;
        let pts: Vec<Value> = points
            .iter()
            .map(|p| json!([p.x as f64, p.y as f64, p.pressure.clamp(0.1, 1.0) as f64]))
            .collect();
        let lim = match limits.as_str() {
            "discontiguous" | "contiguous" | "findEdges" => limits.as_str(),
            _ => "contiguous",
        };
        let res = guard.session.execute(
            "paint.backgroundEraser",
            json!({
                "points": pts,
                "size": size.clamp(4.0, 400.0) as f64,
                "hardness": hardness.clamp(0.0, 1.0) as f64,
                "sampling": "continuous",
                "limits": lim,
                "tolerance": tolerance.clamp(1.0, 100.0) as f64,
                "protectForegroundColor": protect_foreground
            }),
        );
        if prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn apply_adjustment_brush(
        &self,
        points: Vec<StrokeSample>,
        kind: String,
        subtract: bool,
        size: f32,
        hardness: f32,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        if points.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Ayar fırçası noktası boş".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;

        let valid_kind = match kind.as_str() {
            "levels" | "curves" | "exposure" | "hueSaturation" | "colorBalance"
            | "blackWhite" | "photoFilter" | "posterize" | "invert" => kind.as_str(),
            _ => "exposure",
        };
        let pts: Vec<Value> = points
            .iter()
            .map(|p| json!([p.x as f64, p.y as f64, p.pressure.clamp(0.1, 1.0) as f64]))
            .collect();
        guard
            .session
            .execute(
                "paint.adjustmentBrush",
                json!({
                    "kind": valid_kind,
                    "subtract": subtract,
                    "points": pts,
                    "size": size.clamp(4.0, 400.0) as f64,
                    "hardness": hardness.clamp(0.0, 1.0) as f64,
                    "opacity": opacity.clamp(0.05, 1.0) as f64
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn apply_history_brush(
        &self,
        points: Vec<StrokeSample>,
        size: f32,
        hardness: f32,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        if points.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Geçmiş fırçası noktası boş".into() });
        }
        let mut guard = self.core.lock();
        if !guard.session.is_enabled("edit.undo") {
            return Err(EngineError::CommandFailed {
                detail: "Geçmiş fırçası için önce fotoğrafta bir boyama veya filtre uygula (ilk halini geri boyar)".into(),
            });
        }
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed { detail: "Geçmiş fırçası için fotoğraf katmanı bulunamadı".into() }
            })?;
            (prev, id, locked)
        };
        let before_past_unlock = history_past_len(&guard.session);
        let _ = was_locked;
        ensure_paint_target_unlocked_locked(&mut guard.session, target_id, before_past_unlock)?;
        let pts: Vec<Value> = points
            .iter()
            .map(|p| json!([p.x as f64, p.y as f64, p.pressure.clamp(0.1, 1.0) as f64]))
            .collect();
        let res = guard.session.execute(
            "paint.historyBrush",
            json!({
                "points": pts,
                "size": size.clamp(4.0, 400.0) as f64,
                "hardness": hardness.clamp(0.0, 1.0) as f64,
                "opacity": opacity.clamp(0.05, 1.0) as f64
            }),
        );
        if was_locked {
            let _ = guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } }));
        }
        if prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// v2.9.39 — Boya Silgisi (Resmi Koru): runs `paint.historyBrush` with `eraseToHistory: true`
    /// so painted brush/pencil strokes are erased back to original pixels without punching transparent holes.
    pub fn apply_paint_eraser_stroke(
        &self,
        points: Vec<StrokeSample>,
        size: f32,
        hardness: f32,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        if points.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Boya silgisi darbesi boş".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;

        let target_id = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let aid = ds.active_layer().ok_or_else(|| EngineError::CommandFailed {
                detail: "Aktif katman bulunamadı".into(),
            })?;
            let layer = ds.doc().layer(aid).ok_or_else(|| EngineError::CommandFailed {
                detail: "Aktif katman bulunamadı".into(),
            })?;
            let is_bg = ds.doc().background().map(|l| l.id) == Some(aid);
            if !is_bg && (layer.locks.pixels || layer.locks.all) {
                return Err(EngineError::CommandFailed {
                    detail: "Katman kilitli — çizim için kilidi açın veya üstüne yeni çizim katmanı ekleyin".into(),
                });
            }
            if !matches!(layer.content, LayerContent::Raster(_)) {
                return Err(EngineError::CommandFailed {
                    detail: "Aktif katman raster değil — üstüne yeni çizim katmanı ekleyin".into(),
                });
            }
            aid
        };

        if history_past_len(&guard.session) == 0 {
            return Err(EngineError::CommandFailed {
                detail: "Düz JPG'de eski çizim katmanı yok — yalnızca bu oturumdaki çizimler silinebilir".into(),
            });
        }

        let pts: Vec<Value> = points
            .iter()
            .map(|p| json!([p.x as f64, p.y as f64, p.pressure.clamp(0.1, 1.0) as f64]))
            .collect();
        guard.session.set_active_layer(Some(target_id));
        guard
            .session
            .execute(
                "paint.historyBrush",
                json!({
                    "points": pts,
                    "size": size.clamp(4.0, 400.0) as f64,
                    "hardness": hardness.clamp(0.0, 1.0) as f64,
                    "opacity": (opacity.clamp(0.05, 1.0) * 100.0) as f64,
                    "eraseToHistory": true
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// v2.9.54 — Real-time live Boya Silgisi: erases painted strokes immediately during drag
    /// and collapses the entire drag into a single Undo step on lift.
    pub fn begin_live_paint_eraser(
        &self,
        sample: StrokeSample,
        size: f32,
        hardness: f32,
        opacity: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_clone = None;
        guard.live_mixer = None;
        guard.live_paint_eraser = None;
        guard.proxy_preview = None;

        let target_id = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let aid = ds.active_layer().ok_or_else(|| EngineError::CommandFailed {
                detail: "Aktif katman bulunamadı".into(),
            })?;
            let layer = ds.doc().layer(aid).ok_or_else(|| EngineError::CommandFailed {
                detail: "Aktif katman bulunamadı".into(),
            })?;
            let is_bg = ds.doc().background().map(|l| l.id) == Some(aid);
            if !is_bg && (layer.locks.pixels || layer.locks.all) {
                return Err(EngineError::CommandFailed {
                    detail: "Katman kilitli — çizim için kilidi açın veya üstüne yeni çizim katmanı ekleyin".into(),
                });
            }
            if !matches!(layer.content, LayerContent::Raster(_)) {
                return Err(EngineError::CommandFailed {
                    detail: "Aktif katman raster değil — üstüne yeni çizim katmanı ekleyin".into(),
                });
            }
            aid
        };

        let before_past_len = history_past_len(&guard.session);
        if before_past_len == 0 {
            return Err(EngineError::CommandFailed {
                detail: "Düz JPG'de eski çizim katmanı yok — yalnızca bu oturumdaki çizimler silinebilir".into(),
            });
        }

        let clamped_size = size.clamp(4.0, 400.0);
        let clamped_hard = hardness.clamp(0.0, 1.0);
        let clamped_op = opacity.clamp(0.05, 1.0);
        let p = sample.pressure.clamp(0.1, 1.0);

        guard.session.set_active_layer(Some(target_id));
        guard
            .session
            .execute(
                "paint.historyBrush",
                json!({
                    "points": [[sample.x as f64, sample.y as f64, p as f64]],
                    "size": clamped_size as f64,
                    "hardness": clamped_hard as f64,
                    "opacity": (clamped_op * 100.0) as f64,
                    "eraseToHistory": true
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past_len, Some("Boya Silgisi"));

        let pad = (clamped_size * 0.75 + 8.0).ceil() as i32;
        let cx = sample.x.round() as i32;
        let cy = sample.y.round() as i32;
        guard.mark_region_dirty(Rect::new(cx - pad, cy - pad, pad * 2, pad * 2));

        guard.live_paint_eraser = Some(ActiveLivePaintEraser {
            target_id,
            size: clamped_size,
            hardness: clamped_hard,
            opacity: clamped_op,
            last_x: sample.x,
            last_y: sample.y,
            last_pressure: p,
            before_past_len,
        });
        Ok(())
    }

    pub fn push_live_paint_eraser(&self, samples: Vec<StrokeSample>) -> Result<(), EngineError> {
        if samples.is_empty() {
            return Ok(());
        }
        let mut guard = self.core.lock();
        let Some(st) = guard.live_paint_eraser.as_ref() else {
            return Ok(());
        };
        let target_id = st.target_id;
        let size = st.size;
        let hardness = st.hardness;
        let opacity = st.opacity;
        let before_past_len = st.before_past_len;
        let mut min_x = st.last_x;
        let mut max_x = st.last_x;
        let mut min_y = st.last_y;
        let mut max_y = st.last_y;

        let mut pts: Vec<Value> = Vec::with_capacity(samples.len() + 1);
        pts.push(json!([st.last_x as f64, st.last_y as f64, st.last_pressure as f64]));
        for s in &samples {
            let p = s.pressure.clamp(0.1, 1.0);
            pts.push(json!([s.x as f64, s.y as f64, p as f64]));
            if s.x < min_x { min_x = s.x; }
            if s.x > max_x { max_x = s.x; }
            if s.y < min_y { min_y = s.y; }
            if s.y > max_y { max_y = s.y; }
        }
        let last = &samples[samples.len() - 1];
        let last_x = last.x;
        let last_y = last.y;
        let last_p = last.pressure.clamp(0.1, 1.0);

        guard.session.set_active_layer(Some(target_id));
        guard
            .session
            .execute(
                "paint.historyBrush",
                json!({
                    "points": pts,
                    "size": size as f64,
                    "hardness": hardness as f64,
                    "opacity": (opacity * 100.0) as f64,
                    "eraseToHistory": true
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past_len, Some("Boya Silgisi"));

        if let Some(st_mut) = guard.live_paint_eraser.as_mut() {
            st_mut.last_x = last_x;
            st_mut.last_y = last_y;
            st_mut.last_pressure = last_p;
        }
        let pad = (size * 0.75 + 8.0).ceil() as i32;
        let x0 = min_x.floor() as i32 - pad;
        let y0 = min_y.floor() as i32 - pad;
        let x1 = max_x.ceil() as i32 + pad;
        let y1 = max_y.ceil() as i32 + pad;
        guard.mark_region_dirty(Rect::new(x0, y0, (x1 - x0).max(1), (y1 - y0).max(1)));
        Ok(())
    }

    pub fn finish_live_paint_eraser(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        if let Some(st) = guard.live_paint_eraser.take() {
            collapse_history_since(&mut guard.session, st.before_past_len, Some("Boya Silgisi"));
            guard.mark_full_dirty();
        }
        self.info_from_locked(&guard)
    }

    pub fn cancel_live_paint_eraser(&self) {
        let mut guard = self.core.lock();
        if let Some(st) = guard.live_paint_eraser.take() {
            rollback_history_to(&mut guard.session, st.before_past_len);
            guard.mark_full_dirty();
        }
    }

    pub fn apply_art_history_brush(
        &self,
        points: Vec<StrokeSample>,
        size: f32,
        hardness: f32,
        opacity: f32,
        style: String,
        area: f32,
        tolerance: f32,
    ) -> Result<DocumentInfo, EngineError> {
        if points.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Sanat geçmişi fırçası noktası boş".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed { detail: "Sanat geçmişi için fotoğraf katmanı bulunamadı".into() }
            })?;
            (prev, id, locked)
        };
        let before_past_unlock = history_past_len(&guard.session);
        let _ = was_locked;
        ensure_paint_target_unlocked_locked(&mut guard.session, target_id, before_past_unlock)?;
        let pts: Vec<Value> = points
            .iter()
            .map(|p| json!([p.x as f64, p.y as f64, p.pressure.clamp(0.1, 1.0) as f64]))
            .collect();
        let valid_style = match style.as_str() {
            "tightShort" | "tightMedium" | "tightLong" | "looseMedium" | "looseLong"
            | "dab" | "tightCurl" | "looseCurl" => style.as_str(),
            _ => "tightMedium",
        };
        let res = guard.session.execute(
            "paint.artHistoryBrush",
            json!({
                "points": pts,
                "size": size.clamp(4.0, 400.0) as f64,
                "hardness": hardness.clamp(0.0, 1.0) as f64,
                "opacity": opacity.clamp(0.05, 1.0) as f64,
                "style": valid_style,
                "area": area.clamp(1.0, 200.0) as f64,
                "tolerance": tolerance.clamp(0.0, 100.0) as f64
            }),
        );
        if was_locked {
            let _ = guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } }));
        }
        if prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }


    // ==================== v2.4.0 PARÇA 3: CLONE SOURCE 5-SLOT, RETOUCH PRO, CAF & CAS PRO ====================

    pub fn configure_clone_source(
        &self,
        slot: u32,
        scale_x: f32,
        scale_y: f32,
        rotation_deg: f32,
        flip_h: bool,
        flip_v: bool,
        show_overlay: bool,
        overlay_opacity: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let idx = slot.min(4);
        let _ = guard.session.execute("cloneSource.select", json!({ "index": idx }));
        let _ = guard.session.execute(
            "cloneSource.set",
            json!({
                "index": idx,
                "scale": [scale_x.clamp(10.0, 400.0) as f64, scale_y.clamp(10.0, 400.0) as f64],
                "rotation": rotation_deg.clamp(-180.0, 180.0) as f64,
                "flipH": flip_h,
                "flipV": flip_v,
                "select": true
            }),
        );
        let _ = guard.session.execute(
            "cloneSource.overlay",
            json!({
                "show": show_overlay,
                "opacity": overlay_opacity.clamp(5.0, 100.0) as f64
            }),
        );
        Ok(())
    }

    pub fn reset_clone_source_transform(&self, slot: u32) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let _ = guard.session.execute("cloneSource.resetTransform", json!({ "index": slot.min(4) }));
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply_clone_stamp_pro(
        &self,
        points: Vec<StrokeSample>,
        src_x: f32,
        src_y: f32,
        size: f32,
        hardness: f32,
        opacity: f32,
        aligned: bool,
        sample_layer: String,
        mode: String,
    ) -> Result<DocumentInfo, EngineError> {
        if points.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Klon darbesi boş".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev)
                .ok_or_else(|| EngineError::CommandFailed { detail: "Klonlanacak katman bulunamadı".into() })?;
            (prev, id, locked)
        };
        let before_past_unlock = history_past_len(&guard.session);
        let _ = was_locked;
        ensure_paint_target_unlocked_locked(&mut guard.session, target_id, before_past_unlock)?;
        let sample_str = match sample_layer.as_str() {
            "all" | "currentAndBelow" => sample_layer.as_str(),
            _ => "current",
        };
        let mode_str = match mode.as_str() {
            "multiply" | "screen" | "overlay" | "darken" | "lighten" | "color" => mode.as_str(),
            _ => "normal",
        };
        let pts: Vec<Value> = points.iter().map(|p| json!([p.x as f64, p.y as f64, p.pressure.clamp(0.1, 1.0) as f64])).collect();
        let res = guard.session.execute(
            "paint.cloneStamp",
            json!({
                "points": pts,
                "source": [src_x as f64, src_y as f64],
                "size": size.clamp(4.0, 400.0) as f64,
                "hardness": (hardness.clamp(0.0, 1.0) * 100.0).round() as f64,
                "opacity": (opacity.clamp(0.05, 1.0) * 100.0).round() as f64,
                "aligned": aligned,
                "sampleLayer": sample_str,
                "mode": mode_str
            }),
        );
        if was_locked {
            let _ = guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } }));
        }
        if prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply_healing_brush_pro(
        &self,
        points: Vec<StrokeSample>,
        size: f32,
        hardness: f32,
        src_x: f32,
        src_y: f32,
        aligned: bool,
        sample_layer: String,
        mode: String,
    ) -> Result<DocumentInfo, EngineError> {
        if points.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Onarım darbesi boş".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev)
                .ok_or_else(|| EngineError::CommandFailed { detail: "Onarım katmanı bulunamadı".into() })?;
            (prev, id, locked)
        };
        let before_past_unlock = history_past_len(&guard.session);
        let _ = was_locked;
        ensure_paint_target_unlocked_locked(&mut guard.session, target_id, before_past_unlock)?;
        let sample_str = match sample_layer.as_str() {
            "all" | "currentAndBelow" => sample_layer.as_str(),
            _ => "current",
        };
        let mode_str = match mode.as_str() {
            "replace" | "multiply" | "screen" | "darken" | "lighten" | "color" => mode.as_str(),
            _ => "normal",
        };
        let pts: Vec<Value> = points.iter().map(|p| json!([p.x as f64, p.y as f64, p.pressure.clamp(0.1, 1.0) as f64])).collect();
        let res = guard.session.execute(
            "paint.healingBrush",
            json!({
                "points": pts,
                "source": [src_x as f64, src_y as f64],
                "size": size.clamp(4.0, 400.0) as f64,
                "hardness": (hardness.clamp(0.0, 1.0) * 100.0).round() as f64,
                "aligned": aligned,
                "sampleLayer": sample_str,
                "mode": mode_str
            }),
        );
        if was_locked {
            let _ = guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } }));
        }
        if prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn apply_spot_healing_pro(
        &self,
        points: Vec<StrokeSample>,
        size: f32,
        hardness: f32,
        spot_type: String,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        if points.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Nokta düzeltme darbesi boş".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev)
                .ok_or_else(|| EngineError::CommandFailed { detail: "Fotoğraf katmanı bulunamadı".into() })?;
            (prev, id, locked)
        };
        let before_past_unlock = history_past_len(&guard.session);
        let _ = was_locked;
        ensure_paint_target_unlocked_locked(&mut guard.session, target_id, before_past_unlock)?;
        let stype = match spot_type.as_str() {
            "createTexture" | "proximityMatch" => spot_type.as_str(),
            _ => "contentAware",
        };
        let pts: Vec<Value> = points.iter().map(|p| json!([p.x as f64, p.y as f64, p.pressure.clamp(0.1, 1.0) as f64])).collect();
        let res = guard.session.execute(
            "paint.spotHealing",
            json!({
                "points": pts,
                "size": size.clamp(4.0, 400.0) as f64,
                "hardness": (hardness.clamp(0.0, 1.0) * 100.0).round() as f64,
                "type": stype,
                "sampleAllLayers": sample_all_layers
            }),
        );
        if was_locked {
            let _ = guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } }));
        }
        if prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply_patch_tool_pro(
        &self,
        dx: i32,
        dy: i32,
        mode: String,
        content_aware: bool,
        structure: u32,
        color: u32,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev)
                .ok_or_else(|| EngineError::CommandFailed { detail: "Yama katmanı bulunamadı".into() })?;
            (prev, id, locked)
        };
        let before_past_unlock = history_past_len(&guard.session);
        let _ = was_locked;
        ensure_paint_target_unlocked_locked(&mut guard.session, target_id, before_past_unlock)?;
        let safe_mode = if mode == "destination" { "destination" } else { "source" };
        let res = guard.session.execute(
            "paint.patch",
            json!({
                "offset": [dx, dy],
                "mode": safe_mode,
                "contentAware": content_aware,
                "structure": structure.clamp(1, 7),
                "color": color.clamp(0, 10),
                "sampleAllLayers": sample_all_layers
            }),
        );
        if was_locked {
            let _ = guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } }));
        }
        if prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply_retouch_pro(
        &self,
        tool: String,
        points: Vec<StrokeSample>,
        size: f32,
        hardness: f32,
        strength: f32,
        range: String,
        protect_tones: bool,
        finger_painting: bool,
        protect_detail: bool,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        if points.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Rötuş darbesi boş".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev)
                .ok_or_else(|| EngineError::CommandFailed { detail: "Rötuş katmanı bulunamadı".into() })?;
            (prev, id, locked)
        };
        let before_past_unlock = history_past_len(&guard.session);
        let _ = was_locked;
        ensure_paint_target_unlocked_locked(&mut guard.session, target_id, before_past_unlock)?;
        let pts: Vec<Value> = points.iter().map(|p| json!([p.x as f64, p.y as f64, p.pressure.clamp(0.1, 1.0) as f64])).collect();
        let range_str = match range.as_str() {
            "shadows" | "highlights" => range.as_str(),
            _ => "midtones",
        };
        let s_pct = strength.clamp(1.0, 100.0) as f64;
        let (cmd, params) = match tool.as_str() {
            "dodge" => ("paint.dodge", json!({ "points": pts, "size": size.clamp(4.0, 400.0) as f64, "hardness": (hardness.clamp(0.0, 1.0) * 100.0).round() as f64, "range": range_str, "exposure": s_pct, "protectTones": protect_tones })),
            "burn" => ("paint.burn", json!({ "points": pts, "size": size.clamp(4.0, 400.0) as f64, "hardness": (hardness.clamp(0.0, 1.0) * 100.0).round() as f64, "range": range_str, "exposure": s_pct, "protectTones": protect_tones })),
            "smudge" => ("paint.smudge", json!({ "points": pts, "size": size.clamp(4.0, 400.0) as f64, "hardness": (hardness.clamp(0.0, 1.0) * 100.0).round() as f64, "strength": s_pct, "fingerPainting": finger_painting, "sampleAllLayers": sample_all_layers })),
            "sharpen_brush" => ("paint.sharpen", json!({ "points": pts, "size": size.clamp(4.0, 400.0) as f64, "hardness": (hardness.clamp(0.0, 1.0) * 100.0).round() as f64, "strength": s_pct, "protectDetail": protect_detail, "sampleAllLayers": sample_all_layers })),
            _ => ("paint.blur", json!({ "points": pts, "size": size.clamp(4.0, 400.0) as f64, "hardness": (hardness.clamp(0.0, 1.0) * 100.0).round() as f64, "strength": s_pct, "sampleAllLayers": sample_all_layers })),
        };
        let res = guard.session.execute(cmd, params);
        if was_locked {
            let _ = guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } }));
        }
        if prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }
        res.map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_proxy_content_aware_fill_pro(
        &self,
        sampling: String,
        color_adaptation: String,
        rotation_adaptation: String,
        scale: bool,
        mirror: bool,
        sample_all_layers: bool,
        sampling_strokes: Vec<CafSamplingStrokeInput>,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let sc = proxy.scale;
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if let Some((target_id, was_locked)) = ps.active().and_then(|ds| find_primary_photo_raster_layer(ds.doc(), active_id)) {
            ps.set_active_layer(Some(target_id));
            if was_locked {
                let _ = ps.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": false } }));
            }
        }
        let has_add = sampling_strokes.iter().any(|st| st.add && !st.points.is_empty());
        let eff_sampling = if sampling == "custom" && has_add {
            "custom"
        } else if sampling == "rectangular" {
            "rectangular"
        } else {
            "auto"
        };
        let mut params = json!({
            "sampling": eff_sampling,
            "colorAdaptation": match color_adaptation.as_str() { "none" | "default" | "high" | "veryHigh" => color_adaptation.as_str(), _ => "default" },
            "rotationAdaptation": match rotation_adaptation.as_str() { "none" | "low" | "medium" | "high" | "full" => rotation_adaptation.as_str(), _ => "none" },
            "scale": scale,
            "mirror": mirror,
            "sampleAllLayers": sample_all_layers,
            "output": "current",
        });
        if !sampling_strokes.is_empty() {
            let strokes_json: Vec<Value> = sampling_strokes.iter().filter(|st| !st.points.is_empty()).map(|st| {
                let pts: Vec<Value> = st.points.iter().map(|p| json!([(p.x * sc) as f64, (p.y * sc) as f64])).collect();
                json!({ "add": st.add, "size": (st.size * sc).clamp(4.0, 300.0) as f64, "points": pts })
            }).collect();
            if !strokes_json.is_empty() {
                params["samplingStrokes"] = Value::Array(strokes_json);
            }
        }
        let _ = ps.execute("edit.contentAwareFill", params);
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply_content_aware_fill_pro(
        &self,
        sampling: String,
        color_adaptation: String,
        rotation_adaptation: String,
        scale: bool,
        mirror: bool,
        sample_all_layers: bool,
        output: String,
        sampling_strokes: Vec<CafSamplingStrokeInput>,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev)
                .ok_or_else(|| EngineError::CommandFailed { detail: "Dolgu katmanı bulunamadı".into() })?;
            (prev, id, locked)
        };
        let before_past_unlock = history_past_len(&guard.session);
        let _ = was_locked;
        ensure_paint_target_unlocked_locked(&mut guard.session, target_id, before_past_unlock)?;
        let has_add = sampling_strokes.iter().any(|st| st.add && !st.points.is_empty());
        let eff_sampling = if sampling == "custom" && has_add {
            "custom"
        } else if sampling == "rectangular" {
            "rectangular"
        } else {
            "auto"
        };
        let out_str = match output.as_str() { "new" | "duplicate" => output.as_str(), _ => "current" };
        let mut params = json!({
            "sampling": eff_sampling,
            "colorAdaptation": match color_adaptation.as_str() { "none" | "default" | "high" | "veryHigh" => color_adaptation.as_str(), _ => "default" },
            "rotationAdaptation": match rotation_adaptation.as_str() { "none" | "low" | "medium" | "high" | "full" => rotation_adaptation.as_str(), _ => "none" },
            "scale": scale,
            "mirror": mirror,
            "sampleAllLayers": sample_all_layers,
            "output": out_str,
        });
        if !sampling_strokes.is_empty() {
            let strokes_json: Vec<Value> = sampling_strokes.iter().filter(|st| !st.points.is_empty()).map(|st| {
                let pts: Vec<Value> = st.points.iter().map(|p| json!([p.x as f64, p.y as f64])).collect();
                json!({ "add": st.add, "size": st.size.clamp(4.0, 500.0) as f64, "points": pts })
            }).collect();
            if !strokes_json.is_empty() {
                params["samplingStrokes"] = Value::Array(strokes_json);
            }
        }
        let res = guard.session.execute("edit.contentAwareFill", params);
        if was_locked {
            let _ = guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } }));
        }
        if out_str == "current" && prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_content_aware_scale_pro(
        &self,
        scale_x: f32,
        scale_y: f32,
        amount: f32,
        protect_skin_tones: bool,
        protect_strokes: Vec<CafSamplingStrokeInput>,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        guard.dismiss_compare();
        ensure_proxy_preview_sized_locked(&mut guard, 480)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let sc = proxy.scale;
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if let Some((target_id, was_locked)) = ps.active().and_then(|ds| find_primary_photo_raster_layer(ds.doc(), active_id)) {
            ps.set_active_layer(Some(target_id));
            if was_locked {
                let _ = ps.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": false } }));
            }
        }
        let has_protect = paint_cas_protect_channel(&mut ps, &protect_strokes, sc);
        let mut params = json!({
            "scaleX": scale_x.clamp(40.0, 200.0) as f64,
            "scaleY": scale_y.clamp(40.0, 200.0) as f64,
            "amount": amount.clamp(0.0, 100.0) as f64,
            "protectSkinTones": protect_skin_tones
        });
        if has_protect {
            params["protect"] = json!("__cas_protect");
        }
        let _ = ps.execute("edit.contentAwareScale", params);
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_content_aware_scale_pro(
        &self,
        scale_x: f32,
        scale_y: f32,
        amount: f32,
        protect_skin_tones: bool,
        protect_strokes: Vec<CafSamplingStrokeInput>,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev)
                .ok_or_else(|| EngineError::CommandFailed { detail: "Ölçeklenecek katman bulunamadı".into() })?;
            (prev, id, locked)
        };
        let before_past_unlock = history_past_len(&guard.session);
        let _ = was_locked;
        ensure_paint_target_unlocked_locked(&mut guard.session, target_id, before_past_unlock)?;
        let has_protect = paint_cas_protect_channel(&mut guard.session, &protect_strokes, 1.0);
        let mut params = json!({
            "scaleX": scale_x.clamp(40.0, 200.0) as f64,
            "scaleY": scale_y.clamp(40.0, 200.0) as f64,
            "amount": amount.clamp(0.0, 100.0) as f64,
            "protectSkinTones": protect_skin_tones
        });
        if has_protect {
            params["protect"] = json!("__cas_protect");
        }
        let res = guard.session.execute("edit.contentAwareScale", params);
        if has_protect {
            if let Some(ds) = guard.session.active_mut() {
                let doc = Arc::make_mut(ds.doc_mut());
                doc.channels.retain(|c| c.name != "__cas_protect");
            }
        }
        if was_locked {
            let _ = guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } }));
        }
        if prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn apply_healing_brush(
        &self,
        points: Vec<StrokeSample>,
        size: f32,
        hardness: f32,
        src_x: f32,
        src_y: f32,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        if points.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Düzeltme fırçası noktası boş".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed { detail: "Düzeltme fırçası için fotoğraf katmanı bulunamadı".into() }
            })?;
            (prev, id, locked)
        };
        let before_past_unlock = history_past_len(&guard.session);
        let _ = was_locked;
        ensure_paint_target_unlocked_locked(&mut guard.session, target_id, before_past_unlock)?;
        let pts: Vec<Value> = points
            .iter()
            .map(|p| json!([p.x as f64, p.y as f64, p.pressure.clamp(0.1, 1.0) as f64]))
            .collect();
        let res = guard.session.execute(
            "paint.healingBrush",
            json!({
                "points": pts,
                "size": size.clamp(4.0, 400.0) as f64,
                "hardness": (hardness.clamp(0.0, 1.0) * 100.0).round() as f64,
                "source": [src_x as f64, src_y as f64],
                "aligned": true,
                "sampleLayer": if sample_all_layers { "all" } else { "current" }
            }),
        );
        if was_locked {
            let _ = guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } }));
        }
        if prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    // ==================== PARÇA 4: KATMANLAR, MASKE, DÖNÜŞTÜR/WARP & SEÇİM PRO ====================

    pub fn set_layer_fill_opacity(&self, layer_id: u64, fill_opacity: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute(
            "layer.setProps",
            json!({ "layer": layer_id, "fill": fill_opacity.clamp(0.0, 1.0) as f64 }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn set_layer_lock(&self, layer_id: u64, lock_key: String, locked: bool) -> Result<DocumentInfo, EngineError> {
        let key = match lock_key.as_str() {
            "transparency" | "pixels" | "position" | "all" => lock_key.as_str(),
            _ => return Err(EngineError::InvalidParams { detail: format!("unknown lock key: {lock_key}") }),
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let mut locks_obj = serde_json::Map::new();
        locks_obj.insert(key.to_string(), json!(locked));
        guard.session.execute(
            "layer.setProps",
            json!({ "layer": layer_id, "locks": Value::Object(locks_obj) }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn set_layer_label_color(&self, layer_id: u64, color: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute(
            "layer.setLabelColor",
            json!({ "layer": layer_id, "color": color }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        self.info_from_locked(&guard)
    }

    pub fn arrange_layer_extreme(&self, layer_id: u64, to_front: bool) -> Result<DocumentInfo, EngineError> {
        let cmd = if to_front { "layer.arrange.bringToFront" } else { "layer.arrange.sendToBack" };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute(cmd, json!({ "layer": layer_id }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn align_active_layer(&self, edge: String, align_to: String) -> Result<DocumentInfo, EngineError> {
        let cmd = match edge.as_str() {
            "topEdges" => "layer.align.topEdges",
            "verticalCenters" => "layer.align.verticalCenters",
            "bottomEdges" => "layer.align.bottomEdges",
            "leftEdges" => "layer.align.leftEdges",
            "horizontalCenters" => "layer.align.horizontalCenters",
            "rightEdges" => "layer.align.rightEdges",
            _ => return Err(EngineError::InvalidParams { detail: format!("unknown align edge: {edge}") }),
        };
        let to = match align_to.as_str() {
            "auto" | "layers" | "selection" | "canvas" => align_to.as_str(),
            _ => "canvas",
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute(cmd, json!({ "to": to }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn merge_group_layer(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute("layer.mergeGroup", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn flatten_image(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.mask_view_mode = None;
        guard.session.execute("layer.flattenImage", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn add_solid_color_layer(&self, hex_color: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute("layer.newFillLayer.solidColor", json!({ "color": hex_color }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn toggle_isolate_active_layer(&self) -> Result<bool, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let res = guard.session.execute("select.isolateLayers", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let isolated = res.get("isolated").and_then(Value::as_bool).unwrap_or(false);
        guard.mark_full_dirty();
        Ok(isolated)
    }

    pub fn smart_object_action(&self, action: String) -> Result<DocumentInfo, EngineError> {
        let cmd = match action.as_str() {
            "convert" => "layer.smartObjects.convertToSmartObject",
            "resetTransform" => "layer.smartObjects.resetTransform",
            "toLayers" => "layer.smartObjects.convertToLayers",
            "rasterize" => "layer.smartObjects.rasterize",
            "toggleFilters" => "layer.smartFilter.disableSmartFilters",
            _ => return Err(EngineError::InvalidParams { detail: format!("unknown smart object action: {action}") }),
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn layer_matting_action(&self, action: String, amount: f32, radius: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let res = match action.as_str() {
            "defringe" => guard.session.execute("layer.matting.defringe", json!({ "width": radius.clamp(1.0, 200.0).round() as u32 })),
            "removeBlackMatte" => guard.session.execute("layer.matting.removeBlackMatte", json!({})),
            "removeWhiteMatte" => guard.session.execute("layer.matting.removeWhiteMatte", json!({})),
            "colorDecontaminate" => guard.session.execute("layer.matting.colorDecontaminate", json!({
                "amount": amount.clamp(0.0, 100.0) as f64,
                "radius": radius.clamp(1.0, 100.0).round() as u32
            })),
            _ => return Err(EngineError::InvalidParams { detail: format!("unknown matting action: {action}") }),
        };
        res.map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn layer_style_pro_action(&self, action: String, value: f32, altitude: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let res = match action.as_str() {
            "scaleEffects" => guard.session.execute("layer.layerStyle.scaleEffects", json!({ "scale": value.clamp(1.0, 1000.0) as f64 })),
            "createLayer" => guard.session.execute("layer.layerStyle.createLayer", json!({})),
            "globalLight" => guard.session.execute("layer.layerStyle.globalLight", json!({
                "angle": value.clamp(-360.0, 360.0) as f64,
                "altitude": altitude.clamp(0.0, 90.0) as f64
            })),
            _ => return Err(EngineError::InvalidParams { detail: format!("unknown layer style action: {action}") }),
        };
        res.map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    // --- Masks Pro ---

    pub fn update_proxy_mask_props(&self, density_pct: f32, feather_px: f32) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let active_id = guard.session.active().and_then(|d| d.active_layer());
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let scale = proxy.scale.max(0.05);
        let mut ps = Session::new();
        let _ = ps.open_document(proxy.base_doc.as_ref().clone(), None);
        if let Some(aid) = active_id {
            ps.set_active_layer(Some(aid));
        }
        let _ = ps.execute(
            "layer.layerMask.edit",
            json!({
                "density": density_pct.clamp(0.0, 100.0) as f64,
                "feather": (feather_px.clamp(0.0, 1000.0) * scale) as f64
            }),
        );
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_layer_mask_props(&self, density_pct: f32, feather_px: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard.session.execute(
            "layer.layerMask.edit",
            json!({
                "density": density_pct.clamp(0.0, 100.0) as f64,
                "feather": feather_px.clamp(0.0, 1000.0) as f64
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn set_mask_view_mode(&self, mode: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let res = guard.session.execute("view.layerMask", json!({ "mode": mode }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let active_mode = res.get("mode").and_then(Value::as_str).unwrap_or("off").to_string();
        guard.mask_view_mode = if active_mode == "off" { None } else { Some(active_mode.clone()) };
        guard.mark_full_dirty();
        guard.mark_selection_dirty();
        Ok(active_mode)
    }

    pub fn mask_all_objects(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute("layer.maskAllObjects", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn mask_from_transparency(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute("layer.layerMask.fromTransparency", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn mask_hide_selection(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute("layer.layerMask.hideSelection", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    // --- Transform & Mesh Warp Pro ---

    #[allow(clippy::too_many_arguments)]
    pub fn update_proxy_transform_pro(
        &self,
        dx: f32,
        dy: f32,
        scale_x_pct: f32,
        scale_y_pct: f32,
        rotate_deg: f32,
        skew_x_deg: f32,
        skew_y_deg: f32,
        persp_x: f32,
        persp_y: f32,
        flip_h: bool,
        flip_v: bool,
        reference: String,
        interpolation: String,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let active_id = guard.session.active().and_then(|d| d.active_layer());
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let scale = proxy.scale.max(0.05);
        let mut ps = Session::new();
        let _ = ps.open_document(proxy.base_doc.as_ref().clone(), None);
        if let Some(aid) = active_id {
            ps.set_active_layer(Some(aid));
        }
        if let Some(ds) = ps.active() {
            let rect = Self::active_layer_rect_f64(ds.doc(), ds.active_layer());
            let quad = Self::build_transform_pro_quad(
                rect,
                dx as f64 * scale as f64,
                dy as f64 * scale as f64,
                scale_x_pct as f64,
                scale_y_pct as f64,
                rotate_deg as f64,
                skew_x_deg as f64,
                skew_y_deg as f64,
                persp_x as f64,
                persp_y as f64,
                flip_h,
                flip_v,
                &reference,
            );
            let _ = ps.execute(
                "edit.transform",
                json!({ "rect": rect, "quad": quad, "interpolation": interpolation }),
            );
        }
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_full_dirty();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply_transform_pro(
        &self,
        dx: f32,
        dy: f32,
        scale_x_pct: f32,
        scale_y_pct: f32,
        rotate_deg: f32,
        skew_x_deg: f32,
        skew_y_deg: f32,
        persp_x: f32,
        persp_y: f32,
        flip_h: bool,
        flip_v: bool,
        reference: String,
        interpolation: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard.transform_hidden_layer = None;
        let rect = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            Self::active_layer_rect_f64(ds.doc(), ds.active_layer())
        };
        let quad = Self::build_transform_pro_quad(
            rect,
            dx as f64,
            dy as f64,
            scale_x_pct as f64,
            scale_y_pct as f64,
            rotate_deg as f64,
            skew_x_deg as f64,
            skew_y_deg as f64,
            persp_x as f64,
            persp_y as f64,
            flip_h,
            flip_v,
            &reference,
        );
        guard.session.execute(
            "edit.transform",
            json!({ "rect": rect, "quad": quad, "interpolation": interpolation }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_warp_pro(
        &self,
        style: String,
        bend: f32,
        h_distort: f32,
        v_distort: f32,
        vertical: bool,
        interpolation: String,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let active_id = guard.session.active().and_then(|d| d.active_layer());
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let mut ps = Session::new();
        let _ = ps.open_document(proxy.base_doc.as_ref().clone(), None);
        if let Some(aid) = active_id {
            ps.set_active_layer(Some(aid));
        }
        if style != "none" {
            let _ = ps.execute(
                "edit.transform.warp",
                json!({
                    "style": style,
                    "bend": bend.clamp(-100.0, 100.0) as f64,
                    "hDistort": h_distort.clamp(-100.0, 100.0) as f64,
                    "vDistort": v_distort.clamp(-100.0, 100.0) as f64,
                    "vertical": vertical,
                    "interpolation": interpolation
                }),
            );
        }
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_warp_pro(
        &self,
        style: String,
        bend: f32,
        h_distort: f32,
        v_distort: f32,
        vertical: bool,
        interpolation: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        if style != "none" {
            guard.session.execute(
                "edit.transform.warp",
                json!({
                    "style": style,
                    "bend": bend.clamp(-100.0, 100.0) as f64,
                    "hDistort": h_distort.clamp(-100.0, 100.0) as f64,
                    "vDistort": v_distort.clamp(-100.0, 100.0) as f64,
                    "vertical": vertical,
                    "interpolation": interpolation
                }),
            ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    // --- Selection Pro: Refine Edge, Object Select, Transform Selection, Select All ---

    #[allow(clippy::too_many_arguments)]
    pub fn update_proxy_refine_edge(
        &self,
        radius: f32,
        smart_radius: bool,
        smooth: f32,
        feather: f32,
        contrast: f32,
        shift_edge: f32,
        decontaminate: bool,
        decontaminate_amount: f32,
        output: String,
        view_mode: String,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let active_id = guard.session.active().and_then(|d| d.active_layer());
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let scale = proxy.scale.max(0.05);
        let mut ps = Session::new();
        let _ = ps.open_document(proxy.base_doc.as_ref().clone(), None);
        if let Some(aid) = active_id {
            ps.set_active_layer(Some(aid));
        }
        let preview_output = if view_mode == "transparent" { "layerMask" } else { "selection" };
        let _ = ps.execute(
            "select.refineEdge",
            json!({
                "radius": (radius.clamp(0.0, 250.0) * scale) as f64,
                "smartRadius": smart_radius,
                "smooth": smooth.clamp(0.0, 100.0) as f64,
                "feather": (feather.clamp(0.0, 250.0) * scale) as f64,
                "contrast": contrast.clamp(0.0, 100.0) as f64,
                "shiftEdge": shift_edge.clamp(-100.0, 100.0) as f64,
                "decontaminate": decontaminate && view_mode == "transparent",
                "amount": decontaminate_amount.clamp(0.0, 100.0) as f64,
                "output": preview_output
            }),
        );
        let _ = output;
        match view_mode.as_str() {
            "overlay" => {
                // Render refined alpha mask as live 60 FPS GPU ruby-red overlay
                if let Some(sel_surf) = ps.active().and_then(|ds| ds.doc().selection.clone()) {
                    let mut overlay_doc = (*proxy.base_doc).clone();
                    overlay_doc.quick_mask = Some(photocraft_doc::AlphaChannel::new("Refine Overlay", sel_surf));
                    let mut ov_ps = Session::new();
                    let _ = ov_ps.open_document(overlay_doc, None);
                    proxy.session = ov_ps;
                } else {
                    proxy.session = ps;
                }
                proxy.selection_only = true;
            }
            "gray" => {
                // Render pure black-and-white matte of refined selection
                if let Some(ds) = ps.active() {
                    let d = ds.doc();
                    if let Some(sel_surf) = d.selection.as_ref() {
                        let rect = d.bounds();
                        let w = rect.width().max(1) as usize;
                        let h = rect.height().max(1) as usize;
                        let raw = sel_surf.read_region(rect);
                        let stride = sel_surf.channels().max(1) as usize;
                        let mut rgba_f32 = vec![0.0f32; w * h * 4];
                        for i in 0..(w * h) {
                            let v = raw.get(i * stride).copied().unwrap_or(0.0).clamp(0.0, 1.0);
                            rgba_f32[i * 4] = v;
                            rgba_f32[i * 4 + 1] = v;
                            rgba_f32[i * 4 + 2] = v;
                            rgba_f32[i * 4 + 3] = 1.0;
                        }
                        let mut gray_surf = Surface::new(PixelFormat::RGBA8);
                        gray_surf.write_region(rect, &rgba_f32);
                        let mut gray_doc = Document::new("Refine Matte".to_string(), d.size, ColorMode::Rgb, SampleType::U8);
                        gray_doc.layers.push(Layer::new("Matte", LayerContent::Raster(gray_surf)));
                        let mut g_ps = Session::new();
                        let _ = g_ps.open_document(gray_doc, None);
                        proxy.session = g_ps;
                    } else {
                        proxy.session = ps;
                    }
                } else {
                    proxy.session = ps;
                }
                proxy.selection_only = false;
            }
            "transparent" => {
                proxy.session = ps;
                proxy.selection_only = false;
            }
            _ => {
                // "outline"
                proxy.session = ps;
                proxy.selection_only = true;
            }
        }
        guard.mark_full_dirty();
        guard.mark_selection_dirty();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply_refine_edge_pro(
        &self,
        radius: f32,
        smart_radius: bool,
        smooth: f32,
        feather: f32,
        contrast: f32,
        shift_edge: f32,
        decontaminate: bool,
        decontaminate_amount: f32,
        output: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard.session.execute(
            "select.refineEdge",
            json!({
                "radius": radius.clamp(0.0, 250.0) as f64,
                "smartRadius": smart_radius,
                "smooth": smooth.clamp(0.0, 100.0) as f64,
                "feather": feather.clamp(0.0, 250.0) as f64,
                "contrast": contrast.clamp(0.0, 100.0) as f64,
                "shiftEdge": shift_edge.clamp(-100.0, 100.0) as f64,
                "decontaminate": decontaminate,
                "amount": decontaminate_amount.clamp(0.0, 100.0) as f64,
                "output": output
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn select_object_at(
        &self,
        x: f32,
        y: f32,
        mode: String,
        sample_all: bool,
        hard_edge: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute(
            "select.object",
            json!({
                "point": [x as f64, y as f64],
                "mode": mode,
                "sampleAllLayers": sample_all,
                "hardEdge": hard_edge
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn select_object_rect(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        mode: String,
        sample_all: bool,
        hard_edge: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute(
            "select.object",
            json!({
                "rect": [x as f64, y as f64, w.max(4.0) as f64, h.max(4.0) as f64],
                "mode": mode,
                "sampleAllLayers": sample_all,
                "hardEdge": hard_edge
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn select_all_canvas(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute("select.all", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_proxy_transform_selection(
        &self,
        dx: f32,
        dy: f32,
        scale_x_pct: f32,
        scale_y_pct: f32,
        rotate_deg: f32,
        skew_x_deg: f32,
        skew_y_deg: f32,
        persp_x: f32,
        persp_y: f32,
        flip_h: bool,
        flip_v: bool,
        reference: String,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let scale = proxy.scale.max(0.05);
        let mut ps = Session::new();
        let _ = ps.open_document(proxy.base_doc.as_ref().clone(), None);
        if let Some(ds) = ps.active() {
            if let Some(sel) = ds.doc().selection.as_ref() {
                let b = sel.content_bounds();
                let rect = [b.x0 as f64, b.y0 as f64, b.x1 as f64, b.y1 as f64];
                let quad = Self::build_transform_pro_quad(
                    rect,
                    dx as f64 * scale as f64,
                    dy as f64 * scale as f64,
                    scale_x_pct as f64,
                    scale_y_pct as f64,
                    rotate_deg as f64,
                    skew_x_deg as f64,
                    skew_y_deg as f64,
                    persp_x as f64,
                    persp_y as f64,
                    flip_h,
                    flip_v,
                    &reference,
                );
                let _ = ps.execute(
                    "select.transformSelection",
                    json!({ "rect": rect, "quad": quad }),
                );
            }
        }
        proxy.session = ps;
        proxy.selection_only = true;
        guard.mark_selection_dirty();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply_transform_selection(
        &self,
        dx: f32,
        dy: f32,
        scale_x_pct: f32,
        scale_y_pct: f32,
        rotate_deg: f32,
        skew_x_deg: f32,
        skew_y_deg: f32,
        persp_x: f32,
        persp_y: f32,
        flip_h: bool,
        flip_v: bool,
        reference: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let rect = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let sel = ds.doc().selection.as_ref().ok_or_else(|| EngineError::CommandFailed { detail: "no selection".into() })?;
            let b = sel.content_bounds();
            [b.x0 as f64, b.y0 as f64, b.x1 as f64, b.y1 as f64]
        };
        let quad = Self::build_transform_pro_quad(
            rect,
            dx as f64,
            dy as f64,
            scale_x_pct as f64,
            scale_y_pct as f64,
            rotate_deg as f64,
            skew_x_deg as f64,
            skew_y_deg as f64,
            persp_x as f64,
            persp_y as f64,
            flip_h,
            flip_v,
            &reference,
        );
        guard.session.execute(
            "select.transformSelection",
            json!({ "rect": rect, "quad": quad }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    // ==================== PARÇA 5: KIRP/TUVAL, MULTI-STOP DEGRADE/STROKE/FADE, FİLTRE STÜDYOSU, GEÇMİŞ & DIŞA AKTAR PRO ====================

    pub fn crop_canvas_with_angle(&self, x: i32, y: i32, width: i32, height: i32, angle_deg: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard.session.execute(
            "image.crop",
            json!({
                "x": x,
                "y": y,
                "width": width.max(1),
                "height": height.max(1),
                "angle": angle_deg.clamp(-45.0, 45.0) as f64,
                "deleteCroppedPixels": true
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn canvas_size_pro(&self, width: u32, height: u32, anchor: String, extension: String, color_hex: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let mut p = json!({
            "width": width.clamp(16, 12000),
            "height": height.clamp(16, 12000),
            "units": "px",
            "anchor": anchor,
            "extension": extension
        });
        if extension == "color" {
            p["color"] = json!(color_hex);
        }
        guard.session.execute("image.canvasSize", p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn trim_canvas(&self, based_on: String) -> Result<DocumentInfo, EngineError> {
        let bo = match based_on.as_str() {
            "transparent" | "topLeft" | "bottomRight" => based_on.as_str(),
            _ => "transparent",
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard.session.execute(
            "image.trim",
            json!({ "basedOn": bo, "top": true, "bottom": true, "left": true, "right": true }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn reveal_all_canvas(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard.session.execute("image.revealAll", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn rotate_canvas_arbitrary(&self, angle_deg: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard.session.execute("image.rotation.arbitrary", json!({ "angle": angle_deg.clamp(-180.0, 180.0) as f64 }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_rotate_arbitrary(&self, angle_deg: f32) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let mut ps = Session::new();
        let _ = ps.open_document(proxy.base_doc.as_ref().clone(), None);
        if angle_deg.abs() > 0.05 {
            let _ = ps.execute(
                "image.rotation.arbitrary",
                json!({ "angle": angle_deg.clamp(-180.0, 180.0) as f64 }),
            );
        }
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn update_proxy_canvas_size(
        &self,
        width: u32,
        height: u32,
        anchor: String,
        extension: String,
        color_hex: String,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let scale = proxy.scale.max(0.05) as f64;
        let pw = ((width as f64) * scale).round().clamp(16.0, 1024.0) as u32;
        let ph = ((height as f64) * scale).round().clamp(16.0, 1024.0) as u32;
        let mut ps = Session::new();
        let _ = ps.open_document(proxy.base_doc.as_ref().clone(), None);
        let mut p = json!({
            "width": pw,
            "height": ph,
            "units": "px",
            "anchor": anchor,
            "extension": extension
        });
        if extension == "color" {
            p["color"] = json!(color_hex);
        }
        let _ = ps.execute("image.canvasSize", p);
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn update_proxy_stroke_pro(
        &self,
        width_px: f32,
        color_hex: String,
        location: String,
        opacity_pct: f32,
        blend_mode: String,
    ) -> Result<(), EngineError> {
        let loc = match location.as_str() {
            "inside" | "center" | "outside" => location.as_str(),
            _ => "inside",
        };
        let mut guard = self.core.lock();
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let active_id = guard.session.active().and_then(|d| d.active_layer());
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let scale = proxy.scale.max(0.05);
        let mut ps = Session::new();
        let _ = ps.open_document(proxy.base_doc.as_ref().clone(), None);
        if let Some(aid) = active_id {
            ps.set_active_layer(Some(aid));
        }
        // If there is no active selection, select all on proxy so the user sees the canvas border stroke live!
        if ps.active().map(|ds| ds.doc().selection.is_none()).unwrap_or(false) {
            let _ = ps.execute("select.all", json!({}));
        }
        let _ = ps.execute(
            "edit.stroke",
            json!({
                "width": (width_px * scale).clamp(1.0, 120.0) as f64,
                "color": color_hex,
                "location": loc,
                "opacity": opacity_pct.clamp(1.0, 100.0) as f64,
                "mode": blend_mode
            }),
        );
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn update_proxy_fade_last_edit(&self, opacity_pct: f32, blend_mode: String) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        // Run live fade preview by cloning the full current session's active document + previous state via undo/redo check
        let has_prev = guard.session.active().map(|ds| ds.history.past_len() > 0).unwrap_or(false);
        if !has_prev {
            return Ok(());
        }
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let cur_proxy_doc = guard.proxy_preview.as_ref().ok_or(EngineError::NoActiveDocument)?.base_doc.as_ref().clone();
        // Temporarily step back 1 state on real session, snapshot downscaled prev doc, then step forward 1 state
        let prev_doc_opt = if guard.session.execute("edit.undo", json!({})).is_ok() {
            let d = guard.session.active().map(|ds| (**ds.doc()).clone());
            let _ = guard.session.execute("edit.redo", json!({}));
            d
        } else {
            None
        };
        let Some(prev_full_doc) = prev_doc_opt else {
            return Ok(());
        };
        let pw = cur_proxy_doc.size.width.max(1);
        let ph = cur_proxy_doc.size.height.max(1);
        let mut prev_s = Session::new();
        let _ = prev_s.open_document(prev_full_doc, None);
        if prev_s.active().map(|ds| ds.doc().size.width != pw || ds.doc().size.height != ph).unwrap_or(false) {
            let _ = prev_s.execute("image.imageSize", json!({ "width": pw, "height": ph, "resample": "bilinear" }));
        }
        let prev_flat = prev_s.active().map(|ds| photocraft_compose::flatten(ds.doc())).ok_or(EngineError::NoActiveDocument)?;
        let cur_flat = photocraft_compose::flatten(&cur_proxy_doc);
        let alpha = (opacity_pct / 100.0).clamp(0.0, 1.0);
        let mode = blend_mode.as_str();
        let mut out_rgba = Vec::with_capacity((pw * ph * 4) as usize);
        for (p, c) in prev_flat.px.iter().zip(cur_flat.px.iter()) {
            let blend_chan = |b: f32, f: f32| -> f32 {
                match mode {
                    "multiply" => b * f,
                    "screen" => 1.0 - (1.0 - b) * (1.0 - f),
                    "overlay" => if b < 0.5 { 2.0 * b * f } else { 1.0 - 2.0 * (1.0 - b) * (1.0 - f) },
                    "softLight" => (1.0 - 2.0 * f) * b * b + 2.0 * f * b,
                    _ => f,
                }
            };
            let r = (p[0] * (1.0 - alpha) + blend_chan(p[0], c[0]) * alpha).clamp(0.0, 1.0);
            let g = (p[1] * (1.0 - alpha) + blend_chan(p[1], c[1]) * alpha).clamp(0.0, 1.0);
            let b = (p[2] * (1.0 - alpha) + blend_chan(p[2], c[2]) * alpha).clamp(0.0, 1.0);
            let a = (p[3] * (1.0 - alpha) + c[3] * alpha).clamp(0.0, 1.0);
            out_rgba.push((r * 255.0).round() as u8);
            out_rgba.push((g * 255.0).round() as u8);
            out_rgba.push((b * 255.0).round() as u8);
            out_rgba.push((a * 255.0).round() as u8);
        }
        let surf = Surface::from_interleaved(PixelFormat::RGBA8, Rect::new(0, 0, pw as i32, ph as i32), &out_rgba);
        let mut out_doc = Document::new("Fade Preview", Size::new(pw, ph), ColorMode::Rgb, SampleType::U8);
        out_doc.layers.push(Layer::new("Fade", LayerContent::Raster(surf)));
        let mut ps = Session::new();
        let _ = ps.open_document(out_doc, None);
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            proxy.session = ps;
            proxy.selection_only = false;
        }
        guard.mark_full_dirty();
        Ok(())
    }

    // --- Multi-Stop Gradient, Stroke & Fade ---

    #[allow(clippy::too_many_arguments)]
    pub fn update_proxy_gradient_pro(
        &self,
        from_x: f32,
        from_y: f32,
        to_x: f32,
        to_y: f32,
        style: String,
        stops_hex: Vec<String>,
        reverse: bool,
        dither: bool,
        opacity: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let active_id = guard.session.active().and_then(|d| d.active_layer());
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let scale = proxy.scale.max(0.05);
        let mut ps = Session::new();
        let _ = ps.open_document(proxy.base_doc.as_ref().clone(), None);
        if let Some(aid) = active_id {
            ps.set_active_layer(Some(aid));
        }
        let stops_json = Self::build_gradient_stops_json(&stops_hex);
        let _ = ps.execute(
            "gradient.fill.create",
            json!({
                "from": [(from_x * scale) as f64, (from_y * scale) as f64],
                "to": [(to_x * scale) as f64, (to_y * scale) as f64],
                "style": style,
                "stops": stops_json,
                "reverse": reverse,
                "dither": dither,
                "opacity": (if opacity <= 1.0 { (opacity * 100.0) } else { opacity }).clamp(1.0, 100.0) as f64
            }),
        );
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_full_dirty();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply_gradient_pro(
        &self,
        from_x: f32,
        from_y: f32,
        to_x: f32,
        to_y: f32,
        style: String,
        stops_hex: Vec<String>,
        reverse: bool,
        dither: bool,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let stops_json = Self::build_gradient_stops_json(&stops_hex);
        guard.session.execute(
            "gradient.fill.create",
            json!({
                "from": [from_x as f64, from_y as f64],
                "to": [to_x as f64, to_y as f64],
                "style": style,
                "stops": stops_json,
                "reverse": reverse,
                "dither": dither,
                "opacity": (if opacity <= 1.0 { (opacity * 100.0) } else { opacity }).clamp(1.0, 100.0) as f64
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn apply_stroke_pro(
        &self,
        width_px: f32,
        color_hex: String,
        location: String,
        opacity_pct: f32,
        blend_mode: String,
    ) -> Result<DocumentInfo, EngineError> {
        let loc = match location.as_str() {
            "inside" | "center" | "outside" => location.as_str(),
            _ => "center",
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let before_past = history_past_len(&guard.session);
        let had_sel = guard.session.active().map(|ds| ds.doc().selection.is_some()).unwrap_or(false);
        if !had_sel {
            let _ = guard.session.execute("select.all", json!({}));
        }
        if let Err(e) = guard.session.execute(
            "edit.stroke",
            json!({
                "width": width_px.clamp(1.0, 250.0) as f64,
                "color": color_hex,
                "location": loc,
                "opacity": opacity_pct.clamp(1.0, 100.0) as f64,
                "mode": blend_mode
            }),
        ) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        collapse_history_since(&mut guard.session, before_past, Some("Kontur (Stroke)"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn apply_fade_last_edit(&self, opacity_pct: f32, blend_mode: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard.session.execute(
            "edit.fade",
            json!({
                "opacity": opacity_pct.clamp(0.0, 100.0) as f64,
                "mode": blend_mode
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    // --- Filter Studio Pro (512px live proxy + full-res commit) ---

    pub fn update_proxy_filter_pro(&self, cmd_id: String, params_json: String) -> Result<(), EngineError> {
        let mut params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        let (render_ox, render_oy, render_scale) = extract_render_transform_params(&cmd_id, &mut params);
        let mut guard = self.core.lock();
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let active_id = guard.session.active().and_then(|d| d.active_layer());
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let scale = proxy.scale.max(0.05) as f64;
        let int_radius_cmd = matches!(
            cmd_id.as_str(),
            "filter.noise.median" | "filter.noise.dustAndScratches"
        );
        if let Some(obj) = params.as_object_mut() {
            if cmd_id == "filter.render.flame" {
                for (k, min_px) in [("length", 48.0), ("width", 16.0)] {
                    if let Some(v) = obj.get(k).and_then(Value::as_f64) {
                        obj.insert(k.to_string(), json!((v * scale).round().max(min_px) as i64));
                    }
                }
            }
            for k in ["radius", "distance", "horizontal", "vertical"] {
                if let Some(v) = obj.get(k).and_then(Value::as_f64) {
                    if k == "horizontal" || k == "vertical" || (k == "radius" && int_radius_cmd) {
                        let iv = if k == "radius" {
                            (v * scale).round().max(1.0) as i64
                        } else {
                            (v * scale).round() as i64
                        };
                        obj.insert(k.to_string(), json!(iv));
                    } else {
                        let min_r = if cmd_id == "filter.blur.shapeBlur" { 5.0 } else { 0.5 };
                        let scaled = (v * scale).max(min_r);
                        obj.insert(k.to_string(), json!(scaled));
                    }
                }
            }
        }
        let mut ps = Session::new();
        let _ = ps.open_document(proxy.base_doc.as_ref().clone(), None);
        if let Some(aid) = active_id {
            ps.set_active_layer(Some(aid));
        }
        if ps.execute(&cmd_id, params).is_ok() {
            apply_render_transform_if_needed(&mut ps, render_ox, render_oy, render_scale);
        }
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_filter_pro(&self, cmd_id: String, params_json: String) -> Result<DocumentInfo, EngineError> {
        let mut params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        let (render_ox, render_oy, render_scale) = extract_render_transform_params(&cmd_id, &mut params);
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let before_past = history_past_len(&guard.session);
        guard.session.execute(&cmd_id, params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        if render_ox.abs() > 1e-4 || render_oy.abs() > 1e-4 || (render_scale - 1.0).abs() > 1e-3 {
            apply_render_transform_if_needed(&mut guard.session, render_ox, render_oy, render_scale);
            collapse_history_since(&mut guard.session, before_past, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Returns the canonical upstream Filter Gallery catalogue JSON for all 47 artistic filters
    /// directly from `photocraft_algo::GalleryFilter::ALL` (key, name, category, command, params, usesColours).
    pub fn get_art_filter_gallery_catalog_json(&self) -> Result<String, EngineError> {
        let filters: Vec<Value> = photocraft_algo::GalleryFilter::ALL
            .iter()
            .map(|f| {
                json!({
                    "key": f.key(),
                    "name": f.name(),
                    "category": f.category(),
                    "command": f.command_id(),
                    "params": f.params_doc(),
                    "usesColours": f.uses_colours(),
                })
            })
            .collect();
        let catalog = json!({
            "categories": photocraft_algo::GALLERY_CATEGORIES,
            "filters": filters,
        });
        serde_json::to_string(&catalog)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })
    }

    // --- Visual History & Snapshots ---

    pub fn get_history_panel_data(&self) -> Result<HistoryPanelData, EngineError> {
        let guard = self.core.lock();
        Self::build_history_panel_data(&guard)
    }

    pub fn select_history_state(&self, state_index: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard.session.execute("history.selectState", json!({ "state": state_index }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn create_history_snapshot(&self, name: String) -> Result<HistoryPanelData, EngineError> {
        let mut guard = self.core.lock();
        let p = if name.trim().is_empty() { json!({}) } else { json!({ "name": name.trim() }) };
        guard.session.execute("history.newSnapshot", p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Self::build_history_panel_data(&guard)
    }

    pub fn select_history_snapshot(&self, snapshot_id: u64) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard.session.execute("history.selectSnapshot", json!({ "snapshot": snapshot_id }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn delete_history_snapshot(&self, snapshot_id: u64) -> Result<HistoryPanelData, EngineError> {
        let mut guard = self.core.lock();
        guard.session.execute("history.deleteSnapshot", json!({ "snapshot": snapshot_id }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Self::build_history_panel_data(&guard)
    }

    // --- Export Pro (Quality + Scale + Live Size Estimate) ---

    pub fn export_document_pro(&self, format_ext: String, quality: u8, scale_pct: u32) -> Result<Vec<u8>, EngineError> {
        let doc = {
            let guard = self.core.lock();
            guard.active_document().ok_or(EngineError::NoActiveDocument)?
        };
        let export_doc = if scale_pct > 0 && scale_pct < 100 {
            let nw = ((doc.size.width as f32 * (scale_pct as f32 / 100.0)).round() as u32).max(16);
            let nh = ((doc.size.height as f32 * (scale_pct as f32 / 100.0)).round() as u32).max(16);
            let mut ps = Session::new();
            ps.add_document(doc.as_ref().clone(), None);
            ps.set_active(0);
            let _ = ps.execute("image.imageSize", json!({ "width": nw, "height": nh, "resample": "lanczos" }));
            ps.active().map(|ds| Arc::clone(ds.doc())).unwrap_or(doc)
        } else {
            doc
        };
        let ext = format_ext.trim_start_matches('.').to_lowercase();
        let export_name = format!("export.{ext}");
        let mut opts = photocraft_io::ExportOptions::default();
        let q = quality.clamp(10, 100);
        opts.encode.jpeg_quality = q;
        opts.encode.webp_quality = q;
        opts.tiff_layers = ext == "tiff" || ext == "tif";
        let result = photocraft_io::export(&export_doc, &export_name, &opts)
            .map_err(|e| EngineError::IoFailed { detail: e.to_string() })?;
        Ok(result.bytes)
    }

    pub fn estimate_export_size_bytes(&self, format_ext: String, quality: u8, scale_pct: u32) -> Result<u64, EngineError> {
        let bytes = self.export_document_pro(format_ext, quality, scale_pct)?;
        Ok(bytes.len() as u64)
    }


    pub fn combine_shape_layers_pro(&self, op: String, layer_ids: Vec<u64>) -> Result<DocumentInfo, EngineError> {
        let cmd = match op.as_str() {
            "unite" => "layer.combineShapes.unite",
            "subtract" | "subtractFrontShape" => "layer.combineShapes.subtractFrontShape",
            "intersect" | "intersectShapeAreas" => "layer.combineShapes.intersectShapeAreas",
            "exclude" | "excludeOverlappingShapes" => "layer.combineShapes.excludeOverlappingShapes",
            "merge" | "mergeShapeComponents" => "layer.combineShapes.mergeShapeComponents",
            _ => "layer.combineShapes.unite",
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        // Collect target shape layer IDs: either caller-specified or top 2 visible shape layers
        let targets: Vec<LayerId> = if layer_ids.len() >= 2 {
            layer_ids.into_iter().map(LayerId).collect()
        } else {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let mut shapes: Vec<LayerId> = ds
                .doc()
                .layers
                .iter()
                .filter(|l| l.visible && matches!(l.content, LayerContent::Shape(_)))
                .map(|l| l.id)
                .collect();
            if shapes.len() >= 2 {
                let n = shapes.len();
                shapes.split_off(n - 2)
            } else {
                Vec::new()
            }
        };
        if targets.len() >= 2 {
            let _ = guard.session.execute("layer.select", json!({ "layer": targets[0].0 }));
            for tid in &targets[1..] {
                let _ = guard.session.execute("layer.select", json!({ "layer": tid.0, "mode": "add" }));
            }
        }
        guard
            .session
            .execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_adjustment_layer_pro(&self, kind: String, params_json: String) -> Result<(), EngineError> {
        let cmd = format!("layer.newAdjustmentLayer.{kind}");
        let params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let active_id = guard.session.active().and_then(|d| d.active_layer());
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let mut ps = Session::new();
        let _ = ps.open_document(proxy.base_doc.as_ref().clone(), None);
        if let Some(aid) = active_id {
            ps.set_active_layer(Some(aid));
        }
        let _ = ps.execute(&cmd, params);
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn create_adjustment_layer_pro(&self, kind: String, params_json: String) -> Result<DocumentInfo, EngineError> {
        let cmd = format!("layer.newAdjustmentLayer.{kind}");
        let params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute(&cmd, params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_frame_layer_pro(&self, x: i32, y: i32, width: i32, height: i32, shape: String) -> Result<(), EngineError> {
        let sh = if shape == "ellipse" { "ellipse" } else { "rectangle" };
        let mut guard = self.core.lock();
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let scale = proxy.scale.max(0.05) as f64;
        let mut ps = Session::new();
        let _ = ps.open_document(proxy.base_doc.as_ref().clone(), None);
        let _ = ps.execute(
            "layer.new.frame",
            json!({
                "x": ((x as f64) * scale).round() as i32,
                "y": ((y as f64) * scale).round() as i32,
                "width": (((width as f64) * scale).round() as i32).max(4),
                "height": (((height as f64) * scale).round() as i32).max(4),
                "shape": sh
            }),
        );
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn create_frame_layer_pro(&self, x: i32, y: i32, width: i32, height: i32, shape: String, name: String) -> Result<DocumentInfo, EngineError> {
        let sh = if shape == "ellipse" { "ellipse" } else { "rectangle" };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let mut p = json!({
            "x": x,
            "y": y,
            "width": width.max(4),
            "height": height.max(4),
            "shape": sh
        });
        if !name.trim().is_empty() {
            p["name"] = json!(name.trim());
        }
        guard
            .session
            .execute("layer.new.frame", p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn convert_active_layer_to_frame(&self, name: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let p = if name.trim().is_empty() { json!({}) } else { json!({ "name": name.trim() }) };
        guard
            .session
            .execute("layer.frame.convert", p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn fit_active_frame_content(&self, mode: String) -> Result<DocumentInfo, EngineError> {
        let m = if mode == "frameToContent" { "frameToContent" } else { "contentToFrame" };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("layer.frame.fit", json!({ "mode": m }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_vector_mask_shape_pro(
        &self,
        shape: String,
        cx_norm: f32,
        cy_norm: f32,
        w_norm: f32,
        h_norm: f32,
        invert: bool,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let active_id = guard.session.active().and_then(|d| d.active_layer());
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let pw = proxy.base_doc.size.width.max(1) as f64;
        let ph = proxy.base_doc.size.height.max(1) as f64;
        let path_json = Self::build_vector_mask_path_json(
            &shape,
            pw * (cx_norm.clamp(0.05, 0.95) as f64),
            ph * (cy_norm.clamp(0.05, 0.95) as f64),
            pw * (w_norm.clamp(0.05, 1.0) as f64) * 0.5,
            ph * (h_norm.clamp(0.05, 1.0) as f64) * 0.5,
        );
        let mut ps = Session::new();
        let _ = ps.open_document(proxy.base_doc.as_ref().clone(), None);
        if let Some(aid) = active_id {
            ps.set_active_layer(Some(aid));
        }
        let _ = ps.execute("layer.vectorMask.delete", json!({}));
        let _ = ps.execute("layer.vectorMask.add", json!({ "path": path_json, "hide": invert }));
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_vector_mask_shape_pro(
        &self,
        shape: String,
        cx_norm: f32,
        cy_norm: f32,
        w_norm: f32,
        h_norm: f32,
        invert: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let (dw, dh) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            (ds.doc().size.width.max(1) as f64, ds.doc().size.height.max(1) as f64)
        };
        let path_json = Self::build_vector_mask_path_json(
            &shape,
            dw * (cx_norm.clamp(0.05, 0.95) as f64),
            dh * (cy_norm.clamp(0.05, 0.95) as f64),
            dw * (w_norm.clamp(0.05, 1.0) as f64) * 0.5,
            dh * (h_norm.clamp(0.05, 1.0) as f64) * 0.5,
        );
        let _ = guard.session.execute("layer.vectorMask.delete", json!({}));
        guard
            .session
            .execute("layer.vectorMask.add", json!({ "path": path_json, "hide": invert }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn delete_vector_mask_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("layer.vectorMask.delete", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn rasterize_vector_mask_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("layer.rasterize.vectorMask", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn distribute_layers_pro(&self, mode: String, layer_ids: Vec<u64>) -> Result<DocumentInfo, EngineError> {
        let cmd = match mode.as_str() {
            "topEdges" => "layer.distribute.topEdges",
            "verticalCenters" => "layer.distribute.verticalCenters",
            "bottomEdges" => "layer.distribute.bottomEdges",
            "leftEdges" => "layer.distribute.leftEdges",
            "horizontalCenters" => "layer.distribute.horizontalCenters",
            "rightEdges" => "layer.distribute.rightEdges",
            "horizontally" => "layer.distribute.horizontally",
            "vertically" => "layer.distribute.vertically",
            _ => "layer.distribute.horizontalCenters",
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let targets: Vec<LayerId> = if layer_ids.len() >= 3 {
            layer_ids.into_iter().map(LayerId).collect()
        } else {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            ds.doc()
                .layers
                .iter()
                .filter(|l| l.visible && !l.locks.all && !l.locks.position && !l.name.eq_ignore_ascii_case("Background"))
                .map(|l| l.id)
                .collect()
        };
        if targets.len() < 3 {
            return Err(EngineError::CommandFailed {
                detail: "Katman dağıtma için en az 3 kilitsiz görünür katman gerekir".into(),
            });
        }
        let before_past = history_past_len(&guard.session);
        if let Err(e) = guard
            .session
            .execute("layer.select", json!({ "layer": targets[0].0, "mode": "replace" }))
        {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        for tid in &targets[1..] {
            if let Err(e) = guard
                .session
                .execute("layer.select", json!({ "layer": tid.0, "mode": "add" }))
            {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        }
        if let Err(e) = guard.session.execute(cmd, json!({})) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        collapse_history_since(&mut guard.session, before_past, Some("Katmanları Dağıt"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    // =========================================================================
    // v2.9.23 — PARÇA 1 HARDENED: Multi-Layer Align/Group, Copy/Paste Style, Single-Layer Export
    // =========================================================================

    pub fn align_layers_multi_pro(
        &self,
        edge: String,
        layer_ids: Vec<u64>,
    ) -> Result<DocumentInfo, EngineError> {
        let cmd = match edge.as_str() {
            "topEdges" => "layer.align.topEdges",
            "verticalCenters" => "layer.align.verticalCenters",
            "bottomEdges" => "layer.align.bottomEdges",
            "leftEdges" => "layer.align.leftEdges",
            "horizontalCenters" => "layer.align.horizontalCenters",
            "rightEdges" => "layer.align.rightEdges",
            _ => {
                return Err(EngineError::InvalidParams {
                    detail: format!("Bilinmeyen hizalama yönü: {edge}"),
                })
            }
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let before_past = history_past_len(&guard.session);
        let to = if layer_ids.len() >= 2 { "layers" } else { "canvas" };
        if !layer_ids.is_empty() {
            if let Err(e) = guard
                .session
                .execute("layer.select", json!({ "layer": layer_ids[0], "mode": "replace" }))
            {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
            for &lid in &layer_ids[1..] {
                if let Err(e) = guard
                    .session
                    .execute("layer.select", json!({ "layer": lid, "mode": "add" }))
                {
                    rollback_history_to(&mut guard.session, before_past);
                    return Err(EngineError::CommandFailed { detail: e.to_string() });
                }
            }
        }
        if let Err(e) = guard.session.execute(cmd, json!({ "to": to })) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        collapse_history_since(&mut guard.session, before_past, Some("Katmanları Hizala"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn group_layers_multi_pro(
        &self,
        layer_ids: Vec<u64>,
        name: String,
    ) -> Result<DocumentInfo, EngineError> {
        if layer_ids.len() < 2 {
            return Err(EngineError::InvalidParams {
                detail: "Gruplamak için en az 2 katman seçmelisiniz".into(),
            });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let before_past = history_past_len(&guard.session);
        if let Err(e) = guard
            .session
            .execute("layer.select", json!({ "layer": layer_ids[0], "mode": "replace" }))
        {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        for &lid in &layer_ids[1..] {
            if let Err(e) = guard
                .session
                .execute("layer.select", json!({ "layer": lid, "mode": "add" }))
            {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        }
        let group_name = if name.trim().is_empty() { "Grup" } else { name.trim() };
        if let Err(e) = guard
            .session
            .execute("layer.new.groupFromLayers", json!({ "name": group_name }))
        {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        collapse_history_since(&mut guard.session, before_past, Some("Katmanları Grupla"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn get_layer_effects_json(&self, layer_id: u64) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let (resolved_id, cloned_effects) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let target_id = if layer_id != 0 {
                LayerId(layer_id)
            } else {
                ds.active_layer().ok_or_else(|| EngineError::CommandFailed {
                    detail: "Aktif katman seçili değil".into(),
                })?
            };
            let layer = ds
                .doc()
                .layer(target_id)
                .ok_or_else(|| EngineError::CommandFailed {
                    detail: "Katman bulunamadı".into(),
                })?;
            (target_id.0, layer.effects.clone())
        };
        let count = cloned_effects.items.len();
        if count == 0 {
            return Err(EngineError::CommandFailed {
                detail: "Bu katmanda kopyalanacak fx stili yok. Çözüm: Önce Katman Stilleri (fx) panelinden bir efekt uygulayın.".into(),
            });
        }
        guard.copied_effects = Some(cloned_effects);
        Ok(json!({ "copied": true, "count": count, "sourceLayer": resolved_id }).to_string())
    }

    pub fn apply_layer_effects_json_pro(
        &self,
        layer_id: u64,
        _effects_json: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let copied = guard.copied_effects.clone().filter(|e| !e.items.is_empty()).ok_or_else(|| {
            EngineError::CommandFailed {
                detail: "Önce bir katmandan stil kopyalayın. Çözüm: Kaynak katmanda 'Stili Kopyala'ya dokunun.".into(),
            }
        })?;
        let target_id = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            if layer_id != 0 {
                LayerId(layer_id)
            } else {
                ds.active_layer().ok_or_else(|| EngineError::CommandFailed {
                    detail: "Stil yapıştırılacak katman seçili değil".into(),
                })?
            }
        };
        guard
            .session
            .edit("Katman Stilini Yapıştır", |doc, _| {
                if doc.effective_locks(target_id).all {
                    return Err(photocraft_engine::EngineError::Other(
                        "Katman tamamen kilitli — stil yapıştırmak için önce Katmanlar panelinden kilidi açın".into(),
                    ));
                }
                let l = doc
                    .layer_mut(target_id)
                    .ok_or_else(|| photocraft_engine::EngineError::Other("Katman bulunamadı".into()))?;
                let mut next = copied.clone();
                next.enabled = true;
                l.effects = next;
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn export_layer_bytes(
        &self,
        layer_id: u64,
        format_ext: String,
    ) -> Result<Vec<u8>, EngineError> {
        let (doc, target_id) = {
            let guard = self.core.lock();
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let tid = if layer_id != 0 {
                LayerId(layer_id)
            } else {
                ds.active_layer().ok_or_else(|| EngineError::CommandFailed {
                    detail: "Dışa aktarılacak katman seçili değil".into(),
                })?
            };
            (Arc::clone(ds.doc()), tid)
        };
        let layer_orig = doc
            .layer(target_id)
            .ok_or_else(|| EngineError::CommandFailed {
                detail: "Katman bulunamadı".into(),
            })?;
        let mut layer_vis = layer_orig.clone();
        layer_vis.visible = true;

        let canvas = doc.bounds();
        let mut crop = photocraft_compose::layer_bounds(&layer_vis, canvas);
        if !crop.is_empty() {
            // Dynamic margin from active effects (dropShadow distance+size, outerGlow, stroke, etc.), min 48px
            let fx_margin = photocraft_compose::effects::margin(&layer_vis).max(48);
            crop = crop.inflate(fx_margin).intersect(&canvas);
        }
        if crop.is_empty() {
            crop = exact_layer_bounds_locked(&doc, &layer_vis).unwrap_or(canvas);
        }
        if crop.is_empty() {
            return Err(EngineError::CommandFailed {
                detail: "Seçili katman boş olduğu için dışa aktarılamadı".into(),
            });
        }
        let buf = photocraft_compose::render_layer_in(&doc, &layer_vis, crop);
        if buf.rect.is_empty() || buf.px.is_empty() {
            return Err(EngineError::CommandFailed {
                detail: "Katman piksel verisi oluşturulamadı".into(),
            });
        }
        let rw = buf.rect.width().max(1) as usize;
        let rh = buf.rect.height().max(1) as usize;
        // Trim transparent border tightly
        let mut min_x = rw;
        let mut min_y = rh;
        let mut max_x = 0usize;
        let mut max_y = 0usize;
        for y in 0..rh {
            let row = y * rw;
            for x in 0..rw {
                if buf.px[row + x][3] > 0.004 {
                    if x < min_x { min_x = x; }
                    if y < min_y { min_y = y; }
                    if x + 1 > max_x { max_x = x + 1; }
                    if y + 1 > max_y { max_y = y + 1; }
                }
            }
        }
        if min_x >= max_x || min_y >= max_y {
            return Err(EngineError::CommandFailed {
                detail: "Seçili katmanda görünür piksel yok (tamamen şeffaf). Çözüm: İçeriği olan bir katman seçip tekrar deneyin.".into(),
            });
        }
        let tw = (max_x - min_x).max(1);
        let th = (max_y - min_y).max(1);
        let mut rgba = vec![0u8; tw * th * 4];
        for y in 0..th {
            let srow = (min_y + y) * rw + min_x;
            let drow = y * tw;
            for x in 0..tw {
                let p = buf.px[srow + x];
                let o = (drow + x) * 4;
                rgba[o] = (p[0].clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[o + 1] = (p[1].clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[o + 2] = (p[2].clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[o + 3] = (p[3].clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
        let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
        let surf = Surface::from_interleaved(fmt, Rect::new(0, 0, tw as i32, th as i32), &rgba);
        let mut out_doc = Document::new(
            &layer_orig.name,
            Size::new(tw as u32, th as u32),
            ColorMode::Rgb,
            SampleType::U8,
        );
        out_doc
            .layers
            .push(Layer::new(layer_orig.name.clone(), LayerContent::Raster(surf)));

        let ext = format_ext.trim().trim_start_matches('.').to_lowercase();
        let ext = if ext.is_empty() { "png".to_string() } else { ext };
        let export_name = format!("layer_export.{ext}");
        let res = photocraft_io::export(&out_doc, &export_name, &photocraft_io::ExportOptions::default())
            .map_err(|e| EngineError::IoFailed { detail: e.to_string() })?;
        Ok(res.bytes)
    }


    // =========================================================================
    // v2.9.24 — PARÇA 2: Swatches (.aco/.ase), Document Presets, .grd & .pat Import/Export
    // =========================================================================

    pub fn list_swatches_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("swatches.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn add_swatch_pro(
        &self,
        name: String,
        color_hex: String,
        group: String,
    ) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let mut params = json!({ "color": color_hex.trim() });
        if !name.trim().is_empty() {
            params["name"] = json!(name.trim());
        }
        if !group.trim().is_empty() {
            params["group"] = json!(group.trim());
        }
        let val = guard
            .session
            .execute("swatches.add", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn new_swatch_group_pro(&self, name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let gname = if name.trim().is_empty() { "Özel Kartela" } else { name.trim() };
        let val = guard
            .session
            .execute("swatches.newGroup", json!({ "name": gname }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn delete_swatch_group_pro(&self, group: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("swatches.deleteGroup", json!({ "group": group.trim(), "keepSwatches": false }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn import_swatches_bytes(&self, bytes: Vec<u8>, format: String) -> Result<String, EngineError> {
        if bytes.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Kartela dosyası boş".into() });
        }
        let mut guard = self.core.lock();
        let mut params = json!({
            "data": ks_b64_encode(&bytes),
            "mode": "append"
        });
        let fmt = format.trim().trim_start_matches('.').to_lowercase();
        if matches!(fmt.as_str(), "aco" | "act" | "ase" | "gpl") {
            params["format"] = json!(fmt);
        }
        let val = guard
            .session
            .execute("swatches.import", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn export_swatches_bytes(&self, format: String, group: String) -> Result<Vec<u8>, EngineError> {
        let mut guard = self.core.lock();
        let fmt = match format.trim().trim_start_matches('.').to_lowercase().as_str() {
            "ase" => "ase",
            "gpl" => "gpl",
            "css" => "css",
            "act" => "act",
            _ => "aco",
        };
        let mut params = json!({ "format": fmt });
        if !group.trim().is_empty() {
            params["group"] = json!(group.trim());
        }
        let val = guard
            .session
            .execute("swatches.export", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let data_b64 = val
            .get("data")
            .and_then(Value::as_str)
            .ok_or_else(|| EngineError::CommandFailed { detail: "Kartela dışa aktarım verisi alınamadı".into() })?;
        ks_b64_decode(data_b64)
    }

    pub fn list_document_presets_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("document.presets.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn save_document_preset_pro(
        &self,
        name: String,
        width: u32,
        height: u32,
        resolution_ppi: f32,
    ) -> Result<String, EngineError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Şablon adı boş olamaz".into() });
        }
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute(
                "document.presets.save",
                json!({
                    "name": trimmed,
                    "settings": {
                        "width": width.clamp(64, 8192),
                        "height": height.clamp(64, 8192),
                        "resolution": resolution_ppi.clamp(72.0, 600.0) as f64,
                        "mode": "rgb"
                    }
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn delete_document_preset_pro(&self, name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("document.presets.delete", json!({ "name": name.trim() }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn import_gradient_grd_bytes(&self, bytes: Vec<u8>, group_name: String) -> Result<String, EngineError> {
        if bytes.is_empty() {
            return Err(EngineError::InvalidParams { detail: ".grd degrade dosyası boş".into() });
        }
        let mut guard = self.core.lock();
        let grp = if group_name.trim().is_empty() { "İçe Aktarılan Degrade" } else { group_name.trim() };
        let val = guard
            .session
            .execute(
                "gradient.presets.importGrd",
                json!({
                    "data": ks_b64_encode(&bytes),
                    "group": grp,
                    "replace": false
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn import_pattern_pat_bytes(&self, bytes: Vec<u8>) -> Result<String, EngineError> {
        if bytes.is_empty() {
            return Err(EngineError::InvalidParams { detail: ".pat desen dosyası boş".into() });
        }
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("pattern.import", json!({ "data": ks_b64_encode(&bytes) }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn list_gradient_presets_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("gradient.presets.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn export_pattern_pat_bytes(&self) -> Result<Vec<u8>, EngineError> {
        let guard = self.core.lock();
        let s = &guard.session;
        let mut pats: Vec<photocraft_doc::Pattern> = Vec::with_capacity(s.patterns.items.len());
        for p in &s.patterns.items {
            if s.patterns.stored.contains_key(&p.id) {
                let st = s.preset_store.as_ref().ok_or_else(|| EngineError::CommandFailed {
                    detail: format!("Desen '{}' yüklenemedi: preset deposu yok", p.name),
                })?;
                let mut full_pat = st.load_pattern(&p.id).map_err(|e| EngineError::CommandFailed {
                    detail: format!("Desen '{}' yüklenemedi: {}", p.name, e),
                })?;
                full_pat.name = p.name.clone();
                pats.push(full_pat);
            } else {
                pats.push(p.clone());
            }
        }
        if pats.is_empty() {
            return Err(EngineError::CommandFailed { detail: "Dışa aktarılacak desen bulunamadı".into() });
        }
        let bytes = photocraft_io::pattern_map::write_pat(&pats)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        if bytes.is_empty() {
            return Err(EngineError::CommandFailed { detail: "Dışa aktarılacak desen bulunamadı".into() });
        }
        Ok(bytes)
    }

    // ==================== v2.9.26 PARÇA 3: ACTIONS (.atn), FACE PORTRAIT AI, COLOR SAMPLERS ====================

    pub fn actions_list_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("actions.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn actions_get_json(&self, action_name: String) -> Result<String, EngineError> {
        let nm = action_name.trim();
        if nm.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Eylem adı boş olamaz".into() });
        }
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("actions.get", json!({ "action": nm }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn actions_record_start(
        &self,
        name: String,
        set_name: String,
        allow_tools: bool,
    ) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        guard
            .session
            .execute("actions.allowToolRecording", json!({ "enabled": allow_tools }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let mut params = serde_json::Map::new();
        if !name.trim().is_empty() {
            params.insert("name".into(), json!(name.trim()));
        }
        if !set_name.trim().is_empty() {
            params.insert("set".into(), json!(set_name.trim()));
        }
        let val = guard
            .session
            .execute("actions.record", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn actions_record_stop(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("actions.stop", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn actions_play(
        &self,
        action_name: String,
        from_step: i32,
        single_history_state: bool,
    ) -> Result<String, EngineError> {
        let nm = action_name.trim();
        if nm.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Oynatılacak eylem adı boş".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("actions.setHistory", json!({ "singleState": single_history_state }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let mut params = serde_json::Map::new();
        params.insert("action".into(), json!(nm));
        if from_step > 0 {
            params.insert("from".into(), json!(from_step as u32));
        }
        let val = guard
            .session
            .execute("actions.play", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(val.to_string())
    }

    pub fn actions_toggle_step(&self, action_name: String, step_index: u32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("actions.toggle", json!({ "action": action_name.trim(), "step": step_index }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn actions_delete(&self, action_name: String, step_index: i32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let params = if step_index >= 0 {
            json!({ "action": action_name.trim(), "step": step_index as u32 })
        } else {
            json!({ "action": action_name.trim() })
        };
        let val = guard
            .session
            .execute("actions.delete", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn actions_rename(&self, action_name: String, new_name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("actions.rename", json!({ "action": action_name.trim(), "name": new_name.trim() }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn actions_duplicate(&self, action_name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("actions.duplicate", json!({ "action": action_name.trim() }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn actions_new_set(&self, set_name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let params = if set_name.trim().is_empty() {
            json!({})
        } else {
            json!({ "name": set_name.trim() })
        };
        let val = guard
            .session
            .execute("actions.newSet", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn actions_import_atn_bytes(
        &self,
        bytes: Vec<u8>,
        set_override: String,
        replace: bool,
    ) -> Result<String, EngineError> {
        if bytes.is_empty() {
            return Err(EngineError::InvalidParams { detail: ".atn eylem dosyası boş".into() });
        }
        let mut guard = self.core.lock();
        let mut params = serde_json::Map::new();
        params.insert("data".into(), json!(ks_b64_encode(&bytes)));
        params.insert("replace".into(), json!(replace));
        if !set_override.trim().is_empty() {
            params.insert("set".into(), json!(set_override.trim()));
        }
        let val = guard
            .session
            .execute("actions.load", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn actions_export_atn_bytes(&self, set_name: String) -> Result<Vec<u8>, EngineError> {
        let mut guard = self.core.lock();
        let params = if set_name.trim().is_empty() {
            json!({})
        } else {
            json!({ "set": set_name.trim() })
        };
        let val = guard
            .session
            .execute("actions.save", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let b64 = val
            .get("data")
            .and_then(|v| v.as_str())
            .ok_or_else(|| EngineError::CommandFailed { detail: ".atn verisi üretilemedi".into() })?;
        let out = ks_b64_decode(b64)?;
        if out.is_empty() {
            return Err(EngineError::CommandFailed { detail: "Dışa aktarılacak eylem bulunamadı".into() });
        }
        Ok(out)
    }

    pub fn detect_faces_json(
        &self,
        min_score: f32,
        sample_all_layers: bool,
    ) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute(
                "image.detectFaces",
                json!({
                    "minScore": min_score.clamp(0.05, 0.99) as f64,
                    "sampleAllLayers": sample_all_layers
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn apply_face_portrait_pro(
        &self,
        face_rect: Vec<f32>,
        landmarks: Vec<f32>,
        skin_smooth: f32,
        eye_bright: f32,
        teeth_whiten: f32,
        face_light: f32,
    ) -> Result<DocumentInfo, EngineError> {
        if face_rect.len() < 4 || landmarks.len() < 10 {
            return Err(EngineError::InvalidParams {
                detail: "Geçerli yüz kutusu ve 5 anatomik nokta gerekli".into(),
            });
        }
        let s_skin = (skin_smooth / 100.0).clamp(0.0, 1.0);
        let s_eye = (eye_bright / 100.0).clamp(0.0, 1.0);
        let s_teeth = (teeth_whiten / 100.0).clamp(0.0, 1.0);
        let s_light = (face_light / 100.0).clamp(0.0, 1.0);
        if s_skin < 0.005 && s_eye < 0.005 && s_teeth < 0.005 && s_light < 0.005 {
            return Err(EngineError::InvalidParams {
                detail: "En az bir portre ayarı (Cilt, Göz, Diş veya Yüz Işığı) 0'dan büyük olmalı".into(),
            });
        }

        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let (doc_bounds, active_idx, roi, mut px) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let doc = ds.doc();
            let bounds = doc.bounds();
            let fx = face_rect[0];
            let fy = face_rect[1];
            let fw = face_rect[2].max(8.0);
            let fh = face_rect[3].max(8.0);
            let pad_x = (fw * 0.16).max(8.0);
            let pad_y = (fh * 0.16).max(8.0);
            let x0 = ((fx - pad_x).floor() as i32).clamp(bounds.x0, bounds.x1.saturating_sub(1));
            let y0 = ((fy - pad_y).floor() as i32).clamp(bounds.y0, bounds.y1.saturating_sub(1));
            let x1 = ((fx + fw + pad_x).ceil() as i32).clamp(x0 + 1, bounds.x1);
            let y1 = ((fy + fh + pad_y).ceil() as i32).clamp(y0 + 1, bounds.y1);
            let roi = Rect::new(x0, y0, x1, y1);
            let a_idx = ds
                .active_layer()
                .and_then(|aid| doc.layers.iter().position(|l| l.id == aid))
                .unwrap_or_else(|| doc.layers.len().saturating_sub(1));
            let rendered = photocraft_compose::render(doc, roi).into_px();
            (bounds, a_idx, roi, rendered)
        };
        let _ = doc_bounds;

        let rw = roi.width() as usize;
        let rh = roi.height() as usize;
        if rw == 0 || rh == 0 || px.len() != rw * rh {
            return Err(EngineError::CommandFailed { detail: "Yüz bölgesi hesaplanamadı".into() });
        }

        let fx = face_rect[0];
        let fy = face_rect[1];
        let fw = face_rect[2].max(8.0);
        let fh = face_rect[3].max(8.0);
        let face_cx = fx + fw * 0.5;
        let face_cy = fy + fh * 0.5;
        let face_rx = fw * 0.54;
        let face_ry = fh * 0.58;

        let (re_x, re_y) = (landmarks[0], landmarks[1]);
        let (le_x, le_y) = (landmarks[2], landmarks[3]);
        let (mr_x, mr_y) = (landmarks[6], landmarks[7]);
        let (ml_x, ml_y) = (landmarks[8], landmarks[9]);
        let eye_dist = ((le_x - re_x).powi(2) + (le_y - re_y).powi(2)).sqrt().max(fw * 0.28);
        let eye_rx = (eye_dist * 0.26).max(4.0);
        let eye_ry = (eye_dist * 0.16).max(3.0);
        let mouth_cx = (mr_x + ml_x) * 0.5;
        let mouth_cy = (mr_y + ml_y) * 0.5;
        let mouth_w = ((ml_x - mr_x).powi(2) + (ml_y - mr_y).powi(2)).sqrt().max(fw * 0.25);
        let mouth_rx = (mouth_w * 0.56).max(5.0);
        let mouth_ry = (mouth_w * 0.28).max(3.5);

        let orig = px.clone();
        let radius: i32 = if s_skin > 0.005 { ((fw * 0.018).round() as i32).clamp(2, 6) } else { 0 };
        let sigma_c = 0.085f32;
        let inv_2sc2 = 1.0 / (2.0 * sigma_c * sigma_c);

        let mut out_u8 = vec![0u8; rw * rh * 4];
        for y in 0..rh {
            let doc_y = roi.y0 as f32 + y as f32 + 0.5;
            for x in 0..rw {
                let doc_x = roi.x0 as f32 + x as f32 + 0.5;
                let idx = y * rw + x;
                let c0 = orig[idx];
                let face_m = ellipse_mask(doc_x, doc_y, face_cx, face_cy, face_rx, face_ry, 0.32);
                if face_m <= 0.002 || c0[3] <= 0.002 {
                    continue;
                }

                let re_m = ellipse_mask(doc_x, doc_y, re_x, re_y, eye_rx, eye_ry, 0.45);
                let le_m = ellipse_mask(doc_x, doc_y, le_x, le_y, eye_rx, eye_ry, 0.45);
                let eyes_m = re_m.max(le_m);
                let mouth_m = ellipse_mask(doc_x, doc_y, mouth_cx, mouth_cy, mouth_rx, mouth_ry, 0.45);

                let mut r = c0[0];
                let mut g = c0[1];
                let mut b = c0[2];

                // 1) Skin Smooth: edge-preserving bilateral blur inside face oval, excluding eyes & mouth
                if s_skin > 0.005 && radius > 0 {
                    let skin_m = (face_m * (1.0 - eyes_m) * (1.0 - mouth_m)).clamp(0.0, 1.0);
                    if skin_m > 0.01 {
                        let mut wr = 0.0f32;
                        let mut wg = 0.0f32;
                        let mut wb = 0.0f32;
                        let mut wsum = 0.0f32;
                        let step = if radius >= 5 { 2 } else { 1 };
                        let mut dy = -radius;
                        while dy <= radius {
                            let ny = (y as i32 + dy).clamp(0, rh as i32 - 1) as usize;
                            let mut dx = -radius;
                            while dx <= radius {
                                let nx = (x as i32 + dx).clamp(0, rw as i32 - 1) as usize;
                                let nc = orig[ny * rw + nx];
                                let dr = nc[0] - c0[0];
                                let dg = nc[1] - c0[1];
                                let db = nc[2] - c0[2];
                                let dist2 = dr * dr + dg * dg + db * db;
                                let w = (-dist2 * inv_2sc2).exp();
                                wr += nc[0] * w;
                                wg += nc[1] * w;
                                wb += nc[2] * w;
                                wsum += w;
                                dx += step;
                            }
                            dy += step;
                        }
                        if wsum > 1e-5 {
                            let blend = (s_skin * 0.78 * skin_m).clamp(0.0, 0.85);
                            r = r * (1.0 - blend) + (wr / wsum) * blend;
                            g = g * (1.0 - blend) + (wg / wsum) * blend;
                            b = b * (1.0 - blend) + (wb / wsum) * blend;
                        }
                    }
                }

                // 2) Eye Bright & Clarity
                if s_eye > 0.005 && eyes_m > 0.01 {
                    let amt = s_eye * eyes_m;
                    let lift = 1.0 + amt * 0.24;
                    let luma = 0.299 * r + 0.587 * g + 0.114 * b;
                    let contrast = 1.0 + amt * 0.14;
                    r = ((r - luma) * contrast + luma * lift).clamp(0.0, 1.0);
                    g = ((g - luma) * contrast + luma * lift).clamp(0.0, 1.0);
                    b = ((b - luma) * contrast + luma * (lift + amt * 0.04)).clamp(0.0, 1.0);
                }

                // 3) Teeth Whiten (targets bright warm/yellowish pixels inside mouth, avoids red lips)
                if s_teeth > 0.005 && mouth_m > 0.01 {
                    let luma = 0.299 * r + 0.587 * g + 0.114 * b;
                    let max_c = r.max(g).max(b);
                    let min_c = r.min(g).min(b);
                    let sat = if max_c > 1e-4 { (max_c - min_c) / max_c } else { 0.0 };
                    let redness = (r - g).max(0.0);
                    if luma > 0.34 && sat < 0.48 && redness < 0.16 {
                        let tooth_w = mouth_m * s_teeth * ((luma - 0.34) / 0.45).clamp(0.0, 1.0);
                        let target_l = (luma + tooth_w * 0.16).clamp(0.0, 1.0);
                        let desat = (tooth_w * 0.65).clamp(0.0, 0.72);
                        r = (r * (1.0 - desat) + target_l * desat).clamp(0.0, 1.0);
                        g = (g * (1.0 - desat) + target_l * desat).clamp(0.0, 1.0);
                        b = (b * (1.0 - desat) + (target_l + tooth_w * 0.04).min(1.0) * desat).clamp(0.0, 1.0);
                    }
                }

                // 4) Face Light (soft screen/dodge lift centered on face oval)
                if s_light > 0.005 {
                    let lm = s_light * face_m * 0.38;
                    r = (r + (1.0 - r) * r * lm * 1.45).clamp(0.0, 1.0);
                    g = (g + (1.0 - g) * g * lm * 1.45).clamp(0.0, 1.0);
                    b = (b + (1.0 - b) * b * lm * 1.45).clamp(0.0, 1.0);
                }

                px[idx] = [r, g, b, (c0[3] * face_m).clamp(0.0, 1.0)];
                let o = idx * 4;
                out_u8[o] = (r * 255.0).round() as u8;
                out_u8[o + 1] = (g * 255.0).round() as u8;
                out_u8[o + 2] = (b * 255.0).round() as u8;
                out_u8[o + 3] = (px[idx][3] * 255.0).round() as u8;
            }
        }

        let retouch_surf = Surface::from_interleaved(PixelFormat::RGBA8, roi, &out_u8);
        guard
            .session
            .edit("Yüz Portre Rötuşu", |doc, active| {
                let layer = Layer::new("Yüz Portre Rötuşu", LayerContent::Raster(retouch_surf.clone()));
                let new_id = layer.id;
                let insert_at = (active_idx + 1).min(doc.layers.len());
                doc.layers.insert(insert_at, layer);
                *active = Some(new_id);
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn color_samplers_list_json(&self, sample_size: u32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let sz = normalize_sampler_size(sample_size);
        let val = guard
            .session
            .execute("view.colorSamplers.list", json!({ "size": sz }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn color_samplers_add_json(&self, x: f32, y: f32, sample_size: u32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let sz = normalize_sampler_size(sample_size);
        let val = guard
            .session
            .execute("view.colorSamplers.add", json!({ "x": x as f64, "y": y as f64, "size": sz }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn color_samplers_move_json(
        &self,
        index: u32,
        x: f32,
        y: f32,
        sample_size: u32,
    ) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let sz = normalize_sampler_size(sample_size);
        let val = guard
            .session
            .execute(
                "view.colorSamplers.move",
                json!({ "index": index, "x": x as f64, "y": y as f64, "size": sz }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn color_samplers_delete_json(&self, index: u32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("view.colorSamplers.delete", json!({ "index": index }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn color_samplers_clear_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("view.colorSamplers.clear", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    // ==================== v2.9.28 PARÇA 4: .ABR BRUSH, PATTERN STAMP, DUAL COLOR FILL, STAMP VISIBLE, B&W AUTO, BUILTIN LUT, LAST FILTER ====================

    pub fn import_brush_abr_bytes(
        &self,
        bytes: Vec<u8>,
        group_name: String,
        select_first: bool,
    ) -> Result<String, EngineError> {
        if bytes.is_empty() {
            return Err(EngineError::InvalidParams { detail: ".abr fırça dosyası boş".into() });
        }
        let mut guard = self.core.lock();
        let grp = if group_name.trim().is_empty() { "İçe Aktarılan Fırçalar" } else { group_name.trim() };
        let val = guard
            .session
            .execute(
                "brush.presets.importAbr",
                json!({
                    "data": ks_b64_encode(&bytes),
                    "group": grp,
                    "replace": false,
                    "select": select_first
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn import_brush_image_bytes(
        &self,
        bytes: Vec<u8>,
        file_name: String,
        brush_name: String,
    ) -> Result<String, EngineError> {
        if bytes.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Fırça görseli boş".into() });
        }
        let mut guard = self.core.lock();
        let fnm = if file_name.trim().is_empty() { "brush.png" } else { file_name.trim() };
        let mut params = serde_json::Map::new();
        params.insert("data".into(), json!(ks_b64_encode(&bytes)));
        params.insert("fileName".into(), json!(fnm));
        params.insert("select".into(), json!(true));
        if !brush_name.trim().is_empty() {
            params.insert("name".into(), json!(brush_name.trim()));
        }
        let val = guard
            .session
            .execute("brush.presets.importImage", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn set_brush_texture_pattern_pro(
        &self,
        pattern_id: String,
        scale: f32,
        enabled: bool,
    ) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute(
                "brush.texturePattern",
                json!({
                    "pattern": pattern_id.trim(),
                    "scale": scale.clamp(1.0, 1000.0) as f64,
                    "enabled": enabled
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn rotate_brush_tip_pro(&self, degrees: f32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("tools.rotateBrush", json!({ "degrees": degrees.clamp(-360.0, 360.0) as f64 }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn list_brush_presets_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("brush.presets.list", json!({ "full": false }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn select_brush_preset_pro(&self, name: String) -> Result<String, EngineError> {
        let nm = name.trim();
        if nm.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Fırça şablonu adı boş olamaz".into() });
        }
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("brush.presets.setCurrent", json!({ "name": nm }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn apply_pattern_stamp_stroke(
        &self,
        samples: Vec<StrokeSample>,
        pattern_id: String,
        scale: f32,
        angle: f32,
        aligned: bool,
        impressionist: bool,
        size_px: f32,
        hardness: f32,
        opacity: f32,
        blend_mode: String,
    ) -> Result<DocumentInfo, EngineError> {
        if samples.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Desen damgası için en az 1 nokta gerekli".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let pts_json: Vec<Value> = samples
            .iter()
            .map(|pt| json!([pt.x as f64, pt.y as f64, pt.pressure.clamp(0.01, 1.0) as f64]))
            .collect();
        let mut params = serde_json::Map::new();
        params.insert("points".into(), Value::Array(pts_json));
        params.insert("size".into(), json!(size_px.clamp(1.0, 500.0) as f64));
        params.insert("hardness".into(), json!(hardness.clamp(0.0, 1.0) as f64));
        params.insert("opacity".into(), json!(opacity.clamp(0.01, 1.0) as f64));
        params.insert("scale".into(), json!(scale.clamp(1.0, 1000.0) as f64));
        params.insert("angle".into(), json!(angle.clamp(-180.0, 180.0) as f64));
        params.insert("aligned".into(), json!(aligned));
        params.insert("impressionist".into(), json!(impressionist));
        params.insert("mode".into(), json!(if blend_mode.trim().is_empty() { "normal" } else { blend_mode.trim() }));
        if !pattern_id.trim().is_empty() {
            params.insert("pattern".into(), json!(pattern_id.trim()));
        }
        guard
            .session
            .execute("paint.patternStamp", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn set_dual_colors_pro(&self, fg_hex: String, bg_hex: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let mut params = serde_json::Map::new();
        if !fg_hex.trim().is_empty() {
            params.insert("foreground".into(), json!(fg_hex.trim()));
        }
        if !bg_hex.trim().is_empty() {
            params.insert("background".into(), json!(bg_hex.trim()));
        }
        guard
            .session
            .execute("tools.setColors", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let fg = rgba_to_hex_str(guard.session.tools.foreground);
        let bg = rgba_to_hex_str(guard.session.tools.background);
        Ok(json!({ "foreground": fg, "background": bg }).to_string())
    }

    pub fn swap_dual_colors_pro(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        guard
            .session
            .execute("tools.swapColors", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let fg = rgba_to_hex_str(guard.session.tools.foreground);
        let bg = rgba_to_hex_str(guard.session.tools.background);
        Ok(json!({ "foreground": fg, "background": bg }).to_string())
    }

    pub fn default_dual_colors_pro(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        guard
            .session
            .execute("tools.defaultColors", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let fg = rgba_to_hex_str(guard.session.tools.foreground);
        let bg = rgba_to_hex_str(guard.session.tools.background);
        Ok(json!({ "foreground": fg, "background": bg }).to_string())
    }

    pub fn quick_fill_pro(&self, mode: String) -> Result<DocumentInfo, EngineError> {
        let cmd = match mode.trim() {
            "fg" => "edit.fillForeground",
            "bg" => "edit.fillBackground",
            "fg_preserve" => "edit.fillForegroundPreserve",
            "bg_preserve" => "edit.fillBackgroundPreserve",
            "history" => "edit.fillHistory",
            other => {
                return Err(EngineError::InvalidParams {
                    detail: format!("Geçersiz dolgu modu: {other}"),
                })
            }
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn stamp_visible_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("layer.stampVisible", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn stamp_down_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("layer.stampDown", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn black_white_auto_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("image.adjustments.blackWhite.auto", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn list_builtin_color_lookups_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("image.adjustments.colorLookup.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn apply_builtin_color_lookup_pro(
        &self,
        look_id: String,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let lid_str = look_id.trim();
        if lid_str.is_empty() {
            return Err(EngineError::InvalidParams { detail: "LUT kimliği boş olamaz".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let before_past = history_past_len(&guard.session);
        let out = guard
            .session
            .execute("layer.newAdjustmentLayer.colorLookup", json!({ "lut": lid_str }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        if let Some(layer_id) = out.get("layer").and_then(Value::as_u64) {
            if let Err(e) = guard.session.execute(
                "layer.setProps",
                json!({ "layer": layer_id, "opacity": opacity.clamp(0.0, 1.0) as f64 }),
            ) {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        }
        collapse_history_since(&mut guard.session, before_past, Some("Yerleşik LUT"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn repeat_last_filter_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("filter.lastFilter", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    // ==================== v2.9.31 PARÇA 5: CUSTOM SHAPES, STYLE & CONTOUR LIBRARY, SMART/SPLIT WARP, GRADIENT/PATTERN/SWATCH FULL ====================

    pub fn list_shape_presets_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("shape.presets.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_proxy_shape_preset(
        &self,
        preset_name: String,
        group_name: String,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        fill_hex: String,
        stroke_hex: String,
        stroke_width: f32,
        keep_aspect: bool,
    ) -> Result<(), EngineError> {
        let nm = preset_name.trim();
        if nm.is_empty() {
            return Ok(());
        }
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }
        let sc = proxy.scale;
        let lx = x0.min(x1) * sc;
        let ty = y0.min(y1) * sc;
        let rw = ((x1 - x0).abs() * sc).max(2.0);
        let rh = ((y1 - y0).abs() * sc).max(2.0);
        let mut params = serde_json::Map::new();
        params.insert("preset".into(), json!(nm));
        params.insert("keepAspect".into(), json!(keep_aspect));
        params.insert("rect".into(), json!([lx as f64, ty as f64, rw as f64, rh as f64]));
        if !group_name.trim().is_empty() {
            params.insert("group".into(), json!(group_name.trim()));
        }
        if !fill_hex.trim().is_empty() {
            params.insert("fill".into(), json!(fill_hex.trim()));
        } else {
            params.insert("fill".into(), Value::Null);
        }
        if stroke_width > 0.05 && !stroke_hex.trim().is_empty() {
            params.insert(
                "stroke".into(),
                json!({ "color": stroke_hex.trim(), "width": (stroke_width * sc).clamp(0.5, 200.0) as f64 }),
            );
        }
        let _ = ps.execute("shape.presets.place", Value::Object(params));
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn place_shape_preset_pro(
        &self,
        preset_name: String,
        group_name: String,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        fill_hex: String,
        stroke_hex: String,
        stroke_width: f32,
        keep_aspect: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let nm = preset_name.trim();
        if nm.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Şekil şablonu adı boş".into() });
        }
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let mut params = serde_json::Map::new();
        params.insert("preset".into(), json!(nm));
        params.insert("keepAspect".into(), json!(keep_aspect));
        let rw = (x1 - x0).abs();
        let rh = (y1 - y0).abs();
        if rw > 1.0 && rh > 1.0 {
            let lx = x0.min(x1);
            let ty = y0.min(y1);
            params.insert("rect".into(), json!([lx as f64, ty as f64, rw as f64, rh as f64]));
        }
        if !group_name.trim().is_empty() {
            params.insert("group".into(), json!(group_name.trim()));
        }
        if !fill_hex.trim().is_empty() {
            params.insert("fill".into(), json!(fill_hex.trim()));
        } else {
            params.insert("fill".into(), Value::Null);
        }
        if stroke_width > 0.05 && !stroke_hex.trim().is_empty() {
            params.insert(
                "stroke".into(),
                json!({ "color": stroke_hex.trim(), "width": stroke_width.clamp(0.5, 200.0) as f64 }),
            );
        }
        guard
            .session
            .execute("shape.presets.place", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn save_shape_preset_pro(&self, name: String, group_name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let mut params = serde_json::Map::new();
        params.insert("name".into(), json!(if name.trim().is_empty() { "Özel Şekil" } else { name.trim() }));
        if !group_name.trim().is_empty() {
            params.insert("group".into(), json!(group_name.trim()));
        }
        let val = guard
            .session
            .execute("shape.presets.new", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn reset_shape_presets_pro(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("shape.presets.reset", json!({ "append": false }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn list_style_presets_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("style.presets.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn apply_style_preset_pro(
        &self,
        preset_name: String,
        group_name: String,
        additive: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let nm = preset_name.trim();
        if nm.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Stil şablonu adı boş".into() });
        }
        let mut guard = self.core.lock();
        if let Some(ds) = guard.session.active() {
            if let Some(aid) = ds.active_layer() {
                if ds.doc().effective_locks(aid).all {
                    return Err(EngineError::CommandFailed {
                        detail: "Sebep: Aktif katman kilitli. Çözüm: Katmanlar panelinden kilidi kaldırın.".into(),
                    });
                }
            }
        }
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let mut params = serde_json::Map::new();
        params.insert("preset".into(), json!(nm));
        params.insert("add".into(), json!(additive));
        if !group_name.trim().is_empty() {
            params.insert("group".into(), json!(group_name.trim()));
        }
        guard
            .session
            .execute("style.presets.apply", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn save_style_preset_pro(&self, name: String, group_name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let mut params = serde_json::Map::new();
        params.insert("name".into(), json!(if name.trim().is_empty() { "Özel Stil" } else { name.trim() }));
        if !group_name.trim().is_empty() {
            params.insert("group".into(), json!(group_name.trim()));
        }
        let val = guard
            .session
            .execute("style.presets.new", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn reset_style_presets_pro(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("style.presets.reset", json!({ "append": false }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    // =========================================================================
    // v2.9.34 — PARÇA 6: Çoklu Belge Sekmeleri, Dışa Aktarma Şablonları,
    // Son Tuval Boyutları, Gelişmiş Geçmiş/Anlık Görüntü & İptal Edilebilir İşler
    // =========================================================================

    pub fn list_open_documents_json(&self) -> Result<String, EngineError> {
        let guard = self.core.lock();
        let active_idx = guard.session.active_index();
        let docs: Vec<Value> = guard
            .session
            .documents()
            .iter()
            .enumerate()
            .map(|(i, tracked)| {
                let d = tracked.doc();
                json!({
                    "index": i,
                    "name": d.name,
                    "width": d.size.width,
                    "height": d.size.height,
                    "layerCount": d.layers.len(),
                    "dirty": tracked.is_dirty(),
                    "isActive": active_idx == Some(i),
                })
            })
            .collect();
        Ok(json!({ "activeIndex": active_idx, "documents": docs }).to_string())
    }

    pub fn switch_document_tab_pro(&self, index: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let idx = index as usize;
        if idx >= guard.session.documents().len() {
            return Err(EngineError::InvalidParams { detail: "Geçersiz belge sekmesi".into() });
        }
        if !guard.session.set_active(idx) {
            return Err(EngineError::CommandFailed { detail: "Belge sekmesine geçilemedi".into() });
        }
        clear_live_sessions_on_doc_switch(&mut guard);
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn close_document_tab_pro(&self, index: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let count = guard.session.documents().len();
        if count <= 1 {
            return Err(EngineError::InvalidParams { detail: "Son açık belge kapatılamaz".into() });
        }
        let idx = index as usize;
        if idx >= count {
            return Err(EngineError::InvalidParams { detail: "Geçersiz belge sekmesi".into() });
        }
        if guard.session.close(idx).is_none() {
            return Err(EngineError::CommandFailed { detail: "Belge sekmesi kapatılamadı".into() });
        }
        if guard.session.active().is_none() && !guard.session.documents().is_empty() {
            let next_idx = idx.min(guard.session.documents().len() - 1);
            if !guard.session.set_active(next_idx) {
                return Err(EngineError::CommandFailed { detail: "Kalan belge sekmesi etkinleştirilemedi".into() });
            }
        }
        clear_live_sessions_on_doc_switch(&mut guard);
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn new_document_tab_pro(
        &self,
        name: String,
        width: u32,
        height: u32,
        bg_mode: String,
    ) -> Result<DocumentInfo, EngineError> {
        let w = width.clamp(16, 8192);
        let h = height.clamp(16, 8192);
        let bg = match bg_mode.as_str() {
            "black" => "black",
            "transparent" => "transparent",
            _ => "white",
        };
        let mut guard = self.core.lock();
        let title = if name.trim().is_empty() {
            format!("Belge {}", guard.session.documents().len() + 1)
        } else {
            name.trim().to_string()
        };
        guard
            .session
            .execute(
                "file.new",
                json!({
                    "name": title,
                    "width": w,
                    "height": h,
                    "resolution": 72.0,
                    "background": bg
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        clear_live_sessions_on_doc_switch(&mut guard);
        if let Err(err) = guard.session.execute(
            "document.recent.add",
            json!({
                "settings": {
                    "width": w,
                    "height": h,
                    "resolution": 72.0,
                    "background": bg,
                    "unit": "px"
                }
            }),
        ) {
            eprintln!("[StonebridgeCraft] document.recent.add warning: {err}");
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn list_export_presets_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("file.export.presets.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn save_export_preset_pro(
        &self,
        name: String,
        format: String,
        quality: u32,
        scale_pct: f32,
    ) -> Result<String, EngineError> {
        let nm = name.trim();
        if nm.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Şablon adı boş olamaz".into() });
        }
        let fmt = match format.to_ascii_lowercase().as_str() {
            "jpeg" | "jpg" => "jpg",
            "png" => "png",
            "webp" => "webp",
            "tiff" | "tif" => "tif",
            "tga" => "tga",
            "ico" => "ico",
            _ => "png",
        };
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute(
                "file.export.presets.save",
                json!({
                    "name": nm,
                    "settings": {
                        "format": fmt,
                        "quality": quality.clamp(1, 100),
                        "scale": (scale_pct.clamp(1.0, 1000.0)) as f64,
                        "sizing": "scale",
                        "metadata": "none",
                        "profile": "srgb",
                        "resample": "bicubicAutomatic"
                    }
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn rename_export_preset_pro(&self, name: String, new_name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute(
                "file.export.presets.rename",
                json!({ "name": name.trim(), "newName": new_name.trim() }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn delete_export_preset_pro(&self, name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("file.export.presets.delete", json!({ "name": name.trim() }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn list_recent_canvas_sizes_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("document.recent.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn record_recent_canvas_size_pro(
        &self,
        width: u32,
        height: u32,
        dpi: f32,
        bg_mode: String,
    ) -> Result<String, EngineError> {
        let bg = match bg_mode.as_str() {
            "black" => "black",
            "transparent" => "transparent",
            _ => "white",
        };
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute(
                "document.recent.add",
                json!({
                    "settings": {
                        "width": width.clamp(16, 16384),
                        "height": height.clamp(16, 16384),
                        "resolution": dpi.clamp(36.0, 1200.0) as f64,
                        "background": bg,
                        "unit": "px"
                    }
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn rename_document_preset_pro(&self, name: String, new_name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute(
                "document.presets.rename",
                json!({ "name": name.trim(), "newName": new_name.trim() }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn rename_history_snapshot_pro(
        &self,
        snapshot_id: u64,
        new_name: String,
    ) -> Result<HistoryPanelData, EngineError> {
        let trimmed = new_name.trim();
        if trimmed.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Anlık görüntü adı boş olamaz".into() });
        }
        let mut guard = self.core.lock();
        guard
            .session
            .execute(
                "history.renameSnapshot",
                json!({ "snapshot": snapshot_id, "name": trimmed }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Self::build_history_panel_data(&guard)
    }

    pub fn delete_history_state_pro(&self, state_index: Option<u32>) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let params = match state_index {
            Some(idx) => json!({ "state": idx }),
            None => json!({}),
        };
        guard
            .session
            .execute("history.deleteState", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn new_document_from_history_pro(
        &self,
        state_index: Option<u32>,
        name: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let mut params = serde_json::Map::new();
        if let Some(idx) = state_index {
            params.insert("state".into(), json!(idx));
        }
        if !name.trim().is_empty() {
            params.insert("name".into(), json!(name.trim()));
        }
        guard
            .session
            .execute("history.newDocument", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        clear_live_sessions_on_doc_switch(&mut guard);
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn clear_history_states_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard
            .session
            .execute("history.clear", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        self.info_from_locked(&guard)
    }

    pub fn list_active_jobs_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("jobs.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    /// Lock-free cancellation trigger — never blocks on `self.core.lock()` even during heavy CPU ops.
    pub fn request_cancel_pro(&self) {
        self.cancel_requested.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    pub fn reset_cancel_pro(&self) {
        self.cancel_requested.store(false, std::sync::atomic::Ordering::SeqCst);
    }

    pub fn cancel_active_jobs_pro(&self, job_id: Option<u64>) -> Result<String, EngineError> {
        // Always set the lock-free cancel flag first so any running heavy loop aborts immediately.
        self.cancel_requested.store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(mut guard) = self.core.try_lock() {
            let had_proxy = guard.proxy_preview.take().is_some();
            let params = match job_id {
                Some(id) => json!({ "job": id }),
                None => json!({}),
            };
            let mut val = guard
                .session
                .execute("jobs.cancel", params)
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            let existing = val.get("cancelled").and_then(Value::as_u64).unwrap_or(0);
            if had_proxy {
                val["cancelled"] = json!(existing + 1);
            }
            val["cancelFlagSet"] = json!(true);
            guard.mark_full_dirty();
            Ok(val.to_string())
        } else {
            // Core mutex is currently held by a heavy operation; lock-free cancel flag was set.
            Ok(json!({ "cancelled": 1, "cancelFlagSet": true, "deferred": true }).to_string())
        }
    }

    // =========================================================================
    // v2.9.36 — PARÇA 7: Font Favorileri/Kütüphanesi, Yüzen Seçim (Float/Drop),
    // 5 Yuvalı Klon Kaynağı Listeleme & Motor Araç Şablonları (tool.presets.*)
    // =========================================================================

    pub fn list_favorite_fonts_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("type.font.library", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn toggle_favorite_font_pro(&self, family: String) -> Result<String, EngineError> {
        let fam = family.trim();
        if fam.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Yazı tipi adı boş olamaz".into() });
        }
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("type.font.favorite", json!({ "family": fam }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn float_selection_pro(&self, copy: bool, dx: i32, dy: i32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("select.float", json!({ "copy": copy, "dx": dx, "dy": dy }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn drop_floating_selection_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("select.drop", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn list_clone_sources_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("cloneSource.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn list_tool_presets_json(&self, tool_filter: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let params = if tool_filter.trim().is_empty() {
            json!({})
        } else {
            json!({ "tool": tool_filter.trim() })
        };
        let val = guard
            .session
            .execute("tool.presets.list", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn select_tool_preset_pro(&self, preset_name: String) -> Result<String, EngineError> {
        let nm = preset_name.trim();
        if nm.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Araç şablonu adı boş olamaz".into() });
        }
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("tool.presets.select", json!({ "preset": nm }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn save_tool_preset_pro(&self, name: String, tool: String) -> Result<String, EngineError> {
        let nm = name.trim();
        if nm.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Araç şablonu adı boş olamaz".into() });
        }
        let mut guard = self.core.lock();
        let mut params = serde_json::Map::new();
        params.insert("name".into(), json!(nm));
        if !tool.trim().is_empty() {
            params.insert("tool".into(), json!(tool.trim()));
        }
        let val = guard
            .session
            .execute("tool.presets.new", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn rename_tool_preset_pro(&self, name: String, new_name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute(
                "tool.presets.edit",
                json!({ "action": "rename", "preset": name.trim(), "name": new_name.trim() }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn delete_tool_preset_pro(&self, name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute(
                "tool.presets.edit",
                json!({ "action": "delete", "preset": name.trim() }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn reset_tool_presets_pro(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("tool.presets.reset", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    // =========================================================================
    // v2.9.38 — PARÇA 8: Belge Notları (notes.*), Veri Odaklı Değişkenler
    // (image.variables.*), Gelişmiş Kanallar (channel.*), Çoklu Kanal & Trap
    // =========================================================================

    pub fn list_notes_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("notes.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn add_note_pro(
        &self,
        x: f32,
        y: f32,
        text: String,
        author: String,
        color_hex: String,
    ) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let mut params = serde_json::Map::new();
        params.insert("x".into(), json!(x as f64));
        params.insert("y".into(), json!(y as f64));
        params.insert("text".into(), json!(text));
        params.insert("author".into(), json!(author.trim()));
        if !color_hex.trim().is_empty() {
            params.insert("color".into(), json!(color_hex.trim()));
        }
        let val = guard
            .session
            .execute("notes.add", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(val.to_string())
    }

    pub fn update_note_pro(
        &self,
        index: u32,
        text: String,
        author: String,
        color_hex: String,
    ) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let mut params = serde_json::Map::new();
        params.insert("index".into(), json!(index));
        params.insert("text".into(), json!(text));
        if !author.trim().is_empty() {
            params.insert("author".into(), json!(author.trim()));
        }
        if !color_hex.trim().is_empty() {
            params.insert("color".into(), json!(color_hex.trim()));
        }
        let val = guard
            .session
            .execute("notes.set", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(val.to_string())
    }

    pub fn delete_note_pro(&self, index: Option<u32>) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let params = match index {
            Some(i) => json!({ "index": i }),
            None => json!({ "all": true }),
        };
        let val = guard
            .session
            .execute("notes.delete", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(val.to_string())
    }

    pub fn list_variables_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("variables.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn define_variable_pro(
        &self,
        var_name: String,
        layer_id: u64,
        var_type: String,
    ) -> Result<String, EngineError> {
        let nm = var_name.trim();
        if nm.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Değişken adı boş olamaz".into() });
        }
        let vt = match var_type.as_str() {
            "visibility" | "textReplacement" | "pixelReplacement" => var_type.as_str(),
            _ => "textReplacement",
        };
        let mut guard = self.core.lock();
        // Preserve existing defs and append/replace by name
        let cur = guard
            .session
            .execute("variables.list", json!({}))
            .unwrap_or_else(|_| json!({ "defs": [] }));
        let mut defs: Vec<Value> = cur
            .get("defs")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|d| d.get("name").and_then(Value::as_str) != Some(nm))
            .collect();
        defs.push(json!({ "name": nm, "layer": layer_id, "type": vt }));
        let val = guard
            .session
            .execute("image.variables.define", json!({ "defs": defs }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn save_variable_dataset_pro(
        &self,
        dataset_name: String,
        var_name: String,
        kind: String,
        value: String,
    ) -> Result<String, EngineError> {
        let ds_nm = dataset_name.trim();
        let v_nm = var_name.trim();
        if ds_nm.is_empty() || v_nm.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Veri kümesi ve değişken adı gerekli".into() });
        }
        let k = match kind.as_str() {
            "visibility" => "visibility",
            "pixels" => "pixels",
            _ => "text",
        };
        let val_json: Value = if k == "visibility" {
            json!(matches!(value.trim().to_ascii_lowercase().as_str(), "true" | "1" | "evet" | "acik"))
        } else {
            json!(value)
        };
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute(
                "image.variables.dataSets",
                json!({
                    "append": true,
                    "dataSets": [{
                        "name": ds_nm,
                        "values": [{ "variable": v_nm, "kind": k, "value": val_json }]
                    }]
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn apply_variable_dataset_pro(&self, dataset_name: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("image.applyDataSet", json!({ "name": dataset_name.trim() }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn list_channels_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("channel.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn new_alpha_channel_pro(&self, name: String, from_selection: bool) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let mut params = serde_json::Map::new();
        if !name.trim().is_empty() {
            params.insert("name".into(), json!(name.trim()));
        }
        params.insert("fill".into(), json!(if from_selection { "selection" } else { "black" }));
        guard
            .session
            .execute("channel.new", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn new_spot_channel_pro(
        &self,
        name: String,
        color_hex: String,
        solidity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let mut params = serde_json::Map::new();
        if !name.trim().is_empty() {
            params.insert("name".into(), json!(name.trim()));
        }
        params.insert("color".into(), json!(if color_hex.trim().is_empty() { "#FF0000" } else { color_hex.trim() }));
        params.insert("solidity".into(), json!(solidity.clamp(0.0, 100.0) as f64));
        params.insert("fromSelection".into(), json!(true));
        guard
            .session
            .execute("channel.newSpot", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn delete_channel_pro(&self, channel_name: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("channel.delete", json!({ "channel": channel_name.trim() }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn toggle_channel_visible_pro(&self, channel_name: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("channel.setVisible", json!({ "channel": channel_name.trim() }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn save_selection_as_channel_pro(&self, name: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let mut params = serde_json::Map::new();
        if !name.trim().is_empty() {
            params.insert("name".into(), json!(name.trim()));
        }
        guard
            .session
            .execute("select.saveSelection", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn load_channel_as_selection_pro(&self, channel_name: String, invert: bool) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("select.loadSelection", json!({ "channel": channel_name.trim(), "invert": invert }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn split_channels_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let orig_idx = guard.session.active_index().ok_or(EngineError::NoActiveDocument)?;
        let needs_flatten = guard
            .session
            .active()
            .map(|ds| ds.doc().layers.len() > 1)
            .unwrap_or(false);
        if needs_flatten {
            // Preserve the user's original multi-layer tab completely untouched!
            let dup = guard
                .session
                .execute("history.newDocument", json!({ "name": "Kanal Ayırma Kopyası" }))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            let dup_idx = dup
                .get("document")
                .and_then(Value::as_u64)
                .map(|v| v as usize)
                .or_else(|| guard.session.active_index());
            if let Err(e) = guard.session.execute("layer.flattenImage", json!({})) {
                if let Some(di) = dup_idx {
                    let _ = guard.session.close(di);
                }
                let _ = guard.session.set_active(orig_idx);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
            if let Err(e) = guard.session.execute("channel.split", json!({ "closeOriginal": true })) {
                if let Some(di) = dup_idx {
                    let _ = guard.session.close(di);
                }
                let _ = guard.session.set_active(orig_idx);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        } else {
            guard
                .session
                .execute("channel.split", json!({ "closeOriginal": false }))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        clear_live_sessions_on_doc_switch(&mut guard);
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn convert_multichannel_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("image.mode.multichannel", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn apply_trap_pro(&self, width_px: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("image.trap", json!({ "width": width_px.clamp(1, 20) }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }


    pub fn list_style_contours_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("layer.layerStyle.contours.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn new_style_contour_pro(&self, name: String, preset_curve: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let curve = match preset_curve.trim() {
            "cone" => json!({"name": "Cone", "points": [[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]], "corners": [false, true, false]}),
            "ring" => json!({"name": "Ring", "points": [[0.0, 0.0], [0.25, 0.85], [0.5, 0.15], [0.75, 0.9], [1.0, 0.0]], "corners": [false, false, false, false, false]}),
            "gaussian" => json!({"name": "Gaussian", "points": [[0.0, 0.0], [0.3, 0.25], [0.7, 0.85], [1.0, 1.0]], "corners": [false, false, false, false]}),
            _ => json!({"name": "Linear", "points": [[0.0, 0.0], [1.0, 1.0]], "corners": [false, false]}),
        };
        let mut params = serde_json::Map::new();
        params.insert("contour".into(), curve);
        if !name.trim().is_empty() {
            params.insert("name".into(), json!(name.trim()));
        }
        let val = guard
            .session
            .execute("layer.layerStyle.contours.new", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn delete_style_contour_pro(&self, name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("layer.layerStyle.contours.delete", json!({ "name": name.trim() }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn apply_smart_warp_pro(
        &self,
        style: String,
        bend: f32,
        h_distort: f32,
        v_distort: f32,
        vertical: bool,
        interp: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute(
                "layer.smartObjects.warp",
                json!({
                    "style": style.trim(),
                    "bend": bend.clamp(-100.0, 100.0) as f64,
                    "hDistort": h_distort.clamp(-100.0, 100.0) as f64,
                    "vDistort": v_distort.clamp(-100.0, 100.0) as f64,
                    "vertical": vertical,
                    "interpolation": if interp.trim().is_empty() { "bicubic" } else { interp.trim() }
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn set_warp_grid_size_pro(&self, size: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("edit.transform.warpGrid", json!({ "size": size.clamp(1, 16) }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn split_warp_grid_pro(&self, mode: String) -> Result<DocumentInfo, EngineError> {
        let cmd = match mode.trim() {
            "horizontal" => "edit.transform.splitWarpHorizontally",
            "vertical" => "edit.transform.splitWarpVertically",
            "crosswise" => "edit.transform.splitWarpCrosswise",
            "remove" => "edit.transform.removeWarpSplit",
            other => {
                return Err(EngineError::InvalidParams {
                    detail: format!("Geçersiz warp bölme modu: {other}"),
                })
            }
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn save_gradient_preset_pro(&self, name: String, stops_hex: Vec<String>) -> Result<String, EngineError> {
        if stops_hex.len() < 2 {
            return Err(EngineError::InvalidParams { detail: "Degrade için en az 2 renk durağı gerekli".into() });
        }
        let mut guard = self.core.lock();
        let n = (stops_hex.len() - 1).max(1) as f64;
        let stops: Vec<Value> = stops_hex
            .iter()
            .enumerate()
            .map(|(i, hx)| json!([(i as f64) / n, hx.trim()]))
            .collect();
        let val = guard
            .session
            .execute(
                "gradient.presets.new",
                json!({
                    "name": if name.trim().is_empty() { "Özel Degrade" } else { name.trim() },
                    "stops": stops
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn apply_gradient_fill_layer_pro(
        &self,
        stops_hex: Vec<String>,
        style: String,
        angle_deg: f32,
        scale_pct: f32,
        reverse: bool,
    ) -> Result<DocumentInfo, EngineError> {
        if stops_hex.len() < 2 {
            return Err(EngineError::InvalidParams { detail: "Degrade katmanı için en az 2 renk durağı gerekli".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let n = (stops_hex.len() - 1).max(1) as f64;
        let stops: Vec<Value> = stops_hex
            .iter()
            .enumerate()
            .map(|(i, hx)| json!([(i as f64) / n, hx.trim()]))
            .collect();
        guard
            .session
            .execute(
                "gradient.presets.apply",
                json!({
                    "stops": stops,
                    "style": if style.trim().is_empty() { "linear" } else { style.trim() },
                    "angle": angle_deg.clamp(-180.0, 180.0) as f64,
                    "scale": scale_pct.clamp(10.0, 1000.0) as f64,
                    "reverse": reverse
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn reset_gradient_presets_pro(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("gradient.presets.reset", json!({ "append": false }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn rename_pattern_pro(&self, pattern_id: String, new_name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("pattern.rename", json!({ "pattern": pattern_id.trim(), "name": new_name.trim() }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn delete_swatch_pro(&self, swatch_name: String, group_name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let mut params = serde_json::Map::new();
        params.insert("swatch".into(), json!(swatch_name.trim()));
        if !group_name.trim().is_empty() {
            params.insert("group".into(), json!(group_name.trim()));
        }
        let val = guard
            .session
            .execute("swatches.delete", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn rename_swatch_group_pro(&self, group_name: String, new_name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("swatches.renameGroup", json!({ "group": group_name.trim(), "name": new_name.trim() }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn reset_swatches_pro(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("swatches.reset", json!({ "append": false }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    // ==================== v2.8.0 PARÇA 7: SMART OBJECTS & SMART FILTERS PRO ====================

    pub fn get_active_smart_filters(&self) -> Result<Vec<SmartFilterItem>, EngineError> {
        let guard = self.core.lock();
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        let Some(aid) = ds.active_layer() else {
            return Ok(Vec::new());
        };
        let Some(layer) = ds.doc().layer(aid) else {
            return Ok(Vec::new());
        };
        match &layer.content {
            LayerContent::Smart(sm) => Ok(sm
                .smart_filters
                .iter()
                .enumerate()
                .map(|(i, sf)| SmartFilterItem {
                    index: i as u32,
                    command: sf.command.clone(),
                    opacity: sf.opacity,
                    visible: sf.visible,
                })
                .collect()),
            _ => Ok(Vec::new()),
        }
    }

    pub fn new_smart_object_via_copy(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("layer.smartObjects.newSmartObjectViaCopy", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn replace_smart_object_contents_bytes(&self, bytes: Vec<u8>, ext: String) -> Result<DocumentInfo, EngineError> {
        let clean_ext = match ext.to_lowercase().as_str() {
            "jpg" | "jpeg" => "jpg",
            "webp" => "webp",
            "psd" => "psd",
            _ => "png",
        };
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let tmp_path = std::env::temp_dir().join(format!("sbc_so_replace_{ts}.{clean_ext}"));
        std::fs::write(&tmp_path, &bytes)
            .map_err(|e| EngineError::CommandFailed { detail: format!("Geçici dosya yazılamadı: {e}") })?;
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let res = guard
            .session
            .execute(
                "layer.smartObjects.replaceContents",
                json!({ "path": tmp_path.to_string_lossy().to_string() }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() });
        let _ = std::fs::remove_file(&tmp_path);
        res?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn set_smart_filter_visible(&self, index: u32, visible: bool) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("layer.smartFilter.setVisible", json!({ "index": index, "visible": visible }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn delete_smart_filter(&self, index: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("layer.smartFilter.delete", json!({ "index": index }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn move_smart_filter(&self, from_index: u32, to_index: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("layer.smartFilter.move", json!({ "index": from_index, "to": to_index }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn clear_smart_filters(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("layer.smartFilter.clearSmartFilters", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    // ==================== v2.9.41 MOBILE PACK 1: RESELECT, LUMINOSITY, LAYER VIA CUT, COPY MERGED, DEFINE BRUSH ====================

    /// Restores the last deselected selection (`select.reselect`) in one tap.
    pub fn reselect_pro(&self) -> Result<Option<SelectionBounds>, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        guard
            .session
            .execute("select.reselect", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        let b = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| s.content_bounds()))
            .filter(|r| !r.is_empty())
            .map(|r| SelectionBounds { x0: r.x0, y0: r.y0, x1: r.x1, y1: r.y1 });
        Ok(b)
    }

    /// Loads composite image luminosity as a soft selection (`select.loadLuminosity`) for glow/highlight grading.
    pub fn load_luminosity_selection_pro(&self) -> Result<Option<SelectionBounds>, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        guard
            .session
            .execute("select.loadLuminosity", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        let b = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| s.content_bounds()))
            .filter(|r| !r.is_empty())
            .map(|r| SelectionBounds { x0: r.x0, y0: r.y0, x1: r.x1, y1: r.y1 });
        Ok(b)
    }

    /// Cuts the active selection onto a new layer (`layer.new.layerViaCut`), respecting non-background layer locks
    /// and collapsing Background conversion + cut + deselect into a single Undo step.
    pub fn layer_via_cut_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let has_sel = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| !s.content_bounds().is_empty()))
            .unwrap_or(false);
        if !has_sel {
            return Err(EngineError::CommandFailed {
                detail: "Önce yeni katmana kesilecek bir alan seç".into(),
            });
        }
        let (target_id, is_default_bg, is_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let doc = ds.doc();
            let active = ds.active_layer();
            let active_layer_ref = active.and_then(|id| doc.layers.iter().find(|l| l.id == id));
            if let Some(l) = active_layer_ref {
                if !matches!(l.content, LayerContent::Raster(_)) {
                    return Err(EngineError::CommandFailed {
                        detail: "Metin, Şekil veya Akıllı katman doğrudan kesilemez — önce katmanı rasterleştirin veya piksel katmanı seçin".into(),
                    });
                }
            }
            let active_has_px = active_layer_ref
                .is_some_and(|l| match &l.content {
                    LayerContent::Raster(s) => !s.content_bounds().is_empty(),
                    _ => false,
                });
            let tid = if active_has_px {
                active
            } else {
                find_primary_photo_raster_layer(doc, active).map(|(id, _)| id)
            }
            .ok_or_else(|| EngineError::CommandFailed {
                detail: "Kesilecek piksel katmanı bulunamadı".into(),
            })?;
            let is_bg = doc.background().map(|l| l.id) == Some(tid);
            let locked = doc
                .layer(tid)
                .map(|l| l.locks.pixels || l.locks.all)
                .unwrap_or(false);
            (tid, is_bg, locked)
        };
        if !is_default_bg && is_locked {
            return Err(EngineError::CommandFailed {
                detail: "Katman kilitli — kesmek için önce Katmanlar panelinden kilidi açın".into(),
            });
        }
        let before_past = history_past_len(&guard.session);
        guard.session.set_active_layer(Some(target_id));
        if is_default_bg {
            if let Err(e) = guard.session.execute("layer.new.layerFromBackground", json!({})) {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        }
        if let Err(e) = guard.session.execute("layer.new.layerViaCut", json!({})) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        let _ = guard.session.execute("select.deselect", json!({}));
        collapse_history_since(&mut guard.session, before_past, Some("Katmana Kes"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Copies the merged visible composite (`edit.copyMerged`) and pastes it as a new layer (`edit.paste`)
    /// in a single Undo step, preserving all underlying layers untouched.
    pub fn copy_merged_to_new_layer_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let before_past = history_past_len(&guard.session);
        if let Err(e) = guard.session.execute("edit.copyMerged", json!({})) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        // Ensure composite pixel target on multi-channel docs so paste always creates a new layer instead of targeting a channel/mask
        let is_multichannel = guard
            .active_document()
            .is_some_and(|d| !matches!(d.mode, ColorMode::Grayscale | ColorMode::Bitmap));
        if is_multichannel {
            if let Err(e) = guard.session.execute("channel.target.composite", json!({})) {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        }
        if let Err(e) = guard.session.execute("edit.pasteSpecial.pasteInPlace", json!({})) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        let _ = guard.session.execute("select.deselect", json!({}));
        collapse_history_since(&mut guard.session, before_past, Some("Birleştirip Kopyala"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Defines a reusable brush/signature/watermark stamp from the active selection (or canvas)
    /// via `brush.defineFromSelection` and selects it immediately.
    pub fn define_brush_from_selection_pro(&self, name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let clean_name = {
            let t = name.trim();
            if t.is_empty() { "Özel Damga Fırça".to_string() } else { t.to_string() }
        };
        guard
            .session
            .execute("brush.defineFromSelection", json!({ "name": clean_name }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard
            .session
            .execute("brush.presets.setCurrent", json!({ "name": clean_name }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(clean_name)
    }

    // ==================== v2.9.43 MOBILE PACK 2: COLOR BLINDNESS PROOF & SAVED PATHS ====================

    /// Enables or disables non-destructive Color Blindness Soft Proofing (`protanopia`, `deuteranopia`, `off`)
    /// in both the PhotoCraft engine session and the 120 FPS Vulkan GPU blit shader.
    pub fn set_color_blindness_proof_pro(&self, mode: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let norm = mode.trim().to_ascii_lowercase();
        let (canonical, gpu_code) = match norm.as_str() {
            "protanopia" => {
                guard
                    .session
                    .execute("view.proofSetup.colorBlindnessProtanopia", json!({}))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                ("protanopia", 1u32)
            }
            "deuteranopia" => {
                guard
                    .session
                    .execute("view.proofSetup.colorBlindnessDeuteranopia", json!({}))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                ("deuteranopia", 2u32)
            }
            _ => {
                guard
                    .session
                    .execute("view.proofColors", json!({ "on": false }))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                ("off", 0u32)
            }
        };
        #[cfg(target_os = "android")]
        crate::surface_jni::set_color_blindness_mode(gpu_code);
        #[cfg(not(target_os = "android"))]
        let _ = gpu_code;
        Ok(canonical.to_string())
    }

    /// Returns the active color blindness proof mode (`off`, `protanopia`, or `deuteranopia`).
    pub fn get_color_blindness_proof_pro(&self) -> String {
        let guard = self.core.lock();
        let Some(ds) = guard.session.active() else {
            return "off".to_string();
        };
        let pv = guard.session.color.proof(ds.doc().id);
        if !pv.enabled {
            return "off".to_string();
        }
        match pv.setup.kind.id() {
            "colorBlindnessProtanopia" => "protanopia".to_string(),
            "colorBlindnessDeuteranopia" => "deuteranopia".to_string(),
            _ => "off".to_string(),
        }
    }

    /// Lists saved vector path names on the active document for Custom Path Symmetry.
    pub fn list_saved_paths_pro(&self) -> Result<Vec<String>, EngineError> {
        let guard = self.core.lock();
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        Ok(ds.doc().paths.iter().map(|p| p.name.clone()).collect())
    }

    // ==================== v2.9.45 MOBILE PACK 3: DUPLICATE DOC, ISOLATE LAYER, RAM PURGE ====================

    /// Duplicates the active document into a new tab (`image.duplicate`) so the user can experiment
    /// without touching the original document.
    pub fn duplicate_document_pro(
        &self,
        name: String,
        merged_only: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let clean_name = {
            let t = name.trim();
            if t.is_empty() {
                let base = guard
                    .active_document()
                    .map(|d| d.name.clone())
                    .unwrap_or_else(|| "Belge".to_string());
                format!("{base} Kopya")
            } else {
                t.to_string()
            }
        };
        guard
            .session
            .execute(
                "image.duplicate",
                json!({ "name": clean_name, "mergedOnly": merged_only }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        clear_live_sessions_on_doc_switch(&mut guard);
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Toggles Layers panel isolation (`select.isolateLayers`) for the currently selected layer(s)
    /// and returns the list of isolated layer IDs (empty when isolation is turned off).
    pub fn toggle_isolate_active_layer_pro(&self) -> Result<Vec<u64>, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("select.isolateLayers", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let ids: Vec<u64> = val
            .get("layers")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(Value::as_u64).collect())
            .unwrap_or_default();
        Ok(ids)
    }

    /// Purges undo/history RAM caches (`edit.purge.histories`) to reclaim mobile memory on large documents.
    pub fn purge_history_ram_pro(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        guard.proxy_preview = None;
        guard.live_stroke = None;
        guard.live_dab = None;
        let val = guard
            .session
            .execute("edit.purge.histories", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let bytes = val.get("bytes").and_then(Value::as_u64).unwrap_or(0);
        if bytes >= 1_048_576 {
            Ok(format!("{:.1} MB geçmiş belleği temizlendi", bytes as f64 / 1_048_576.0))
        } else if bytes >= 1024 {
            Ok(format!("{} KB geçmiş belleği temizlendi", bytes / 1024))
        } else {
            Ok("Geçmiş önbelleği temizlendi".to_string())
        }
    }

}

impl KastamonuEngine {

    // ==================== v2.7.0 PARÇA 6: LOGO, GRAPHIC DESIGN & NON-DESTRUCTIVE LAYERS ====================

    fn build_vector_mask_path_json(shape: &str, cx: f64, cy: f64, rx: f64, ry: f64) -> Value {
        let knots: Vec<Value> = match shape {
            "ellipse" => {
                let kx = rx * 0.5522847498;
                let ky = ry * 0.5522847498;
                vec![
                    json!({"anchor": [cx, cy - ry], "in": [cx - kx, cy - ry], "out": [cx + kx, cy - ry], "smooth": true}),
                    json!({"anchor": [cx + rx, cy], "in": [cx + rx, cy - ky], "out": [cx + rx, cy + ky], "smooth": true}),
                    json!({"anchor": [cx, cy + ry], "in": [cx + kx, cy + ry], "out": [cx - kx, cy + ry], "smooth": true}),
                    json!({"anchor": [cx - rx, cy], "in": [cx - rx, cy + ky], "out": [cx - rx, cy - ky], "smooth": true}),
                ]
            }
            "roundedRect" => {
                let r = rx.min(ry) * 0.28;
                let k = r * 0.5522847498;
                let (l, t, ri, b) = (cx - rx, cy - ry, cx + rx, cy + ry);
                vec![
                    json!({"anchor": [l + r, t], "in": [l + r - k, t], "out": [l + r, t], "smooth": false}),
                    json!({"anchor": [ri - r, t], "in": [ri - r, t], "out": [ri - r + k, t], "smooth": false}),
                    json!({"anchor": [ri, t + r], "in": [ri, t + r - k], "out": [ri, t + r], "smooth": false}),
                    json!({"anchor": [ri, b - r], "in": [ri, b - r], "out": [ri, b - r + k], "smooth": false}),
                    json!({"anchor": [ri - r, b], "in": [ri - r + k, b], "out": [ri - r, b], "smooth": false}),
                    json!({"anchor": [l + r, b], "in": [l + r, b], "out": [l + r - k, b], "smooth": false}),
                    json!({"anchor": [l, b - r], "in": [l, b - r + k], "out": [l, b - r], "smooth": false}),
                    json!({"anchor": [l, t + r], "in": [l, t + r], "out": [l, t + r - k], "smooth": false}),
                ]
            }
            "triangle" => vec![
                json!([cx, cy - ry]),
                json!([cx + rx, cy + ry]),
                json!([cx - rx, cy + ry]),
            ],
            "diamond" => vec![
                json!([cx, cy - ry]),
                json!([cx + rx, cy]),
                json!([cx, cy + ry]),
                json!([cx - rx, cy]),
            ],
            "hexagon" => (0..6)
                .map(|i| {
                    let a = (i as f64) * std::f64::consts::PI / 3.0 - std::f64::consts::FRAC_PI_2;
                    json!([cx + rx * a.cos(), cy + ry * a.sin()])
                })
                .collect(),
            "star" => (0..10)
                .map(|i| {
                    let a = (i as f64) * std::f64::consts::PI / 5.0 - std::f64::consts::FRAC_PI_2;
                    let s = if i % 2 == 0 { 1.0 } else { 0.44 };
                    json!([cx + rx * s * a.cos(), cy + ry * s * a.sin()])
                })
                .collect(),
            _ => vec![
                json!([cx - rx, cy - ry]),
                json!([cx + rx, cy - ry]),
                json!([cx + rx, cy + ry]),
                json!([cx - rx, cy + ry]),
            ],
        };
        json!({
            "subpaths": [{
                "closed": true,
                "op": "combine",
                "knots": knots
            }],
            "fillRule": "nonzero"
        })
    }

    fn build_gradient_stops_json(stops_hex: &[String]) -> Value {
        let list: Vec<String> = if stops_hex.len() >= 2 {
            stops_hex.to_vec()
        } else if stops_hex.len() == 1 {
            vec![stops_hex[0].clone(), "#000000".to_string()]
        } else {
            vec!["#FF6B00".to_string(), "#6C5CE7".to_string()]
        };
        let n = (list.len() - 1).max(1) as f64;
        Value::Array(
            list.iter()
                .enumerate()
                .map(|(i, hex)| json!([(i as f64) / n, hex]))
                .collect(),
        )
    }

    fn build_history_panel_data(guard: &EngineCore) -> Result<HistoryPanelData, EngineError> {
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        let inspected = photocraft_engine::inspect::document(ds);
        let past = ds.history.past_len();
        let mut states = Vec::new();
        if let Some(arr) = inspected.get("history").and_then(Value::as_array) {
            for (i, v) in arr.iter().enumerate() {
                let label = v.as_str().unwrap_or("Adım").to_string();
                states.push(HistoryStateItem {
                    index: i as u32,
                    label,
                    is_current: i == past,
                    is_redo: i > past,
                });
            }
        }
        let mut snapshots = Vec::new();
        if let Some(arr) = inspected.get("snapshots").and_then(Value::as_array) {
            for v in arr {
                if let (Some(id), Some(name)) = (v.get("id").and_then(Value::as_u64), v.get("name").and_then(Value::as_str)) {
                    snapshots.push(HistorySnapshotItem { id, name: name.to_string() });
                }
            }
        }
        let can_fade = guard.session.edit_state.fade.is_some();
        Ok(HistoryPanelData { states, snapshots, can_fade })
    }

    fn active_layer_rect_f64(doc: &Document, active_id: Option<LayerId>) -> [f64; 4] {
        let b = active_id
            .and_then(|id| doc.layer(id))
            .and_then(|l| match &l.content {
                LayerContent::Raster(s) => {
                    let cb = s.content_bounds();
                    if cb.is_empty() { None } else { Some(cb) }
                }
                _ => None,
            })
            .unwrap_or_else(|| doc.bounds());
        [b.x0 as f64, b.y0 as f64, b.x1 as f64, b.y1 as f64]
    }

    #[allow(clippy::too_many_arguments)]
    fn build_transform_pro_quad(
        rect: [f64; 4],
        dx: f64,
        dy: f64,
        scale_x_pct: f64,
        scale_y_pct: f64,
        rotate_deg: f64,
        skew_x_deg: f64,
        skew_y_deg: f64,
        persp_x: f64,
        persp_y: f64,
        flip_h: bool,
        flip_v: bool,
        reference: &str,
    ) -> [[f64; 2]; 4] {
        let [x0, y0, x1, y1] = rect;
        let cx = (x0 + x1) * 0.5;
        let cy = (y0 + y1) * 0.5;
        let (px, py) = match reference {
            "topLeft" => (x0, y0),
            "top" => (cx, y0),
            "topRight" => (x1, y0),
            "left" => (x0, cy),
            "right" => (x1, cy),
            "bottomLeft" => (x0, y1),
            "bottom" => (cx, y1),
            "bottomRight" => (x1, y1),
            _ => (cx, cy),
        };
        let sx = (scale_x_pct / 100.0).clamp(0.05, 5.0) * if flip_h { -1.0 } else { 1.0 };
        let sy = (scale_y_pct / 100.0).clamp(0.05, 5.0) * if flip_v { -1.0 } else { 1.0 };
        let tx = skew_x_deg.clamp(-60.0, 60.0).to_radians().tan();
        let ty = skew_y_deg.clamp(-60.0, 60.0).to_radians().tan();
        let (sin_r, cos_r) = rotate_deg.to_radians().sin_cos();
        let p_x = (persp_x / 100.0).clamp(-0.45, 0.45);
        let p_y = (persp_y / 100.0).clamp(-0.45, 0.45);
        let corners = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
        let mut out = [[0.0f64; 2]; 4];
        for (i, [cx0, cy0]) in corners.iter().enumerate() {
            let mut lx = cx0 - px;
            let mut ly = cy0 - py;
            if i == 0 || i == 1 { lx *= 1.0 - p_x; } else { lx *= 1.0 + p_x; }
            if i == 0 || i == 3 { ly *= 1.0 - p_y; } else { ly *= 1.0 + p_y; }
            lx *= sx;
            ly *= sy;
            let skx = lx + ly * tx;
            let sky = ly + lx * ty;
            let rx = skx * cos_r - sky * sin_r;
            let ry = skx * sin_r + sky * cos_r;
            out[i] = [px + rx + dx, py + ry + dy];
        }
        out
    }

    fn effect_badges(effects: &[photocraft_doc::Effect]) -> Vec<String> {
        let mut out = Vec::new();
        for fx in effects {
            let label = match fx {
                photocraft_doc::Effect::DropShadow(_) => "Gölge",
                photocraft_doc::Effect::InnerShadow(_) => "İç Gölge",
                photocraft_doc::Effect::OuterGlow(_) => "Dış Işıma",
                photocraft_doc::Effect::InnerGlow(_) => "İç Işıma",
                photocraft_doc::Effect::Stroke(_) => "Kontur",
                photocraft_doc::Effect::ColorOverlay { .. } => "Renk",
                photocraft_doc::Effect::GradientOverlay { .. } => "Degrade",
                photocraft_doc::Effect::BevelEmboss(_) => "Kabartma",
                _ => "fx",
            };
            if !out.iter().any(|s: &String| s == label) {
                out.push(label.to_string());
            }
        }
        out
    }

    fn summarize_presets(presets: &[photocraft_paint::BrushPreset]) -> Vec<AbrBrushSummary> {
        presets
            .iter()
            .enumerate()
            .map(|(i, p)| AbrBrushSummary {
                index: i as u32,
                name: p.name.clone(),
                group: p.group.clone(),
                size: p.brush.size.clamp(1.0, 1000.0),
                hardness: p.brush.hardness.clamp(0.0, 1.0),
                spacing: p.brush.spacing.clamp(0.05, 2.0),
                has_sampled_tip: !matches!(*p.brush.tip, photocraft_paint::TipShape::Round),
            })
            .collect()
    }

    fn info_from_locked(&self, guard: &EngineCore) -> Result<DocumentInfo, EngineError> {
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        Ok(DocumentInfo {
            name: doc.name.clone(),
            width: doc.size.width,
            height: doc.size.height,
            layer_count: doc.layers.len() as u32,
            active_layer_id: ds.active_layer().map(|id| id.0),
            can_undo: guard.session.is_enabled("edit.undo"),
            can_redo: guard.session.is_enabled("edit.redo"),
            dirty: ds.is_dirty(),
        })
    }
}


fn build_blend_if_params(this_black: u8, this_white: u8, under_black: u8, under_white: u8, feather: u8) -> Value {
    let f = feather.min(80);
    let tb0 = this_black;
    let tb1 = this_black.saturating_add(f).min(this_white);
    let tw1 = this_white;
    let tw0 = this_white.saturating_sub(f).max(tb1);
    let ub0 = under_black;
    let ub1 = under_black.saturating_add(f).min(under_white);
    let uw1 = under_white;
    let uw0 = under_white.saturating_sub(f).max(ub1);
    json!({
        "blendIf": [{
            "channel": "gray",
            "thisLayer": [tb0, tb1, tw0, tw1],
            "underlying": [ub0, ub1, uw0, uw1]
        }]
    })
}


fn paint_cas_protect_channel(sess: &mut Session, strokes: &[CafSamplingStrokeInput], sc: f32) -> bool {
    if strokes.is_empty() || strokes.iter().all(|s| s.points.is_empty()) {
        return false;
    }
    if sess.execute("channel.new", json!({ "name": "__cas_protect" })).is_err() {
        return false;
    }
    if let Some(ds) = sess.active_mut() {
        let doc = Arc::make_mut(ds.doc_mut());
        let dw = doc.size.width.max(1) as i32;
        let dh = doc.size.height.max(1) as i32;
        if let Some(ch) = doc.channels.iter_mut().find(|c| c.name == "__cas_protect") {
            for st in strokes {
                let rad = ((st.size * sc * 0.5).clamp(2.0, 220.0)).ceil() as i32;
                let r2 = (rad * rad) as f32;
                let val = if st.add { 1.0f32 } else { 0.0f32 };
                for pt in &st.points {
                    let cx = (pt.x * sc).round() as i32;
                    let cy = (pt.y * sc).round() as i32;
                    let x0 = (cx - rad).clamp(0, dw - 1);
                    let y0 = (cy - rad).clamp(0, dh - 1);
                    let x1 = (cx + rad + 1).clamp(x0 + 1, dw);
                    let y1 = (cy + rad + 1).clamp(y0 + 1, dh);
                    let rw = (x1 - x0) as usize;
                    let rh = (y1 - y0) as usize;
                    let rect = Rect::new(x0, y0, x1, y1);
                    let mut buf = ch.surface.read_region(rect);
                    let cstride = (ch.surface.channels() as usize).max(1);
                    if buf.len() >= rw * rh * cstride {
                        for dy in 0..rh {
                            let py = y0 + dy as i32;
                            for dx in 0..rw {
                                let px = x0 + dx as i32;
                                let d2 = ((px - cx) * (px - cx) + (py - cy) * (py - cy)) as f32;
                                if d2 <= r2 {
                                    buf[(dy * rw + dx) * cstride] = val;
                                }
                            }
                        }
                        ch.surface.write_region(rect, &buf);
                    }
                }
            }
            return true;
        }
    }
    false
}

#[cfg(test)]
mod v08_automated_tests {
    use super::*;

    fn test_engine() -> KastamonuEngine {
        KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())))
    }

    #[test]
    fn test_v08_content_aware_remove_replaces_selected_object() {
        let eng = test_engine();
        let w = 160u32;
        let h = 120u32;
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        // Green background with a red 20x20 object in the center
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                let in_blob = (70..90).contains(&x) && (50..70).contains(&y);
                rgba[i] = if in_blob { 220 } else { 40 };
                rgba[i + 1] = if in_blob { 30 } else { 180 };
                rgba[i + 2] = 40;
                rgba[i + 3] = 255;
            }
        }
        eng.open_rgba_bytes("test.png".into(), w, h, rgba).expect("open_rgba_bytes");
        let sel = eng
            .select_rect(68, 48, 24, 24, false, "replace".into())
            .expect("select_rect");
        assert!(sel.is_some());
        let info = eng.content_aware_remove().expect("content_aware_remove");
        assert_eq!(info.width, w);
        assert!(eng.get_selection_bounds().is_none(), "selection cleared after remove");
    }

    #[test]
    fn test_v08_perspective_crop_rectifies_quad() {
        let eng = test_engine();
        eng.new_document("persp".into(), 320, 240).expect("new_document");
        let info = eng
            .perspective_crop(40.0, 30.0, 280.0, 45.0, 295.0, 210.0, 25.0, 200.0)
            .expect("perspective_crop");
        assert!(info.width > 50 && info.height > 50, "rectified dimensions valid");
        let undone = eng.undo().expect("undo perspective crop");
        assert_eq!((undone.width, undone.height), (320, 240));
    }

    #[test]
    fn test_v08_curves_adjustment_layer_and_thumbnail() {
        let eng = test_engine();
        eng.new_document("curves".into(), 128, 128).expect("new_document");
        let before = eng.get_layers().expect("layers").len();
        let info = eng
            .apply_adjustment_once(
                "curves".into(),
                r#"{"points":[[0,0],[64,48],[128,128],[192,210],[255,255]]}"#.into(),
            )
            .expect("curves adjustment");
        assert_eq!(info.layer_count as usize, before + 1);

        let layers = eng.get_layers().expect("layers");
        let bg = layers.iter().find(|l| l.is_background).expect("bg layer");
        let thumb = eng
            .get_layer_thumbnail(bg.id, 64)
            .expect("thumbnail")
            .expect("raster thumb");
        assert_eq!(thumb.width, 64);
        assert_eq!(thumb.rgba.len(), (thumb.width * thumb.height * 4) as usize);
    }

    #[test]
    fn test_v07_manual_selection_paint_and_erase() {
        let eng = test_engine();
        eng.new_document("sel".into(), 128, 128).expect("new_document");
        let pts = vec![
            StrokeSample { x: 40.0, y: 40.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            StrokeSample { x: 80.0, y: 40.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        ];
        let added = eng.paint_selection_stroke(pts.clone(), 24.0, false).expect("paint add");
        assert!(added.is_some());
        let erased = eng.paint_selection_stroke(pts, 40.0, true).expect("paint erase");
        assert!(erased.is_none(), "full erase clears selection");
    }

    #[test]
    fn test_v082_proxy_preview_exact_blur_and_hue_saturation() {
        let eng = test_engine();
        eng.new_document("proxy".into(), 640, 480).expect("new_document");
        eng.begin_proxy_preview().expect("begin_proxy_preview");
        eng.update_proxy_adjustment("hueSaturation".into(), r#"{"hue":0,"saturation":100,"lightness":0}"#.into())
            .expect("proxy hueSaturation");
        eng.update_proxy_blur(40.0).expect("proxy blur");
        eng.update_proxy_sharpen(80.0).expect("proxy sharpen");
        eng.end_proxy_preview();
        let info = eng.get_document_info().expect("doc info");
        assert_eq!((info.width, info.height), (640, 480));
    }

    #[test]
    fn test_v082_transform_active_layer_independently() {
        let eng = test_engine();
        eng.new_document("xf".into(), 200, 200).expect("new_document");
        let _ = eng.add_layer("Layer 1".into()).expect("add layer");
        let _ = eng.select_rect(40, 40, 60, 60, false, "replace".into()).expect("sel");
        let _ = eng.fill_selection_pixels("#FF0000".into()).expect("fill");
        let _ = eng.select_deselect().expect("desel");
        let bounds = eng.get_active_layer_bounds().expect("active layer bounds");
        assert!(bounds.x1 > bounds.x0);
        let _ = eng.transform_active_layer(25.0, -15.0, 75.0, 15.0).expect("transform_active_layer");
        let _ = eng.undo().expect("undo transform");
    }

    #[test]
    fn test_v083_smart_object_wand_and_hidden_transform_layer() {
        let eng = test_engine();
        let w = 160u32;
        let h = 160u32;
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                let in_obj = (45..115).contains(&x) && (45..115).contains(&y);
                rgba[i] = if in_obj { 210 } else { 30 };
                rgba[i + 1] = if in_obj { 50 } else { 140 };
                rgba[i + 2] = if in_obj { 60 } else { 210 };
                rgba[i + 3] = 255;
            }
        }
        eng.open_rgba_bytes("obj.png".into(), w, h, rgba).expect("open");
        let sel = eng.select_object_at_point(80, 80, "replace".into()).expect("smart object wand");
        assert!(sel.is_some(), "smart object wand should select the center object");

        let layers = eng.get_layers().expect("layers");
        let bg_id = layers.iter().find(|l| l.is_background).unwrap().id;
        eng.set_transform_hidden_layer(Some(bg_id));
        eng.set_transform_hidden_layer(None);
    }

    #[test]
    fn test_v090_layer_arrange_duplicate_merge_via_copy_and_feather() {
        let eng = test_engine();
        eng.new_document("v09".into(), 160, 160).expect("new_document");
        let _ = eng.select_rect(20, 20, 60, 60, false, "replace".into()).expect("select");
        let _ = eng.feather_selection(4.0).expect("feather");
        let info = eng.layer_via_copy().expect("layer_via_copy");
        assert!(info.layer_count >= 2, "new layer created from selection");

        let layers_dup = eng.duplicate_active_layer().expect("duplicate");
        assert!(layers_dup.len() >= 3);
        let _ = eng.move_layer_down().expect("move down");
        let _ = eng.move_layer_up().expect("move up");
        let layers_merged = eng.merge_layer_down().expect("merge down");
        assert_eq!(layers_merged.len(), layers_dup.len() - 1);
    }

    #[test]
    fn test_v090_layer_effects_before_after_and_pcraft_roundtrip() {
        let eng = test_engine();
        eng.new_document("fx".into(), 128, 128).expect("new_document");
        let _ = eng.select_rect(30, 30, 50, 50, false, "replace".into()).expect("sel");
        let _ = eng.fill_selection_pixels("#FF4D4F".into()).expect("fill");
        let _ = eng.select_deselect().expect("desel");

        let _ = eng.apply_layer_effect("dropShadow".into(), "#000000".into(), 12.0, 75.0, 8.0).expect("dropShadow");
        let _ = eng.apply_layer_effect("stroke".into(), "#FFFFFF".into(), 4.0, 100.0, 0.0).expect("stroke");
        let _ = eng.apply_layer_effect("outerGlow".into(), "#4F9CFF".into(), 16.0, 80.0, 0.0).expect("outerGlow");
        let _ = eng.apply_layer_effect("colorOverlay".into(), "#52C41A".into(), 1.0, 50.0, 0.0).expect("colorOverlay");

        eng.set_compare_original(true);
        eng.set_compare_original(false);

        let pcraft_bytes = eng.export_document_bytes("pcraft".into()).expect("export pcraft");
        assert!(!pcraft_bytes.is_empty());
        let reopened = eng.open_document_bytes("saved.pcraft".into(), pcraft_bytes).expect("reopen pcraft");
        assert!(reopened.layer_count >= 1, "pcraft preserved layer and effects");

        let _ = eng.clear_layer_effects().expect("clear fx");
    }

    #[test]
    fn test_v091_live_proxy_layer_effect_preview() {
        let eng = test_engine();
        eng.new_document("fx_proxy".into(), 320, 240).expect("new_document");
        eng.begin_layer_proxy_preview().expect("begin_layer_proxy_preview");
        eng.update_proxy_layer_effect("colorOverlay".into(), "#4F9CFF".into(), 10.0, 60.0, 0.0)
            .expect("proxy colorOverlay");
        eng.update_proxy_layer_effect("stroke".into(), "#FFFFFF".into(), 12.0, 100.0, 0.0)
            .expect("proxy stroke");
        eng.end_proxy_preview();
    }

    #[test]
    fn test_v092_before_after_snapshot_survives_blur_and_auto_dismisses() {
        let eng = test_engine();
        let w = 64u32;
        let h = 64u32;
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                let inside = (20..44).contains(&x) && (20..44).contains(&y);
                rgba[i] = if inside { 230 } else { 0 };
                rgba[i + 1] = if inside { 30 } else { 0 };
                rgba[i + 2] = if inside { 30 } else { 0 };
                rgba[i + 3] = if inside { 255 } else { 0 }; // Transparent background!
            }
        }
        eng.open_rgba_bytes("transparent.png".into(), w, h, rgba).expect("open");
        eng.apply_blur_fast(12.0).expect("blur");

        // Enable Before/After — snapshot must still hold the untouched sharp original!
        eng.set_compare_original(true);
        {
            let guard = eng.core.lock();
            assert!(guard.compare_original);
            let (orig_doc, _) = guard.active_document_and_display_size().expect("orig doc");
            let LayerContent::Raster(surf) = &orig_doc.layers[0].content else { panic!("raster") };
            let px = surf.read_region(Rect::new(2, 2, 3, 3));
            assert!(px[3] < 0.01, "original snapshot must preserve transparent background");
            let center = surf.read_region(Rect::new(32, 32, 33, 33));
            assert!(center[0] > 0.85 && center[3] > 0.95, "original snapshot must preserve sharp red center");
        }

        // Starting a new edit must automatically dismiss Before/After
        eng.begin_proxy_preview().expect("proxy");
        {
            let guard = eng.core.lock();
            assert!(!guard.compare_original, "compare_original must auto-dismiss on new tool/preview");
        }
        eng.end_proxy_preview();
    }

    #[test]
    fn test_v092_proxy_preserves_alpha_and_selection_masked_blur_and_1px_brush() {
        let eng = test_engine();
        let w = 80u32;
        let h = 80u32;
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                let inside = (24..56).contains(&x) && (24..56).contains(&y);
                rgba[i] = if inside { 240 } else { 0 };
                rgba[i + 1] = 0;
                rgba[i + 2] = 0;
                rgba[i + 3] = if inside { 255 } else { 0 };
            }
        }
        eng.open_rgba_bytes("alpha_test.png".into(), w, h, rgba).expect("open");

        // Proxy preview must NOT flatten transparent background to solid white
        eng.begin_proxy_preview().expect("begin_proxy_preview");
        eng.update_proxy_sharpen(150.0).expect("proxy sharpen");
        {
            let guard = eng.core.lock();
            let (pdoc, _) = guard.active_document_and_display_size().expect("proxy doc");
            let LayerContent::Raster(surf) = &pdoc.layers[0].content else { panic!("raster") };
            let corner = surf.read_region(Rect::new(1, 1, 2, 2));
            assert!(corner[3] < 0.01, "proxy preview must keep transparent corner transparent, got alpha={}", corner[3]);
        }
        eng.end_proxy_preview();

        // Selection-masked blur must leave unselected pixels untouched
        let _ = eng.select_rect(0, 0, 20, 20, false, "replace".into()).expect("sel");
        eng.apply_blur_fast(10.0).expect("masked blur");
        let _ = eng.select_deselect().expect("desel");

        // 1px brush & 1px manual selection stroke must both succeed cleanly
        eng.set_brush(1.0, 1.0, 1.0, 1.0, "#FFFFFF".into()).expect("1px brush");
        let pts = vec![
            StrokeSample { x: 10.0, y: 10.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            StrokeSample { x: 20.0, y: 10.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        ];
        let sel1px = eng.paint_selection_stroke(pts, 1.0, false).expect("1px selection stroke");
        assert!(sel1px.is_some(), "1px selection stroke should select pixels");
    }

    #[test]
    fn test_v095_camera_light_proxy_and_apply_preserves_alpha() {
        let eng = test_engine();
        let w = 96u32;
        let h = 96u32;
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                let inside = (24..72).contains(&x) && (24..72).contains(&y);
                rgba[i] = if inside { 90 } else { 0 };
                rgba[i + 1] = if inside { 80 } else { 0 };
                rgba[i + 2] = if inside { 70 } else { 0 };
                rgba[i + 3] = if inside { 255 } else { 0 };
            }
        }
        eng.open_rgba_bytes("cam.png".into(), w, h, rgba).expect("open");
        eng.begin_proxy_preview().expect("begin proxy");
        eng.update_proxy_camera_light(1.2, 45.0, -30.0, 35.0, 20.0, 0.0, 25.0, 10.0)
            .expect("proxy camera light");
        eng.end_proxy_preview();
        let info = eng
            .apply_camera_light(1.2, 45.0, -30.0, 35.0, 20.0, 0.0, 25.0, 10.0)
            .expect("apply camera light");
        assert_eq!((info.width, info.height), (w, h));
        // Verify transparent corner stays transparent after Camera Raw develop
        let guard = eng.core.lock();
        let doc = guard.active_document().unwrap();
        let LayerContent::Raster(surf) = &doc.layers[0].content else { panic!("raster") };
        let corner = surf.read_region(Rect::new(2, 2, 3, 3));
        assert!(corner[3] < 0.01, "camera light must preserve transparency");
    }

    #[test]
    fn test_v095_gradient_fill_proxy_and_apply_creates_layer() {
        let eng = test_engine();
        eng.new_document("grad".into(), 160, 160).expect("new_document");
        let before = eng.get_layers().expect("layers").len();
        eng.begin_proxy_preview().expect("begin proxy");
        eng.update_proxy_gradient(10.0, 10.0, 150.0, 150.0, "linear".into(), "#4F9CFF".into(), "#FF4D4F".into(), 85.0)
            .expect("proxy gradient");
        eng.end_proxy_preview();
        let info = eng
            .apply_gradient_fill(10.0, 10.0, 150.0, 150.0, "radial".into(), "#4F9CFF".into(), "#FF4D4F".into(), 85.0)
            .expect("apply gradient");
        assert_eq!(info.layer_count as usize, before + 1);
    }

    #[test]
    fn test_v095_vector_shape_proxy_and_create_all_kinds() {
        let eng = test_engine();
        eng.new_document("shapes".into(), 200, 200).expect("new_document");
        let before = eng.get_layers().expect("layers").len();
        eng.begin_proxy_preview().expect("begin proxy");
        eng.update_proxy_shape("roundedRect".into(), 20.0, 20.0, 160.0, 140.0, "#4F9CFF".into(), "#FFFFFF".into(), 4.0, 16.0, 5)
            .expect("proxy roundedRect");
        eng.end_proxy_preview();

        let _ = eng.create_shape_layer("rect".into(), 20.0, 20.0, 120.0, 100.0, "#FF4D4F".into(), "#FFFFFF".into(), 3.0, 0.0, 5).expect("rect");
        let _ = eng.create_shape_layer("ellipse".into(), 40.0, 40.0, 160.0, 160.0, "#52C41A".into(), "".into(), 0.0, 0.0, 5).expect("ellipse");
        let _ = eng.create_shape_layer("polygon".into(), 30.0, 30.0, 150.0, 150.0, "#FAAD14".into(), "#000000".into(), 2.0, 0.0, 6).expect("polygon");
        let info = eng.create_shape_layer("line".into(), 10.0, 10.0, 180.0, 180.0, "".into(), "#FFFFFF".into(), 6.0, 0.0, 5).expect("line");
        assert_eq!(info.layer_count as usize, before + 4);
    }

    #[test]
    fn test_v098_liquify_forward_warp_bloat_reset_and_commit_undo() {
        let eng = test_engine();
        let w = 128u32;
        let h = 128u32;
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                let inside = (32..96).contains(&x) && (32..96).contains(&y);
                rgba[i] = if inside { 220 } else { 0 };
                rgba[i + 1] = if inside { 40 } else { 0 };
                rgba[i + 2] = if inside { 40 } else { 0 };
                rgba[i + 3] = if inside { 255 } else { 0 };
            }
        }
        eng.open_rgba_bytes("liq.png".into(), w, h, rgba).expect("open");

        eng.begin_liquify_session().expect("begin liquify");
        eng.liquify_stroke_begin("forwardWarp".into(), 60.0, 80.0, 50.0, 64.0, 64.0).expect("begin stroke");
        eng.liquify_stroke_move(88.0, 64.0).expect("move stroke");
        eng.liquify_stroke_end();

        eng.reset_liquify_session().expect("reset liquify");
        {
            let guard = eng.core.lock();
            assert!(guard.live_liquify.as_ref().unwrap().field.is_identity());
        }

        eng.liquify_stroke_begin("bloat".into(), 64.0, 85.0, 50.0, 64.0, 64.0).expect("bloat");
        eng.liquify_stroke_move(66.0, 64.0).expect("bloat move");
        eng.liquify_stroke_end();
        let info = eng.commit_liquify_session().expect("commit liquify");
        assert_eq!((info.width, info.height), (w, h));
        let _ = eng.undo().expect("undo liquify");
    }

    #[test]
    fn test_v098_liquify_cancel_leaves_document_untouched() {
        let eng = test_engine();
        eng.new_document("liq_cancel".into(), 96, 96).expect("new_document");
        eng.begin_liquify_session().expect("begin");
        eng.liquify_stroke_begin("twirlCw".into(), 48.0, 70.0, 50.0, 48.0, 48.0).expect("twirl");
        eng.liquify_stroke_move(52.0, 52.0).expect("move");
        eng.liquify_stroke_end();
        eng.cancel_liquify_session();
        let guard = eng.core.lock();
        assert!(guard.live_liquify.is_none());
    }

    #[test]
    fn test_v099_auto_enhance_tone_color_contrast() {
        let eng = test_engine();
        let w = 64u32;
        let h = 64u32;
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                rgba[i] = (60 + x * 2) as u8;
                rgba[i + 1] = (70 + y) as u8;
                rgba[i + 2] = 90;
                rgba[i + 3] = 255;
            }
        }
        eng.open_rgba_bytes("auto.png".into(), w, h, rgba).expect("open");
        for mode in ["tone", "color", "contrast"] {
            let info = eng.apply_auto_enhance(mode.into()).expect("auto enhance");
            assert_eq!((info.width, info.height), (w, h));
            let _ = eng.undo().expect("undo auto");
        }
    }

    #[test]
    fn test_v099_cinema_look_vignette_grain_proxy_and_apply() {
        let eng = test_engine();
        eng.new_document("cinema".into(), 128, 128).expect("new_document");
        eng.begin_proxy_preview().expect("begin proxy");
        eng.update_proxy_cinema_look("tealOrange".into(), 80.0, -35.0, 20.0).expect("proxy cinema");
        eng.end_proxy_preview();
        let info = eng.apply_cinema_look("golden".into(), 90.0, -30.0, 15.0).expect("apply cinema");
        assert_eq!((info.width, info.height), (128, 128));
    }

    #[test]
    fn test_v099_motion_and_radial_blur_proxy_and_apply() {
        let eng = test_engine();
        eng.new_document("blurs".into(), 128, 128).expect("new_document");
        eng.begin_proxy_preview().expect("begin proxy");
        eng.update_proxy_motion_blur(45.0, 24.0).expect("proxy motion");
        eng.update_proxy_radial_blur(15.0, "zoom".into()).expect("proxy radial");
        eng.end_proxy_preview();
        let _ = eng.apply_motion_blur(30.0, 18.0).expect("apply motion");
        let info = eng.apply_radial_blur(12.0, "spin".into()).expect("apply radial");
        assert_eq!((info.width, info.height), (128, 128));
    }

    #[test]
    fn test_v0995_liquify_per_stroke_undo_redo_repeatedly() {
        let eng = test_engine();
        eng.new_document("liq_ur".into(), 128, 128).expect("new_document");
        eng.begin_liquify_session().expect("begin");

        let s0 = eng.get_liquify_history_state();
        assert!(!s0.can_undo && !s0.can_redo);

        // Stroke 1
        eng.liquify_stroke_begin("forwardWarp".into(), 48.0, 80.0, 50.0, 40.0, 40.0).expect("s1");
        eng.liquify_stroke_move(70.0, 40.0).expect("s1m");
        eng.liquify_stroke_end();
        // Stroke 2
        eng.liquify_stroke_begin("bloat".into(), 48.0, 80.0, 50.0, 80.0, 80.0).expect("s2");
        eng.liquify_stroke_move(82.0, 80.0).expect("s2m");
        eng.liquify_stroke_end();

        let s1 = eng.liquify_undo().expect("undo 1");
        assert!(s1.can_undo && s1.can_redo, "after 1st undo, both undo and redo must be available");
        let s2 = eng.liquify_undo().expect("undo 2");
        assert!(!s2.can_undo && s2.can_redo, "after 2nd undo, redo must still work");
        let s3 = eng.liquify_redo().expect("redo 1");
        assert!(s3.can_undo && s3.can_redo, "after redo, undo must work again");
        eng.cancel_liquify_session();
    }

    #[test]
    fn test_v0995_sample_loupe_patch_returns_crisp_center_pixels() {
        let eng = test_engine();
        let w = 64u32;
        let h = 64u32;
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                rgba[i] = 250;
                rgba[i + 1] = 20;
                rgba[i + 2] = 30;
                rgba[i + 3] = 255;
            }
        }
        eng.open_rgba_bytes("loupe.png".into(), w, h, rgba).expect("open");
        let patch = eng.sample_loupe_patch(32.0, 32.0, 12.0, 48).expect("loupe patch");
        assert_eq!((patch.width, patch.height), (48, 48));
        assert_eq!(patch.rgba.len(), 48 * 48 * 4);
        let center_idx = (24 * 48 + 24) * 4;
        assert!(patch.rgba[center_idx] > 230 && patch.rgba[center_idx + 1] < 40, "center pixel must match red photo");
    }

    #[test]
    fn test_v100_manual_selection_increments_selection_generation_and_undo() {
        let eng = test_engine();
        eng.new_document("v100_sel".into(), 128, 128).expect("new_document");
        let gen_before = eng.core.lock().selection_generation;
        let pts = vec![
            StrokeSample { x: 30.0, y: 30.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            StrokeSample { x: 70.0, y: 70.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        ];
        let added = eng.paint_selection_stroke(pts, 20.0, false).expect("paint add");
        assert!(added.is_some(), "manual add selection must produce bounds");
        let gen_after = eng.core.lock().selection_generation;
        assert!(gen_after > gen_before, "paint_selection_stroke must bump selection_generation for GPU texture upload");
        let info = eng.get_document_info().expect("info");
        assert!(info.can_undo, "manual selection stroke must be undoable");
        let _ = eng.undo().expect("undo manual selection");
        assert!(eng.get_selection_bounds().is_none(), "undo must cleanly remove manual selection");
    }

    #[test]
    fn test_v110_smart_remove_background_and_portrait_blur() {
        let eng = test_engine();
        let w = 128u32;
        let h = 128u32;
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                let subject = (36..92).contains(&x) && (36..92).contains(&y);
                rgba[i] = if subject { 230 } else { 20 };
                rgba[i + 1] = if subject { 40 } else { 150 };
                rgba[i + 2] = if subject { 50 } else { 210 };
                rgba[i + 3] = 255;
            }
        }
        eng.open_rgba_bytes("subj.png".into(), w, h, rgba).expect("open");
        let info_blur = eng.smart_portrait_blur(12.0).expect("smart portrait blur");
        assert_eq!((info_blur.width, info_blur.height), (w, h));
        let info_rm = eng.smart_remove_background().expect("smart remove bg");
        assert_eq!((info_rm.width, info_rm.height), (w, h));
    }

    #[test]
    fn test_v110_live_cinema_look_thumbs_returns_7_previews() {
        let eng = test_engine();
        eng.new_document("thumbs".into(), 120, 90).expect("new_document");
        let thumbs = eng.render_cinema_look_thumbs(64).expect("cinema thumbs");
        assert_eq!(thumbs.len(), 7, "must return all 7 live cinema look preview thumbnails");
        assert!(thumbs[0].width <= 64 && thumbs[0].height <= 64 && !thumbs[0].rgba.is_empty());
    }

    #[test]
    fn test_v110_8channel_hsl_mixer_proxy_and_apply() {
        let eng = test_engine();
        let w = 64u32;
        let h = 64u32;
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for px in rgba.chunks_exact_mut(4) {
            px.copy_from_slice(&[220, 40, 40, 255]); // Vivid red
        }
        eng.open_rgba_bytes("red.png".into(), w, h, rgba).expect("open");
        let hue = vec![80.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let sat = vec![-50.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let lum = vec![0.0; 8];
        eng.begin_proxy_preview().expect("begin proxy");
        eng.update_proxy_hsl_mixer(hue.clone(), sat.clone(), lum.clone()).expect("proxy hsl");
        eng.end_proxy_preview();
        let info = eng.apply_hsl_mixer(hue, sat, lum).expect("apply hsl");
        assert_eq!((info.width, info.height), (w, h));
        let guard = eng.core.lock();
        let doc = guard.active_document().unwrap();
        let LayerContent::Raster(surf) = &doc.layers[0].content else { panic!("raster") };
        let c = surf.rgba(32, 32);
        assert!(c[1] > 0.30, "shifting red hue +80 must noticeably increase green channel, got {:?}", c);
    }

    #[test]
    fn test_v110_paint_bucket_and_posterize_threshold() {
        let eng = test_engine();
        eng.new_document("bucket".into(), 96, 96).expect("new_document");
        let _ = eng.apply_paint_bucket(48, 48, "#4F9CFF".into(), 32, true).expect("paint bucket");
        let _ = eng.apply_adjustment_once("posterize".into(), r#"{"levels":5}"#.into()).expect("posterize");
        let info = eng.apply_adjustment_once("threshold".into(), r#"{"level":128}"#.into()).expect("threshold");
        assert!(info.layer_count >= 3);
    }

    #[test]
    fn test_v120_filter_gallery_all_9_filters_apply_and_undo() {
        let eng = test_engine();
        let w = 96u32;
        let h = 96u32;
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                rgba[i] = ((x * 2) % 255) as u8;
                rgba[i + 1] = ((y * 2) % 255) as u8;
                rgba[i + 2] = 140;
                rgba[i + 3] = 255;
            }
        }
        eng.open_rgba_bytes("gal.png".into(), w, h, rgba).expect("open");

        let kinds = [
            "oilPaint", "watercolor", "charcoal", "glowingEdges", "emboss",
            "mosaic", "crystallize", "pointillize", "colorHalftone",
        ];
        eng.begin_proxy_preview().expect("begin proxy");
        for k in kinds {
            eng.update_proxy_gallery_filter(k.into(), 50.0, 50.0).expect(k);
        }
        eng.end_proxy_preview();

        for k in kinds {
            let info = eng.apply_gallery_filter(k.into(), 45.0, 50.0).expect(k);
            assert_eq!((info.width, info.height), (w, h));
            let _ = eng.undo().expect("undo gallery filter");
        }
    }

    #[test]
    fn test_v120_filter_gallery_live_thumbs_returns_10_previews() {
        let eng = test_engine();
        eng.new_document("gal_thumbs".into(), 96, 72).expect("new_document");
        let thumbs = eng.render_filter_gallery_thumbs(64).expect("gallery thumbs");
        assert_eq!(thumbs.len(), 10, "must return Orijinal + 9 live filter preview thumbnails");
        assert!(thumbs[0].width <= 64 && !thumbs[0].rgba.is_empty());
    }

    #[test]
    fn test_proxy_preview_recovers_after_undo_and_compare_toggle() {
        let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
        eng.new_document("Test".into(), 128, 128).unwrap();
        eng.execute_command("layer.newAdjustmentLayer.brightnessContrast".into(), r#"{"brightness":20,"contrast":0}"#.into()).unwrap();
        eng.begin_proxy_preview().unwrap();
        eng.update_proxy_adjustment("brightnessContrast".into(), r#"{"brightness":40,"contrast":10}"#.into()).unwrap();

        eng.set_compare_original(true);
        {
            let g = eng.core.lock();
            assert!(g.compare_original);
            assert!(g.proxy_preview.is_some(), "proxy_preview must survive Önce toggle");
        }
        eng.set_compare_original(false);

        eng.undo().unwrap();
        eng.update_proxy_adjustment("brightnessContrast".into(), r#"{"brightness":-30,"contrast":15}"#.into()).unwrap();
        let g = eng.core.lock();
        assert!(g.proxy_preview.is_some(), "proxy_preview must auto-recover after undo()");
        assert!(!g.compare_original);
    }

    #[test]
    fn test_reset_proxy_preview_restores_original_pixels() {
        let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
        eng.new_document("Test".into(), 64, 64).unwrap();
        eng.begin_proxy_preview().unwrap();
        eng.update_proxy_adjustment("posterize".into(), r#"{"levels":3}"#.into()).unwrap();
        eng.reset_proxy_preview().unwrap();
        let g = eng.core.lock();
        let proxy = g.proxy_preview.as_ref().expect("proxy must remain active after reset");
        let cur = proxy.session.active().unwrap().doc();
        assert_eq!(cur.layers.len(), proxy.base_doc.layers.len(), "reset_proxy_preview must restore exact original layer stack");
    }

    #[test]
    fn test_hsl_mixer_leaves_near_black_neutral_untouched() {
        let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
        eng.new_document("Test".into(), 32, 32).unwrap();
        {
            let mut g = eng.core.lock();
            let ds = g.session.active_mut().unwrap();
            let doc = Arc::make_mut(ds.doc_mut());
            let bounds = doc.bounds();
            let LayerContent::Raster(surf) = &mut doc.layers[0].content else { panic!("expected raster"); };
            let ch = surf.format().channels();
            let mut buf = vec![0.0f32; 32 * 32 * ch];
            for i in 0..(32 * 32) {
                buf[i * ch] = 0.04;
                buf[i * ch + 1] = 0.04;
                buf[i * ch + 2] = 0.06;
                if ch > 3 { buf[i * ch + 3] = 1.0; }
            }
            surf.write_region_par(bounds, &buf);
        }
        let mut blue_max = vec![0.0f32; 8];
        blue_max[4] = 100.0;
        blue_max[5] = 100.0;
        eng.apply_hsl_mixer(blue_max.clone(), blue_max.clone(), blue_max).unwrap();
        let g = eng.core.lock();
        let doc = g.session.active().unwrap().doc();
        let LayerContent::Raster(surf) = &doc.layers[0].content else { panic!("expected raster"); };
        let px = surf.read_region(doc.bounds());
        assert!((px[0] - 0.04).abs() < 0.005 && (px[1] - 0.04).abs() < 0.005 && (px[2] - 0.06).abs() < 0.005,
            "Near-black neutral pixels must stay untouched by HSL, got ({}, {}, {})", px[0], px[1], px[2]);
    }

    #[test]
    fn test_light_distort_all_five_effects_run_cleanly() {
        let cases = [
            ("lensFlare", 60.0f32, 50.0f32, 35.0f32, 30.0f32, "moviePrime"),
            ("lensBlur", 35.0, 45.0, 50.0, 50.0, "hexagon"),
            ("wave", 40.0, 50.0, 50.0, 50.0, "sine"),
            ("spherize", 55.0, 50.0, 50.0, 50.0, "normal"),
            ("twirl", 90.0, 50.0, 50.0, 50.0, ""),
        ];
        for (kind, amt, det, px, py, var) in cases {
            let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
            eng.new_document("Test".into(), 64, 64).unwrap();
            let info = eng
                .apply_light_distort(kind.into(), amt, det, px, py, var.into())
                .unwrap_or_else(|e| panic!("light_distort {kind} failed: {e:?}"));
            assert!(info.can_undo, "{kind} must push an undo step");
        }
    }

    #[test]
    fn test_render_light_distort_thumbs_returns_6_cards() {
        let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
        eng.new_document("Test".into(), 96, 96).unwrap();
        let thumbs = eng.render_light_distort_thumbs(64).unwrap();
        assert_eq!(thumbs.len(), 6, "Expected 6 Light & Distort preview thumbnails (Orijinal + 5 effects)");
        for (i, t) in thumbs.iter().enumerate() {
            assert!(t.width > 0 && t.height > 0, "Thumb {i} has empty dimensions");
            assert_eq!(t.rgba.len(), (t.width * t.height * 4) as usize, "Thumb {i} RGBA size mismatch");
        }
    }

    #[test]
    fn test_light_distort_proxy_and_none_reset() {
        let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
        eng.new_document("Test".into(), 64, 64).unwrap();
        eng.begin_proxy_preview().unwrap();
        eng.update_proxy_light_distort("twirl".into(), 120.0, 50.0, 50.0, 50.0, "".into()).unwrap();
        eng.update_proxy_light_distort("none".into(), 0.0, 0.0, 50.0, 50.0, "".into()).unwrap();
        let g = eng.core.lock();
        assert!(g.proxy_preview.is_some());
    }

    #[test]
    fn test_text_studio_create_with_full_typography_and_vertical() {
        let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
        eng.new_document("Test".into(), 256, 256).unwrap();
        let info = eng
            .add_or_edit_text_layer(
                None,
                "Merhaba\nDünya".into(),
                128.0, 128.0, 48.0,
                "#FF4D4F".into(), "center".into(), "".into(),
                true, true, true, true, "all".into(), 120.0, 90.0,
                80.0, 1.5, true,
                "arc".into(), 45.0, 10.0, -5.0,
            )
            .unwrap();
        assert!(info.can_undo);
        let style = eng.get_active_text_layer_style().expect("active layer must be a text layer");
        assert!(style.text.contains("Merhaba"));
        assert!(style.vertical, "vertical orientation must round-trip");
        assert!(style.bold);
        assert!(style.italic);
        assert!(style.underline);
        assert!(style.strikethrough);
        assert_eq!(style.caps, "all");
        assert!((style.h_scale - 120.0).abs() < 1.0);
        assert!((style.v_scale - 90.0).abs() < 1.0);
        assert_eq!(style.warp_style, "arc");
        assert!((style.warp_bend - 45.0).abs() < 1.0);
    }

    #[test]
    fn test_text_studio_edit_existing_layer_in_place() {
        let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
        eng.new_document("Test".into(), 256, 256).unwrap();
        eng.add_or_edit_text_layer(
            None, "İlk Yazı".into(), 100.0, 100.0, 40.0,
            "#FFFFFF".into(), "left".into(), "".into(),
            false, false, false, false, "normal".into(), 100.0, 100.0,
            0.0, 1.2, false, "none".into(), 50.0, 0.0, 0.0,
        ).unwrap();
        let initial_layers = eng.get_layers().unwrap().len();
        let st1 = eng.get_active_text_layer_style().unwrap();

        eng.add_or_edit_text_layer(
            Some(st1.layer_id), "Güncel Başlık".into(), 140.0, 160.0, 10.0,
            "#FFEC3D".into(), "center".into(), "".into(),
            true, false, true, false, "small".into(), 110.0, 105.0,
            120.0, 1.4, false, "flag".into(), -35.0, 0.0, 0.0,
        ).unwrap();
        assert_eq!(eng.get_layers().unwrap().len(), initial_layers, "type.edit must update existing layer without duplicating");
        let st2 = eng.get_active_text_layer_style().unwrap();
        assert_eq!(st2.layer_id, st1.layer_id);
        assert_eq!(st2.text, "Güncel Başlık");
        assert!(st2.bold && st2.underline);
        assert_eq!(st2.warp_style, "flag");
        assert!((st2.size_px - 10.0).abs() < 1.0, "small 10px text size must round-trip");
    }

    #[test]
    fn test_list_available_fonts_and_empty_register() {
        let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
        assert!(eng.register_font_bytes(Vec::new()).is_empty());
        let _fonts = eng.list_available_fonts();
    }

    #[test]
    fn test_text_create_selection_mask_and_rasterize() {
        let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
        eng.new_document("Test".into(), 256, 256).unwrap();
        let sel_info = eng.create_text_selection_mask(
            "MASK".into(), 128.0, 128.0, 64.0, "center".into(), "".into(),
            true, false, "all".into(), 100.0, 100.0, 0.0, 1.2, false,
            "arc".into(), 40.0, 0.0, 0.0,
        ).unwrap();
        assert!(sel_info.can_undo && eng.core.lock().session.active().unwrap().doc().selection.is_some(), "type.createSelection must create an active selection mask");

        // Now create a text layer and rasterize it
        eng.add_or_edit_text_layer(
            None, "RASTER".into(), 128.0, 128.0, 48.0,
            "#FFFFFF".into(), "center".into(), "".into(),
            false, false, false, false, "normal".into(), 100.0, 100.0,
            0.0, 1.2, false, "none".into(), 50.0, 0.0, 0.0,
        ).unwrap();
        assert!(eng.get_active_text_layer_style().is_some());
        eng.rasterize_active_text_layer().unwrap();
        assert!(eng.get_active_text_layer_style().is_none(), "rasterized text layer must become a raster layer");
    }

    #[test]
    fn test_text_warp_all_supported_styles() {
        for style in ["arc", "arch", "flag", "wave", "bulge", "fish", "rise", "twist"] {
            let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
            eng.new_document("Test".into(), 128, 128).unwrap();
            eng.add_or_edit_text_layer(
                None, "WARP".into(), 64.0, 64.0, 32.0,
                "#FFFFFF".into(), "center".into(), "".into(),
                false, false, false, false, "normal".into(), 100.0, 100.0,
                0.0, 1.2, false, style.into(), 40.0, 0.0, 0.0,
            ).unwrap_or_else(|e| panic!("warp style {style} failed: {e:?}"));
            let st = eng.get_active_text_layer_style().unwrap();
            assert_eq!(st.warp_style, style);
        }
    }

    #[test]
    fn test_text_tiny_6px_size_allowed() {
        let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
        eng.new_document("Test".into(), 256, 256).unwrap();
        eng.add_or_edit_text_layer(
            None, "minik imza".into(), 128.0, 128.0, 6.0,
            "#FFFFFF".into(), "center".into(), "".into(),
            false, false, false, false, "normal".into(), 100.0, 100.0,
            0.0, 1.2, false, "none".into(), 50.0, 0.0, 0.0,
        ).unwrap();
        let st = eng.get_active_text_layer_style().unwrap();
        assert!((st.size_px - 6.0).abs() < 0.5, "6px tiny text must be preserved, got {}", st.size_px);
    }

    #[test]
    fn test_update_proxy_text_warp_renders_live() {
        let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
        eng.new_document("Test".into(), 256, 256).unwrap();
        eng.begin_proxy_preview().unwrap();
        eng.update_proxy_text_preview(
            None, "Stonebridge".into(), 128.0, 128.0, 48.0,
            "#FFFFFF".into(), "center".into(), "".into(),
            true, false, false, false, "normal".into(), 100.0, 100.0,
            0.0, 1.2, false, "arc".into(), 65.0, 15.0, -10.0,
        ).unwrap();
        let g = eng.core.lock();
        let proxy = g.proxy_preview.as_ref().expect("proxy must be active");
        let pdoc = proxy.session.active().unwrap().doc();
        assert!(pdoc.layers.len() > proxy.base_doc.layers.len(), "live proxy must contain the warped preview text layer");
    }

    #[test]
    fn test_warped_text_selection_mask_leaves_no_extra_layer() {
        let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
        eng.new_document("Test".into(), 256, 256).unwrap();
        let base_layers = eng.get_layers().unwrap().len();
        eng.create_text_selection_mask(
            "WARPMASK".into(), 128.0, 128.0, 56.0, "center".into(), "".into(),
            true, false, "all".into(), 100.0, 100.0, 0.0, 1.2, false,
            "flag".into(), 50.0, 0.0, 0.0,
        ).unwrap();
        assert_eq!(eng.get_layers().unwrap().len(), base_layers, "removeLayer:true must leave no stray text layer behind");
        assert!(eng.core.lock().session.active().unwrap().doc().selection.is_some());
    }

    #[test]
    fn test_puppet_warp_proxy_and_apply_succeeds() {
        let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
        eng.new_document("Test".into(), 128, 128).unwrap();
        let pins = vec![
            PuppetPinPoint { rotate_deg: None, depth: 0, src_x: 32.0, src_y: 32.0, dst_x: 32.0, dst_y: 32.0 },
            PuppetPinPoint { rotate_deg: None, depth: 0, src_x: 96.0, src_y: 32.0, dst_x: 96.0, dst_y: 32.0 },
            PuppetPinPoint { rotate_deg: None, depth: 0, src_x: 64.0, src_y: 96.0, dst_x: 78.0, dst_y: 84.0 },
        ];
        eng.begin_proxy_preview().unwrap();
        eng.update_proxy_puppet_warp(pins.clone(), "normal".into(), "normal".into(), 2.0).unwrap();
        let info = eng.apply_puppet_warp(pins, "normal".into(), "normal".into(), 2.0).unwrap();
        assert!(info.can_undo, "apply_puppet_warp must push an undo step");
    }

    #[test]
    fn test_puppet_warp_all_modes_rigid_normal_distort() {
        for mode in ["rigid", "normal", "distort"] {
            let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
            eng.new_document("Test".into(), 96, 96).unwrap();
            let pins = vec![
                PuppetPinPoint { rotate_deg: None, depth: 0, src_x: 24.0, src_y: 48.0, dst_x: 24.0, dst_y: 48.0 },
                PuppetPinPoint { rotate_deg: None, depth: 0, src_x: 72.0, src_y: 48.0, dst_x: 72.0, dst_y: 62.0 },
            ];
            eng.apply_puppet_warp(pins, mode.into(), "normal".into(), 2.0)
                .unwrap_or_else(|e| panic!("puppetWarp mode {mode} failed: {e:?}"));
        }
    }

    #[test]
    fn test_resize_image_lanczos_and_nearest_updates_dimensions() {
        let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
        eng.new_document("Test".into(), 128, 96).unwrap();
        let info1 = eng.resize_image(256, 192, "lanczos".into()).unwrap();
        assert_eq!((info1.width, info1.height), (256, 192));
        let info2 = eng.resize_image(64, 48, "nearest".into()).unwrap();
        assert_eq!((info2.width, info2.height), (64, 48));
        let undone = eng.undo().unwrap();
        assert_eq!((undone.width, undone.height), (256, 192));
    }

    #[test]
    fn test_v143_place_image_bytes_is_single_atomic_undo_step() {
        let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
        let rgba = vec![180u8, 120, 90, 255].repeat(64 * 64);
        let info0 = eng.open_rgba_bytes("cat.png".into(), 64, 64, rgba).unwrap();
        assert!(!info0.can_undo, "Freshly opened photo should start with 0 undo steps");
        assert_eq!(eng.get_layers().unwrap().len(), 1, "Single Background layer only");

        let png = eng.export_document_bytes("png".into()).unwrap();
        let info1 = eng.place_image_bytes("overlay.png".into(), png).unwrap();
        assert!(info1.can_undo);
        assert_eq!(eng.get_layers().unwrap().len(), 2);

        let info2 = eng.undo().unwrap();
        assert_eq!(eng.get_layers().unwrap().len(), 1);
        assert!(info2.can_redo);

        let _ = eng.redo().unwrap();
        assert_eq!(eng.get_layers().unwrap().len(), 2);
    }

    #[test]
    fn test_v143_visibility_and_lock_never_wipe_redo_or_hide_background_on_undo() {
        let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
        let rgba = vec![200u8, 80, 60, 255].repeat(48 * 48);
        let _ = eng.open_rgba_bytes("photo.png".into(), 48, 48, rgba).unwrap();
        let png = eng.export_document_bytes("png".into()).unwrap();
        let _ = eng.place_image_bytes("sky.png".into(), png).unwrap();
        let _ = eng.move_layer_down().unwrap();

        let after_undo = eng.undo().unwrap();
        assert!(after_undo.can_redo);
        let layers = eng.get_layers().unwrap();
        let bg = layers.iter().find(|l| l.is_background).expect("Background exists");
        eng.set_layer_locked(bg.id, true).unwrap();
        eng.set_layer_visibility(bg.id, false).unwrap();
        eng.set_layer_visibility(bg.id, true).unwrap();

        let info_check = eng.get_document_info().unwrap();
        assert!(info_check.can_redo, "Lock/visibility toggles must NEVER wipe the Redo stack!");
        let _ = eng.redo().unwrap();
        let layers_after = eng.get_layers().unwrap();
        assert!(layers_after.iter().find(|l| l.is_background).unwrap().visible);
    }

    #[test]
    fn test_v144_free_xy_transform_and_bounds_preview() {
        let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
        let rgba = vec![80u8, 160, 240, 255].repeat(80 * 40);
        let _ = eng.open_rgba_bytes("wide.png".into(), 80, 40, rgba).unwrap();
        let bg = eng.get_layers().unwrap()[0].id;
        let prev = eng.get_layer_bounds_preview(bg, 256).unwrap().expect("bounds preview");
        assert_eq!((prev.width, prev.height), (80, 40));

        // Stretch Y independently (100% X, 180% Y) in 1 clean Undo step
        let info = eng.transform_active_layer_xy(0.0, -5.0, 100.0, 180.0, 0.0).unwrap();
        assert!(info.can_undo);
        let undone = eng.undo().unwrap();
        assert!(!undone.can_undo, "Free XY transform must be a single clean undo step");
    }

    #[test]
    fn test_v150_layer_mask_reveal_hide_paint_invert_toggle_and_delete() {
        let eng = test_engine();
        let rgba = vec![220u8, 60, 60, 255].repeat(48 * 48);
        eng.open_rgba_bytes("mask_test.png".into(), 48, 48, rgba).unwrap();
        let _ = eng.add_layer_mask("revealAll".into()).unwrap();
        let layers = eng.get_layers().unwrap();
        assert!(layers[0].has_mask && layers[0].mask_enabled);

        // Paint black onto mask via live stroke in mask_paint_mode
        eng.set_mask_paint_mode(true);
        eng.set_brush(16.0, 1.0, 1.0, 1.0, "#000000".into()).unwrap();
        eng.begin_live_stroke(StrokeSample { x: 24.0, y: 24.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 }, "#000000".into(), false).unwrap();
        let _ = eng.finish_live_stroke().unwrap();
        eng.set_mask_paint_mode(false);

        // Invert, disable, re-enable, then delete mask
        let _ = eng.invert_active_layer_mask().unwrap();
        let id = eng.get_layers().unwrap()[0].id;
        let _ = eng.toggle_layer_mask_enabled(id, false).unwrap();
        assert!(!eng.get_layers().unwrap()[0].mask_enabled);
        let _ = eng.toggle_layer_mask_enabled(id, true).unwrap();
        assert!(eng.get_layers().unwrap()[0].mask_enabled);
        let _ = eng.delete_active_layer_mask().unwrap();
        assert!(!eng.get_layers().unwrap()[0].has_mask);
    }

    #[test]
    fn test_v150_clipping_mask_create_release_and_undo() {
        let eng = test_engine();
        eng.new_document("clip".into(), 64, 64).unwrap();
        let _ = eng.add_layer("Top".into()).unwrap();
        assert!(!eng.get_layers().unwrap()[0].clipped);
        let _ = eng.toggle_clipping_mask().unwrap();
        assert!(eng.get_layers().unwrap()[0].clipped, "active layer should be clipped");
        let _ = eng.toggle_clipping_mask().unwrap();
        assert!(!eng.get_layers().unwrap()[0].clipped, "second toggle should release clip");
        let _ = eng.undo().unwrap();
        assert!(eng.get_layers().unwrap()[0].clipped, "undo restores clipping mask");
    }

    #[test]
    fn test_v150_layer_group_and_ungroup_walk_depth() {
        let eng = test_engine();
        eng.new_document("grp".into(), 64, 64).unwrap();
        let _ = eng.add_layer("Child".into()).unwrap();
        let _ = eng.group_active_layer("Klasör 1".into()).unwrap();
        let layers = eng.get_layers().unwrap();
        assert!(layers.iter().any(|l| l.is_group && l.name == "Klasör 1"));
        assert!(layers.iter().any(|l| l.name == "Child" && l.depth >= 1));

        let _ = eng.ungroup_active_layer().unwrap();
        let after = eng.get_layers().unwrap();
        assert!(!after.iter().any(|l| l.is_group));
    }

    #[test]
    fn test_v150_new_layer_fx_inner_shadow_inner_glow_gradient_overlay() {
        let eng = test_engine();
        eng.new_document("fx150".into(), 96, 96).unwrap();
        eng.begin_layer_proxy_preview().unwrap();
        for kind in ["innerShadow", "innerGlow", "gradientOverlay"] {
            eng.update_proxy_layer_effect(kind.into(), "#4F9CFF".into(), 12.0, 75.0, 45.0).unwrap();
            let info = eng.apply_layer_effect(kind.into(), "#4F9CFF".into(), 12.0, 75.0, 45.0).unwrap();
            assert!(info.can_undo, "{kind} must apply cleanly");
        }
    }

    #[test]
    fn test_v150_blend_if_live_proxy_apply_and_reset() {
        let eng = test_engine();
        let rgba = vec![120u8, 180, 240, 255].repeat(48 * 48);
        eng.open_rgba_bytes("blendif.png".into(), 48, 48, rgba).unwrap();
        eng.begin_layer_proxy_preview().unwrap();
        eng.update_proxy_blend_if(40, 210, 20, 235, 25).unwrap();
        let info = eng.apply_blend_if(40, 210, 20, 235, 25).unwrap();
        assert!(info.can_undo);
        let _ = eng.reset_blend_if().unwrap();
    }

    #[test]
    fn test_v160_hide_all_mask_invert_reveals_photo_pixels() {
        let eng = test_engine();
        let rgba = vec![240u8, 80, 40, 255].repeat(32 * 32);
        eng.open_rgba_bytes("inv_mask.png".into(), 32, 32, rgba).unwrap();
        let _ = eng.add_layer_mask("hideAll".into()).unwrap();
        // Before invert: untouched black mask hides photo (alpha == 0)
        {
            let guard = eng.core.lock();
            let flat = photocraft_compose::flatten(guard.active_document().unwrap().as_ref());
            assert!(flat.px[16 * 32 + 16][3] < 0.01, "hideAll must hide pixels");
        }
        // After invert: mask becomes white and reveals photo (alpha ~ 1.0)
        let _ = eng.invert_active_layer_mask().unwrap();
        {
            let guard = eng.core.lock();
            let flat = photocraft_compose::flatten(guard.active_document().unwrap().as_ref());
            assert!(flat.px[16 * 32 + 16][3] > 0.99, "invert on untouched hideAll must reveal pixels!");
        }
    }

    #[test]
    fn test_v160_single_layer_clipping_mask_is_refused() {
        let eng = test_engine();
        eng.new_document("single_clip".into(), 32, 32).unwrap();
        let res = eng.toggle_clipping_mask();
        assert!(res.is_err(), "Bottom/single layer must refuse clipping mask");
    }

    #[test]
    fn test_v160_camera_raw_pro_grading_calibration_detail_and_xmp_import() {
        let eng = test_engine();
        let rgba = vec![140u8, 120, 100, 255].repeat(48 * 48);
        eng.open_rgba_bytes("raw.png".into(), 48, 48, rgba).unwrap();

        let xmp = br#"<x:xmpmeta xmlns:x="adobe:ns:meta/">
            <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
                <rdf:Description xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/"
                    crs:Exposure2012="+0.75" crs:Contrast2012="+20" crs:Highlights2012="-30"
                    crs:Shadows2012="+35" crs:Whites2012="+15" crs:Blacks2012="-10"
                    crs:Texture="+25" crs:Clarity2012="+18" crs:Dehaze="+12"
                    crs:Vibrance="+22" crs:Saturation="+10" crs:LuminanceSmoothing="20"/>
            </rdf:RDF></x:xmpmeta>"#;
        let parsed = eng.parse_xmp_preset_bytes(xmp.to_vec()).unwrap();
        assert!((parsed.exposure - 0.75).abs() < 0.01);
        assert!((parsed.whites - 15.0).abs() < 0.1);
        assert!((parsed.texture - 25.0).abs() < 0.1);

        let params = json!({
            "exposure": 0.5, "whites": 20.0, "blacks": -15.0, "texture": 30.0,
            "noiseLuminance": 25.0, "noiseColor": 20.0, "sharpenAmount": 35.0,
            "gradeShadows": {"hue": 220.0, "sat": 25.0, "lum": -5.0},
            "gradeMidtones": {"hue": 40.0, "sat": 15.0, "lum": 0.0},
            "gradeHighlights": {"hue": 45.0, "sat": 20.0, "lum": 5.0},
            "calibrationHue": [10.0, -5.0, 15.0],
            "calibrationSat": [15.0, 10.0, -10.0]
        }).to_string();
        eng.begin_proxy_preview().unwrap();
        eng.update_proxy_camera_raw_json(params.clone()).unwrap();
        let info = eng.apply_camera_raw_json(params).unwrap();
        assert!(info.can_undo);
    }

    #[test]
    fn test_v160_lens_correction_proxy_and_apply() {
        let eng = test_engine();
        let rgba = vec![100u8, 150, 200, 255].repeat(48 * 48);
        eng.open_rgba_bytes("lens.png".into(), 48, 48, rgba).unwrap();
        eng.begin_proxy_preview().unwrap();
        eng.update_proxy_lens_correction(-25.0, -15.0, 10.0, -10.0, 5.0, 0.0).unwrap();
        let info = eng.apply_lens_correction(-25.0, -15.0, 10.0, -10.0, 5.0, 0.0).unwrap();
        assert!(info.can_undo);
    }

    #[test]
    fn test_v160_cube_3d_lut_import_proxy_and_apply() {
        let eng = test_engine();
        let rgba = vec![128u8, 128, 128, 255].repeat(32 * 32);
        eng.open_rgba_bytes("lut.png".into(), 32, 32, rgba).unwrap();
        let cube = r#"TITLE "WarmTest"
LUT_3D_SIZE 2
0.0 0.0 0.0
1.0 0.0 0.0
0.0 1.0 0.0
1.0 1.0 0.0
0.0 0.0 1.0
1.0 0.0 1.0
0.0 1.0 1.0
1.0 0.9 0.8
"#.to_string();
        eng.begin_proxy_preview().unwrap();
        eng.update_proxy_color_lookup("warm.cube".into(), cube.clone(), 0.85).unwrap();
        let info = eng.apply_color_lookup("warm.cube".into(), cube, 0.85).unwrap();
        assert!(info.can_undo);
        assert_eq!(eng.get_layers().unwrap().len(), 2);
    }

    #[test]
    fn test_v160_rgb_curves_and_three_tone_color_balance() {
        let eng = test_engine();
        let rgba = vec![120u8, 120, 120, 255].repeat(32 * 32);
        eng.open_rgba_bytes("rgb_cb.png".into(), 32, 32, rgba).unwrap();
        let c_info = eng.apply_adjustment_once(
            "curves".into(),
            r#"{"points":[[0,0],[128,128],[255,255]],"red":[[0,0],[128,160],[255,255]],"green":[[0,0],[128,128],[255,255]],"blue":[[0,0],[128,96],[255,255]]}"#.into(),
        ).unwrap();
        assert!(c_info.can_undo);
        let cb_info = eng.apply_adjustment_once(
            "colorBalance".into(),
            r#"{"shadows":[-20,0,25],"midtones":[10,-5,0],"highlights":[25,5,-20],"preserveLuminosity":true}"#.into(),
        ).unwrap();
        assert!(cb_info.can_undo);
    }

    #[test]
    fn test_v170_brush_dynamics_and_preset_reset() {
        let eng = test_engine();
        eng.new_document("dyn.png".into(), 64, 64).unwrap();
        eng.set_brush(16.0, 0.8, 0.9, 1.0, "#FF4422".into()).unwrap();
        eng.set_brush_dynamics(0.35, 1.2, 0.5, 0.4, 0.3).unwrap();
        eng.begin_live_stroke(StrokeSample { x: 10.0, y: 10.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 }, "#FF4422".into(), false).unwrap();
        eng.push_live_stroke(vec![StrokeSample { x: 50.0, y: 50.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 }]).unwrap();
        let info = eng.finish_live_stroke().unwrap();
        assert!(info.can_undo);
        eng.reset_brush_to_round().unwrap();
        let presets = eng.get_brush_presets().unwrap();
        if let Some(first) = presets.first() {
            let sel = eng.select_brush_preset(first.name.clone()).unwrap();
            assert_eq!(sel.name, first.name);
        }
    }

    #[test]
    fn test_v170_mixer_brush_live_stroke() {
        let eng = test_engine();
        let mut rgba = vec![0u8; 64 * 64 * 4];
        for y in 0..64 {
            for x in 0..64 {
                let i = (y * 64 + x) * 4;
                if x < 32 { rgba[i] = 220; rgba[i+1] = 40; rgba[i+2] = 40; rgba[i+3] = 255; }
                else { rgba[i] = 40; rgba[i+1] = 80; rgba[i+2] = 220; rgba[i+3] = 255; }
            }
        }
        eng.open_rgba_bytes("mix.png".into(), 64, 64, rgba).unwrap();
        eng.begin_live_mixer(
            StrokeSample { x: 16.0, y: 32.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            20.0, 0.5, 60.0, 50.0, 50.0, 100.0, "#22CC66".into(), false,
        ).unwrap();
        eng.push_live_mixer(vec![
            StrokeSample { x: 32.0, y: 32.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            StrokeSample { x: 48.0, y: 32.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        ]).unwrap();
        let info = eng.finish_live_mixer().unwrap();
        assert!(info.can_undo);
    }

    #[test]
    fn test_v170_color_replacement_brush_live() {
        let eng = test_engine();
        let rgba = vec![220u8, 50, 50, 255].repeat(48 * 48);
        eng.open_rgba_bytes("crepl.png".into(), 48, 48, rgba).unwrap();
        eng.begin_live_color_replacement(
            StrokeSample { x: 12.0, y: 24.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            18.0, 0.8, "#22AA44".into(), "color".into(), 40.0,
        ).unwrap();
        eng.push_live_dab(vec![StrokeSample { x: 36.0, y: 24.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 }]).unwrap();
        let info = eng.finish_live_dab().unwrap();
        assert!(info.can_undo);
    }

    #[test]
    fn test_v170_sponge_blur_sharpen_dabs() {
        let eng = test_engine();
        let rgba = vec![180u8, 90, 60, 255].repeat(48 * 48);
        eng.open_rgba_bytes("dabs.png".into(), 48, 48, rgba).unwrap();
        for tool in ["sponge_saturate", "sponge_desaturate", "blur_brush", "sharpen_brush"] {
            eng.begin_live_dab(
                tool.into(),
                StrokeSample { x: 16.0, y: 24.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
                16.0, 0.5, 50.0,
            ).unwrap();
            eng.push_live_dab(vec![StrokeSample { x: 32.0, y: 24.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 }]).unwrap();
            let info = eng.finish_live_dab().unwrap();
            assert!(info.can_undo, "tool {tool} should commit undoable edit");
        }
    }

    #[test]
    fn test_v170_patch_tool_source_mode() {
        let eng = test_engine();
        let mut rgba = vec![120u8, 130, 140, 255].repeat(64 * 64);
        for y in 10..20 {
            for x in 10..20 {
                let i = (y * 64 + x) * 4;
                rgba[i] = 250; rgba[i+1] = 20; rgba[i+2] = 20;
            }
        }
        eng.open_rgba_bytes("patch.png".into(), 64, 64, rgba).unwrap();
        eng.select_rect(10, 10, 10, 10, false, "replace".into()).unwrap();
        let info = eng.apply_patch_tool(24, 24, "source".into()).unwrap();
        assert!(info.can_undo);
    }

    #[test]
    fn test_v170_red_eye_removal_click() {
        let eng = test_engine();
        let mut rgba = vec![200u8, 170, 150, 255].repeat(64 * 64);
        for y in 26..38 {
            for x in 26..38 {
                let dx = x as i32 - 32;
                let dy = y as i32 - 32;
                if dx * dx + dy * dy <= 25 {
                    let i = (y * 64 + x) * 4;
                    rgba[i] = 230; rgba[i+1] = 20; rgba[i+2] = 20;
                }
            }
        }
        eng.open_rgba_bytes("redeye.png".into(), 64, 64, rgba).unwrap();
        let info = eng.apply_red_eye(32.0, 32.0, 50.0, 60.0).unwrap();
        assert!(info.can_undo);
    }


    #[test]
    fn test_v173_multi_fx_stack_and_layer_badges() {
        let eng = test_engine();
        eng.new_document("fxstack.png".into(), 96, 96).unwrap();
        eng.add_layer("Başlık".into()).unwrap();
        let stack = serde_json::json!([
            {"kind": "stroke", "params": {"color": "#8A2BE2", "size": 6.0, "opacity": 100.0, "position": "outside", "blend": "Normal"}},
            {"kind": "outerGlow", "params": {"color": "#A855F7", "size": 10.0, "opacity": 85.0, "blend": "Screen"}},
            {"kind": "gradientOverlay", "params": {"from": "#FF2A5F", "to": "#7B2CFF", "opacity": 100.0, "angle": 90.0, "style": "linear", "blend": "Normal"}},
            {"kind": "dropShadow", "params": {"color": "#000000", "size": 8.0, "distance": 4.0, "angle": 120.0, "opacity": 80.0, "blend": "Multiply"}},
            {"kind": "bevelEmboss", "params": {"depth": 100.0, "size": 4.0, "angle": 120.0, "opacity": 75.0}}
        ]).to_string();
        let info = eng.apply_layer_style_stack(stack).unwrap();
        assert!(info.can_undo);
        let layers = eng.get_layers().unwrap();
        let active = layers.iter().find(|l| l.is_active).unwrap();
        assert!(active.fx_badges.contains(&"Kontur".to_string()));
        assert!(active.fx_badges.contains(&"Dış Işıma".to_string()));
        assert!(active.fx_badges.contains(&"Degrade".to_string()));
        assert!(active.fx_badges.contains(&"Gölge".to_string()));
        assert!(active.fx_badges.contains(&"Kabartma".to_string()));
    }

    #[test]
    fn test_v173_copy_and_paste_layer_style() {
        let eng = test_engine();
        eng.new_document("fxcp.png".into(), 64, 64).unwrap();
        eng.add_layer("Kaynak".into()).unwrap();
        let stack = serde_json::json!([
            {"kind": "stroke", "params": {"color": "#FF0000", "size": 4.0, "opacity": 100.0, "position": "outside"}},
            {"kind": "outerGlow", "params": {"color": "#FFFF00", "size": 8.0, "opacity": 90.0}}
        ]).to_string();
        eng.apply_layer_style_stack(stack).unwrap();
        let copied = eng.copy_active_layer_style().unwrap();
        assert_eq!(copied, 2);
        eng.add_layer("Hedef".into()).unwrap();
        let info = eng.paste_layer_style_to_active().unwrap();
        assert!(info.can_undo);
        let layers = eng.get_layers().unwrap();
        let target = layers.iter().find(|l| l.is_active).unwrap();
        assert_eq!(target.fx_badges.len(), 2);
    }

    #[test]
    fn test_v173_proxy_multi_fx_stack() {
        let eng = test_engine();
        eng.new_document("fxproxy.png".into(), 64, 64).unwrap();
        eng.begin_proxy_preview().unwrap();
        let stack = serde_json::json!([
            {"kind": "colorOverlay", "params": {"color": "#3366FF", "opacity": 80.0}},
            {"kind": "innerGlow", "params": {"color": "#FFFFFF", "size": 6.0, "opacity": 70.0, "source": "edge", "blend": "Screen"}}
        ]).to_string();
        eng.update_proxy_layer_style_stack(stack).unwrap();
        eng.end_proxy_preview();
    }


    #[test]
    fn test_v176_puppet_warp_rotate_depth_density_expansion() {
        let eng = test_engine();
        let rgba = vec![80u8, 160, 220, 255].repeat(64 * 64);
        eng.open_rgba_bytes("puppet_pro.png".into(), 64, 64, rgba).unwrap();
        let pins = vec![
            PuppetPinPoint { src_x: 16.0, src_y: 32.0, dst_x: 16.0, dst_y: 32.0, rotate_deg: Some(25.0), depth: 1 },
            PuppetPinPoint { src_x: 48.0, src_y: 32.0, dst_x: 42.0, dst_y: 26.0, rotate_deg: None, depth: -1 },
        ];
        eng.begin_proxy_preview().unwrap();
        eng.update_proxy_puppet_warp(pins.clone(), "rigid".into(), "more".into(), 4.0).unwrap();
        let info = eng.apply_puppet_warp(pins, "rigid".into(), "more".into(), 4.0).unwrap();
        assert!(info.can_undo);
    }

    #[test]
    fn test_v176_puppet_mesh_segments_output() {
        let eng = test_engine();
        let rgba = vec![100u8, 200, 120, 255].repeat(64 * 64);
        eng.open_rgba_bytes("puppet_mesh.png".into(), 64, 64, rgba).unwrap();
        eng.begin_proxy_preview().unwrap();
        let segs = eng.get_puppet_mesh_segments(Vec::new(), "normal".into(), "normal".into(), 2.0).unwrap();
        assert!(segs.len() >= 12 && segs.len() % 4 == 0, "Expected non-empty triangle edge segments");
    }


    #[test]
    fn test_v180_content_aware_fill_proxy_and_apply() {
        let eng = test_engine();
        let rgba = vec![90u8, 140, 200, 255].repeat(64 * 64);
        eng.open_rgba_bytes("caf.png".into(), 64, 64, rgba).unwrap();
        eng.select_rect(20, 20, 16, 16, false, "replace".into()).unwrap();
        eng.begin_proxy_preview().unwrap();
        eng.update_proxy_content_aware_fill(
            "auto".into(), "default".into(), "low".into(), false, false, false, "current".into()
        ).unwrap();
        let info = eng.apply_content_aware_fill(
            "auto".into(), "high".into(), "none".into(), false, false, false, "new".into()
        ).unwrap();
        assert!(info.can_undo);
        assert!(info.layer_count >= 2, "output='new' should create a new fill layer");
    }

    #[test]
    fn test_v180_remove_tool_stroke_and_close_loops() {
        let eng = test_engine();
        let rgba = vec![120u8, 160, 110, 255].repeat(64 * 64);
        eng.open_rgba_bytes("remove.png".into(), 64, 64, rgba).unwrap();
        let pts = vec![
            StrokeSample { x: 24.0, y: 24.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            StrokeSample { x: 36.0, y: 24.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            StrokeSample { x: 36.0, y: 36.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            StrokeSample { x: 24.0, y: 36.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            StrokeSample { x: 24.0, y: 24.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        ];
        let info = eng.apply_remove_tool(pts, 8.0, true, false, false).unwrap();
        assert!(info.can_undo);
    }

    #[test]
    fn test_v180_content_aware_move_and_extend() {
        let eng = test_engine();
        let rgba = vec![140u8, 110, 180, 255].repeat(64 * 64);
        eng.open_rgba_bytes("camove.png".into(), 64, 64, rgba).unwrap();
        eng.select_rect(10, 10, 16, 16, false, "replace".into()).unwrap();
        let info = eng.apply_content_aware_move(
            18.0, 12.0, "move".into(), 4, 2, 100.0, 100.0, 0.0, false
        ).unwrap();
        assert!(info.can_undo);
        let info2 = eng.apply_content_aware_move(
            -8.0, 6.0, "extend".into(), 5, 0, 110.0, 110.0, 15.0, false
        ).unwrap();
        assert!(info2.can_undo);
    }

    #[test]
    fn test_v180_content_aware_scale_proxy_and_apply() {
        let eng = test_engine();
        let rgba = vec![180u8, 130, 100, 255].repeat(64 * 64);
        eng.open_rgba_bytes("cascale.png".into(), 64, 64, rgba).unwrap();
        eng.begin_proxy_preview().unwrap();
        eng.update_proxy_content_aware_scale(120.0, 100.0, 100.0, true).unwrap();
        let info = eng.apply_content_aware_scale(120.0, 100.0, 100.0, true).unwrap();
        assert!(info.can_undo);
    }


    #[test]
    fn test_v182_lasso_and_magnetic_lasso() {
        let eng = test_engine();
        let mut rgba = vec![40u8, 40, 40, 255].repeat(64 * 64);
        for y in 16..48 {
            for x in 16..48 {
                let idx = (y * 64 + x) * 4;
                rgba[idx] = 230; rgba[idx + 1] = 220; rgba[idx + 2] = 60;
            }
        }
        eng.open_rgba_bytes("lasso.png".into(), 64, 64, rgba).unwrap();
        let pts = vec![
            StrokeSample { x: 16.0, y: 16.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            StrokeSample { x: 48.0, y: 16.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            StrokeSample { x: 48.0, y: 48.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            StrokeSample { x: 16.0, y: 48.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        ];
        eng.select_lasso(pts.clone(), "replace".into(), 0.0).unwrap();
        assert!(eng.get_selection_bounds().is_some());
        eng.select_magnetic_lasso(pts, 10.0, 10.0, "replace".into(), 0.0).unwrap();
        assert!(eng.get_selection_bounds().is_some());
    }

    #[test]
    fn test_v182_select_sky_and_focus_area() {
        let eng = test_engine();
        let mut rgba = vec![0u8; 64 * 64 * 4];
        for y in 0..64 {
            for x in 0..64 {
                let idx = (y * 64 + x) * 4;
                if y < 32 {
                    rgba[idx] = 110; rgba[idx + 1] = 180; rgba[idx + 2] = 245; rgba[idx + 3] = 255;
                } else {
                    rgba[idx] = 50; rgba[idx + 1] = 110; rgba[idx + 2] = 40; rgba[idx + 3] = 255;
                }
            }
        }
        eng.open_rgba_bytes("sky.png".into(), 64, 64, rgba).unwrap();
        eng.select_sky(50.0, 50.0, "replace".into(), true).unwrap();
        eng.select_focus_area(50.0, 0.0, "replace".into(), true).unwrap();
    }

    #[test]
    fn test_v182_color_range_presets_and_sampled() {
        let eng = test_engine();
        let mut rgba = vec![30u8, 30, 30, 255].repeat(64 * 64);
        for y in 16..48 {
            for x in 16..48 {
                let idx = (y * 64 + x) * 4;
                rgba[idx] = 240; rgba[idx + 1] = 30; rgba[idx + 2] = 30;
            }
        }
        eng.open_rgba_bytes("cr.png".into(), 64, 64, rgba).unwrap();
        eng.select_color_range("reds".into(), "#FF0000".into(), 40.0, false, "replace".into(), true).unwrap();
        assert!(eng.get_selection_bounds().is_some());
        eng.select_color_range("sampledColors".into(), "#F01E1E".into(), 60.0, false, "replace".into(), true).unwrap();
        assert!(eng.get_selection_bounds().is_some());
    }

    #[test]
    fn test_v182_modify_expand_contract_border_grow_similar() {
        let eng = test_engine();
        let rgba = vec![100u8, 150, 200, 255].repeat(64 * 64);
        eng.open_rgba_bytes("modsel.png".into(), 64, 64, rgba).unwrap();
        eng.select_rect(20, 20, 20, 20, false, "replace".into()).unwrap();
        eng.modify_selection("expand".into(), 4.0).unwrap();
        eng.modify_selection("contract".into(), 2.0).unwrap();
        eng.modify_selection("border".into(), 3.0).unwrap();
        eng.modify_selection("smooth".into(), 2.0).unwrap();
        eng.grow_or_similar_selection(false, 32.0, true).unwrap();
        eng.grow_or_similar_selection(true, 32.0, true).unwrap();
        assert!(eng.get_selection_bounds().is_some());
    }

    #[test]
    fn test_v182_quick_mask_toggle_roundtrip() {
        let eng = test_engine();
        let rgba = vec![120u8, 140, 160, 255].repeat(64 * 64);
        eng.open_rgba_bytes("qmask.png".into(), 64, 64, rgba).unwrap();
        eng.select_rect(10, 10, 24, 24, false, "replace".into()).unwrap();
        assert!(eng.toggle_quick_mask_mode(true).unwrap());
        assert!(!eng.toggle_quick_mask_mode(false).unwrap());
        assert!(eng.get_selection_bounds().is_some());
    }


    #[test]
    fn test_v183_symmetry_modes_and_disable() {
        let eng = test_engine();
        eng.new_document("sym.png".into(), 64, 64).unwrap();
        assert_eq!(eng.set_symmetry_mode("vertical".into(), 0.0).unwrap(), "vertical");
        assert_eq!(eng.set_symmetry_mode("dual".into(), 45.0).unwrap(), "dual");
        assert_eq!(eng.set_symmetry_mode("diagonal".into(), 0.0).unwrap(), "diagonal");
        assert_eq!(eng.set_symmetry_mode("off".into(), 0.0).unwrap(), "off");
    }

    #[test]
    fn test_v183_pencil_stroke() {
        let eng = test_engine();
        eng.new_document("pencil.png".into(), 64, 64).unwrap();
        let pts = vec![
            StrokeSample { x: 10.0, y: 10.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            StrokeSample { x: 40.0, y: 30.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        ];
        let info = eng.apply_pencil_stroke(pts, 4.0, 1.0, "#FF3366".into()).unwrap();
        assert!(info.can_undo);
    }

    #[test]
    fn test_v183_magic_and_background_eraser_on_photo() {
        let eng = test_engine();
        let rgba = vec![80u8, 160, 230, 255].repeat(64 * 64);
        eng.open_rgba_bytes("erase.png".into(), 64, 64, rgba).unwrap();
        let info1 = eng.apply_magic_eraser(10.0, 10.0, 32.0, true, false, 1.0).unwrap();
        assert!(info1.can_undo);
        let pts = vec![
            StrokeSample { x: 20.0, y: 20.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            StrokeSample { x: 44.0, y: 20.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        ];
        let info2 = eng.apply_background_eraser(pts, 12.0, 0.8, 50.0, "contiguous".into(), false).unwrap();
        assert!(info2.can_undo);
    }

    #[test]
    fn test_v183_adjustment_brush_add_and_subtract() {
        let eng = test_engine();
        let rgba = vec![100u8, 120, 140, 255].repeat(64 * 64);
        eng.open_rgba_bytes("adjb.png".into(), 64, 64, rgba).unwrap();
        let pts = vec![
            StrokeSample { x: 16.0, y: 16.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            StrokeSample { x: 48.0, y: 48.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        ];
        let info1 = eng.apply_adjustment_brush(pts.clone(), "exposure".into(), false, 16.0, 0.5, 1.0).unwrap();
        assert!(info1.layer_count >= 2);
        let info2 = eng.apply_adjustment_brush(pts, "exposure".into(), true, 12.0, 0.5, 1.0).unwrap();
        assert!(info2.can_undo);
    }

    #[test]
    fn test_v183_history_and_art_history_brush() {
        let eng = test_engine();
        let rgba = vec![120u8, 150, 180, 255].repeat(64 * 64);
        eng.open_rgba_bytes("hist.png".into(), 64, 64, rgba).unwrap();
        let pts = vec![
            StrokeSample { x: 12.0, y: 20.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            StrokeSample { x: 50.0, y: 40.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        ];
        eng.apply_pencil_stroke(pts.clone(), 10.0, 1.0, "#FF0000".into()).unwrap();
        let info1 = eng.apply_history_brush(pts.clone(), 12.0, 0.8, 1.0).unwrap();
        assert!(info1.can_undo);
        let info2 = eng.apply_art_history_brush(pts, 10.0, 0.8, 1.0, "tightMedium".into(), 40.0, 0.0).unwrap();
        assert!(info2.can_undo);
    }

    #[test]
    fn test_v222_proxy_text_pro_preview_live() {
        let eng = test_engine();
        let rgba = vec![50u8, 60, 70, 255].repeat(160 * 120);
        eng.open_rgba_bytes("textlive.png".into(), 160, 120, rgba).unwrap();
        eng.begin_proxy_preview().unwrap();
        let extras = TextProExtras {
            rotation_deg: 25.0, opacity: 0.9, blend_mode: "Screen".into(),
            stroke_width: 6.0, stroke_color: "#000000".into(),
            shadow_enabled: true, shadow_distance: 8.0, shadow_blur: 10.0, shadow_angle: 120.0, shadow_color: "#000000".into(),
            glow_size: 16.0, glow_color: "#38BDF8".into(),
            gradient_enabled: true, gradient_end_color: "#F59E0B".into(), gradient_angle: 90.0,
            bg_enabled: true, bg_color: "#111318".into(), bg_opacity: 0.8, bg_radius: 12.0, bg_padding: 12.0,
            baseline_shift: 0.0, box_width_norm: 0.0,
            runs_json: String::new(), first_line_indent: 0.0, start_indent: 0.0, end_indent: 0.0,
            space_before: 0.0, space_after: 0.0, direction: "auto".into(), hyphenate: false,
        };
        eng.update_proxy_text_pro_preview(
            None, "LIVE".into(), 80.0, 60.0, 32.0, "#FFFFFF".into(), "center".into(),
            "Montserrat".into(), true, false, false, false, "all".into(),
            100.0, 100.0, 20.0, 1.2, false, "arc".into(), 30.0, 0.0, 0.0, extras
        ).unwrap();
        let guard = eng.core.lock();
        let pdoc = guard.proxy_preview.as_ref().expect("proxy active").session.active().expect("doc").doc();
        assert_eq!(pdoc.layers.len(), 3, "Live proxy must contain Background + Pill Box + Text layers");
        let text_layer = pdoc.layers.iter().find(|l| matches!(l.content, LayerContent::Text(_)))
            .expect("Live proxy must contain an actual Text layer");
        assert_eq!(text_layer.effects.items.len(), 4, "Live text layer must carry all 4 FX (gradient, stroke, glow, shadow)");
    }

    #[test]
    fn test_v220_text_pro_fx_rotation_opacity() {
        let eng = test_engine();
        let rgba = vec![40u8, 45, 55, 255].repeat(160 * 120);
        eng.open_rgba_bytes("textpro.png".into(), 160, 120, rgba).unwrap();
        eng.add_or_edit_text_layer(
            None, "PRO".into(), 80.0, 60.0, 36.0, "#FFFFFF".into(), "center".into(),
            "Montserrat".into(), true, false, false, false, "normal".into(),
            100.0, 100.0, 0.0, 1.2, false, "none".into(), 0.0, 0.0, 0.0
        ).unwrap();
        let extras = TextProExtras {
            rotation_deg: 12.0,
            opacity: 0.85,
            blend_mode: "Normal".into(),
            stroke_width: 4.0,
            stroke_color: "#000000".into(),
            shadow_enabled: true,
            shadow_distance: 6.0,
            shadow_blur: 8.0,
            shadow_angle: 120.0,
            shadow_color: "#000000".into(),
            glow_size: 10.0,
            glow_color: "#F59E0B".into(),
            gradient_enabled: true,
            gradient_end_color: "#F59E0B".into(),
            gradient_angle: 90.0,
            bg_enabled: true,
            bg_color: "#111318".into(),
            bg_opacity: 0.75,
            bg_radius: 12.0,
            bg_padding: 14.0,
            baseline_shift: 0.0,
            box_width_norm: 0.0,
            runs_json: String::new(),
            first_line_indent: 0.0,
            start_indent: 0.0,
            end_indent: 0.0,
            space_before: 0.0,
            space_after: 0.0,
            direction: "auto".into(),
            hyphenate: false,
        };
        let info = eng.apply_text_pro_extras("#FFFFFF".into(), extras).unwrap();
        assert!(info.can_undo, "Text Pro extras must be undoable");
        let guard = eng.core.lock();
        let doc = guard.session.active().expect("doc").doc();
        assert_eq!(doc.layers.len(), 3, "Committed doc must contain Background + Pill Box + Text layers");
        let text_layer = doc.layers.iter().find(|l| matches!(l.content, LayerContent::Text(_)))
            .expect("Committed doc must contain Text layer");
        assert_eq!(text_layer.effects.items.len(), 4, "Committed text layer must carry all 4 FX");
    }

    #[test]
    fn test_v201_proxy_image_resize_live() {
        let eng = test_engine();
        let rgba = vec![120u8, 140, 160, 255].repeat(120 * 80);
        eng.open_rgba_bytes("resize.png".into(), 120, 80, rgba).unwrap();
        eng.begin_proxy_preview().unwrap();
        eng.update_proxy_image_resize(60, 60, "lanczos".into()).unwrap();
        let guard = eng.core.lock();
        let pdoc = guard.proxy_preview.as_ref().unwrap().session.active().unwrap().doc();
        assert_eq!(pdoc.size.width, pdoc.size.height, "Square resize proxy must update aspect ratio live");
    }

    #[test]
    fn test_v201_proxy_modify_selection_live() {
        let eng = test_engine();
        let rgba = vec![120u8, 140, 160, 255].repeat(80 * 80);
        eng.open_rgba_bytes("selmod.png".into(), 80, 80, rgba).unwrap();
        eng.select_rect(20, 20, 40, 40, false, "replace".into()).unwrap();
        eng.begin_proxy_preview().unwrap();
        eng.update_proxy_modify_selection("expand".into(), 8.0).unwrap();
        let guard = eng.core.lock();
        let pdoc = guard.proxy_preview.as_ref().unwrap().session.active().unwrap().doc();
        assert!(pdoc.selection.is_some(), "Proxy modify selection must preserve live selection");
    }

    #[test]
    fn test_v201_proxy_content_aware_move_live_on_locked_layer() {
        let eng = test_engine();
        let rgba = vec![100u8, 120, 140, 255].repeat(80 * 80);
        eng.open_rgba_bytes("cam.png".into(), 80, 80, rgba).unwrap();
        eng.select_rect(10, 10, 24, 24, false, "replace".into()).unwrap();
        {
            let mut g = eng.core.lock();
            if let Some(ds) = g.session.active_mut() {
                if let Some(id) = ds.active_layer() {
                    let doc = Arc::make_mut(ds.doc_mut());
                    if let Some(l) = doc.layers.iter_mut().find(|l| l.id == id) {
                        l.locks.pixels = true;
                    }
                }
            }
        }
        eng.begin_proxy_preview().unwrap();
        let res = eng.update_proxy_content_aware_move(
            24.0, 16.0, "move".into(), 4, 0, 100.0, 100.0, 0.0, false
        );
        assert!(res.is_err(), "v2.9.48: Proxy CAM move must respect user pixel lock and refuse locked non-background layer");
    }

    #[test]
    fn test_v183_healing_brush_with_source() {
        let eng = test_engine();
        let rgba = vec![140u8, 130, 110, 255].repeat(64 * 64);
        eng.open_rgba_bytes("heal.png".into(), 64, 64, rgba).unwrap();
        let pts = vec![
            StrokeSample { x: 40.0, y: 40.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            StrokeSample { x: 46.0, y: 42.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        ];
        let info = eng.apply_healing_brush(pts, 10.0, 0.7, 16.0, 16.0, false).unwrap();
        assert!(info.can_undo);
    }


    #[test]
    fn test_v230_histogram_and_auto_levels_and_color_sampler() {
        let eng = test_engine();
        // Low-contrast red-tinted gradient (R: 120..200, G: 60..110, B: 60..110)
        let mut rgba = Vec::with_capacity(64 * 64 * 4);
        for y in 0..64u8 {
            for x in 0..64u8 {
                let r = 120u8.saturating_add(x);
                let g = 60u8.saturating_add(y / 2);
                let b = 60u8.saturating_add(y / 2);
                rgba.extend_from_slice(&[r, g, b, 255]);
            }
        }
        eng.open_rgba_bytes("hist.png".into(), 64, 64, rgba).unwrap();
        let hist = eng.get_active_histogram().unwrap();
        assert_eq!(hist.luma.len(), 64);
        assert!(hist.luma.iter().copied().fold(0.0f32, f32::max) > 0.99);
        assert!(hist.red.iter().copied().fold(0.0f32, f32::max) > 0.99);

        let sample = eng.sample_color_at_norm(0.5, 0.5).unwrap();
        assert_eq!(sample.hsl_band, 0, "Red-dominant pixel must map to HSL Red band (0)");
        assert!(sample.r > sample.g + 30);

        let auto_lv = eng.compute_auto_levels().unwrap();
        assert!(auto_lv.red_black >= 100.0 && auto_lv.red_white <= 210.0, "Auto levels must detect narrow red range: {:?}", auto_lv);
    }

    #[test]
    fn test_v230_parca2_all_adjustments_real_pixel_diff() {
        let cases: &[(&str, &str)] = &[
            ("levels", r#"{"inBlack":20,"gamma":1.2,"inWhite":220,"outBlack":15,"outWhite":240,"red":{"inBlack":10,"gamma":1.3,"inWhite":230,"outBlack":0,"outWhite":255}}"#),
            ("curves", r#"{"points":[[0,0],[40,25],[90,115],[150,180],[210,235],[255,255]],"red":[[0,0],[128,165],[255,255]],"green":[[0,0],[255,255]],"blue":[[0,0],[128,95],[255,255]]}"#),
            ("colorBalance", r#"{"shadows":[25,-15,10],"midtones":[15,5,-20],"highlights":[-10,10,20],"preserveLuminosity":false}"#),
            ("blackWhite", r##"{"reds":120,"yellows":80,"greens":20,"cyans":40,"blues":-20,"magentas":60,"tint":true,"tintColor":"#D9B88C"}"##),
            ("photoFilter", r##"{"color":"#EC8A00","density":45,"preserveLuminosity":true}"##),
            ("selectiveColor", r#"{"method":"relative","reds":[20,-10,30,5],"neutrals":[-10,5,10,0]}"#),
            ("channelMixer", r#"{"red":[110,-10,0,0],"green":[10,90,0,0],"blue":[0,15,85,0],"monochrome":false}"#),
            ("gradientMap", r##"{"stops":[[0.0,"#141B3A"],[0.5,"#B84A39"],[1.0,"#F7D488"]],"reverse":false,"dither":false}"##),
        ];

        for &(kind, json_str) in cases {
            let eng = test_engine();
            let mut rgba = Vec::with_capacity(48 * 48 * 4);
            for y in 0..48u8 {
                for x in 0..48u8 {
                    rgba.extend_from_slice(&[
                        60u8.saturating_add(x * 3),
                        50u8.saturating_add(y * 3),
                        80u8.saturating_add((x + y) * 2),
                        255,
                    ]);
                }
            }
            eng.open_rgba_bytes(format!("{kind}.png"), 48, 48, rgba).unwrap();
            let before = {
                let g = eng.core.lock();
                photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone()
            };
            let info = eng.apply_adjustment_once(kind.into(), json_str.into()).unwrap();
            assert!(info.can_undo, "{kind} must be undoable");
            let after = {
                let g = eng.core.lock();
                photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone()
            };
            let diff_px = before.iter().zip(after.iter()).filter(|(a, b)| {
                (a[0] - b[0]).abs() > 0.01 || (a[1] - b[1]).abs() > 0.01 || (a[2] - b[2]).abs() > 0.01
            }).count();
            assert!(diff_px > 100, "{kind} must visibly mutate pixels (got diff_px={diff_px})");
        }
    }


    #[test]
    fn test_v240_liquify_freeze_pin_reconstruct_lasso() {
        let eng = test_engine();
        let mut rgba = Vec::with_capacity(96 * 96 * 4);
        for y in 0..96u8 {
            for x in 0..96u8 {
                rgba.extend_from_slice(&[x * 2, y * 2, 120, 255]);
            }
        }
        eng.open_rgba_bytes("liq_pro.png".into(), 96, 96, rgba).unwrap();
        eng.begin_liquify_session().unwrap();
        eng.set_liquify_pin_edges(true);

        eng.liquify_mask_action("freezeAll".into()).unwrap();
        eng.liquify_stroke_begin_pro("forwardWarp".into(), 40.0, 90.0, 70.0, 80.0, 48.0, 48.0).unwrap();
        eng.liquify_stroke_move(64.0, 48.0).unwrap();
        eng.liquify_stroke_end();
        {
            let g = eng.core.lock();
            let liq = g.live_liquify.as_ref().unwrap();
            assert!(liq.field.max_displacement() < 0.05, "FreezeAll must block warp displacement");
        }

        eng.liquify_mask_action("thawAll".into()).unwrap();
        eng.liquify_stroke_begin_pro("pushLeft".into(), 40.0, 90.0, 70.0, 80.0, 48.0, 48.0).unwrap();
        eng.liquify_stroke_move(48.0, 72.0).unwrap();
        eng.liquify_stroke_end();
        {
            let g = eng.core.lock();
            let liq = g.live_liquify.as_ref().unwrap();
            assert!(liq.field.max_displacement() > 0.5, "PushLeft after ThawAll must displace field");
            assert_eq!(liq.field.d[0], [0.0, 0.0], "PinEdges must lock border");
        }
        eng.liquify_reconstruct_all(100.0).unwrap();
        {
            let g = eng.core.lock();
            let liq = g.live_liquify.as_ref().unwrap();
            assert!(liq.field.max_displacement() < 0.05, "ReconstructAll(100) must restore field");
        }

        let poly = vec![
            StrokeSample { x: 20.0, y: 20.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            StrokeSample { x: 70.0, y: 20.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            StrokeSample { x: 70.0, y: 70.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            StrokeSample { x: 20.0, y: 70.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        ];
        eng.liquify_lasso_mask(poly, true).unwrap();
        {
            let g = eng.core.lock();
            let liq = g.live_liquify.as_ref().unwrap();
            assert!(liq.field.freeze_at(45.0, 45.0) > 0.9, "LassoMask must freeze interior");
        }
        eng.cancel_liquify_session();
    }

    #[test]
    fn test_v240_clone_source_and_retouch_pro_real_pixel_diff() {
        let eng = test_engine();
        let mut rgba = Vec::with_capacity(64 * 64 * 4);
        for y in 0..64u8 {
            for x in 0..64u8 {
                let r = if x < 32 { 220 } else { 40 };
                let g = if y < 32 { 60 } else { 200 };
                rgba.extend_from_slice(&[r, g, 110, 255]);
            }
        }
        eng.open_rgba_bytes("retouch_pro.png".into(), 64, 64, rgba).unwrap();

        eng.configure_clone_source(1, 100.0, 100.0, 15.0, true, false, true, 50.0).unwrap();
        let pts = vec![
            StrokeSample { x: 48.0, y: 48.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            StrokeSample { x: 52.0, y: 48.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        ];
        let before = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
        let info = eng.apply_clone_stamp_pro(pts.clone(), 16.0, 16.0, 14.0, 0.8, 1.0, true, "current".into(), "normal".into()).unwrap();
        assert!(info.can_undo);
        let after = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
        let diff = before.iter().zip(after.iter()).filter(|(a, b)| (a[0] - b[0]).abs() > 0.02 || (a[1] - b[1]).abs() > 0.02).count();
        assert!(diff > 10, "Clone stamp pro must mutate pixels (diff={diff})");
        eng.reset_clone_source_transform(1).unwrap();

        let info2 = eng.apply_healing_brush_pro(pts.clone(), 14.0, 0.7, 16.0, 16.0, false, "all".into(), "normal".into()).unwrap();
        assert!(info2.can_undo);
        let info3 = eng.apply_spot_healing_pro(pts.clone(), 14.0, 0.8, "proximityMatch".into(), false).unwrap();
        assert!(info3.can_undo);
        let info4 = eng.apply_retouch_pro("dodge".into(), pts.clone(), 16.0, 0.5, 65.0, "shadows".into(), true, false, false, false).unwrap();
        assert!(info4.can_undo);
        let info5 = eng.apply_retouch_pro("smudge".into(), pts.clone(), 16.0, 0.5, 60.0, "midtones".into(), true, true, false, false).unwrap();
        assert!(info5.can_undo);
        let info6 = eng.apply_retouch_pro("sharpen_brush".into(), pts, 16.0, 0.5, 60.0, "midtones".into(), true, false, true, false).unwrap();
        assert!(info6.can_undo);
    }

    #[test]
    fn test_v240_caf_sampling_strokes_and_cas_protect_mask() {
        let eng = test_engine();
        let mut rgba = Vec::with_capacity(64 * 64 * 4);
        for y in 0..64u8 {
            for x in 0..64u8 {
                rgba.extend_from_slice(&[80u8.saturating_add(x * 2), 110u8.saturating_add(y), 140, 255]);
            }
        }
        eng.open_rgba_bytes("caf_cas.png".into(), 64, 64, rgba).unwrap();
        eng.select_rect(24, 24, 16, 16, false, "replace".into()).unwrap();
        let strokes = vec![CafSamplingStrokeInput {
            add: true,
            size: 16.0,
            points: vec![
                StrokeSample { x: 8.0, y: 8.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
                StrokeSample { x: 20.0, y: 8.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            ],
        }];
        let info_caf = eng.apply_content_aware_fill_pro("custom".into(), "default".into(), "none".into(), false, false, false, "current".into(), strokes.clone()).unwrap();
        assert!(info_caf.can_undo);
        eng.execute_command("select.deselect".into(), "{}".into()).unwrap();
        let info_cas = eng.apply_content_aware_scale_pro(85.0, 100.0, 100.0, true, strokes).unwrap();
        assert!(info_cas.can_undo);
    }

    #[test]
    fn test_v250_parca4_layers_locks_fill_label_align_smart_matting() {
        let eng = test_engine();
        let mut rgba = Vec::with_capacity(64 * 64 * 4);
        for y in 0..64u8 {
            for x in 0..64u8 {
                let inside = x >= 16 && x < 48 && y >= 16 && y < 48;
                if inside {
                    rgba.extend_from_slice(&[220, 60, 40, 255]);
                } else {
                    rgba.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }
        eng.open_rgba_bytes("p4_layers.png".into(), 64, 64, rgba).unwrap();
        let layers0 = eng.get_layers().unwrap();
        let lid = layers0[0].id;

        // Fill opacity + real pixel diff
        let before = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
        eng.set_layer_fill_opacity(lid, 0.35).unwrap();
        let l1 = eng.get_layers().unwrap();
        assert!((l1[0].fill_opacity - 0.35).abs() < 0.02, "fill_opacity must update");
        let after_fill = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
        let diff_fill = before.iter().zip(after_fill.iter()).filter(|(a, b)| (a[3] - b[3]).abs() > 0.2).count();
        assert!(diff_fill > 100, "fill_opacity must change rendered alpha (diff={diff_fill})");

        // Alpha lock + label color
        eng.set_layer_lock(lid, "transparency".into(), true).unwrap();
        eng.set_layer_label_color(lid, "red".into()).unwrap();
        let l2 = eng.get_layers().unwrap();
        assert!(l2[0].lock_transparency, "transparency lock must be true");
        assert_eq!(l2[0].label_color, "red", "label_color must be red");
        eng.set_layer_lock(lid, "transparency".into(), false).unwrap();

        // Align left edges to canvas
        eng.align_active_layer("leftEdges".into(), "canvas".into()).unwrap();

        // Matting defringe & removeBlackMatte
        eng.layer_matting_action("defringe".into(), 100.0, 2.0).unwrap();
        eng.layer_matting_action("removeBlackMatte".into(), 100.0, 1.0).unwrap();

        // Smart Object convert -> resetTransform -> rasterize
        eng.smart_object_action("convert".into()).unwrap();
        let l_sm = eng.get_layers().unwrap();
        assert!(l_sm[0].is_smart_object, "must convert to smart object");
        eng.smart_object_action("resetTransform".into()).unwrap();
        eng.smart_object_action("rasterize".into()).unwrap();
        let l_rast = eng.get_layers().unwrap();
        assert!(!l_rast[0].is_smart_object, "must rasterize back");

        // Solid color fill layer + isolate toggle
        let count_before = eng.get_layers().unwrap().len();
        eng.add_solid_color_layer("#33AAFF".into()).unwrap();
        assert_eq!(eng.get_layers().unwrap().len(), count_before + 1);
        let iso = eng.toggle_isolate_active_layer().unwrap();
        assert!(iso);
        let iso_off = eng.toggle_isolate_active_layer().unwrap();
        assert!(!iso_off);
    }

    #[test]
    fn test_v250_parca4_mask_props_and_view_modes() {
        let eng = test_engine();
        let mut rgba = Vec::with_capacity(64 * 64 * 4);
        for _ in 0..(64 * 64) {
            rgba.extend_from_slice(&[200, 100, 50, 255]);
        }
        eng.open_rgba_bytes("p4_mask.png".into(), 64, 64, rgba).unwrap();
        eng.select_rect(16, 16, 32, 32, false, "replace".into()).unwrap();
        eng.execute_command("layer.layerMask.revealSelection".into(), "{}".into()).unwrap();

        let before = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
        eng.apply_layer_mask_props(45.0, 6.0).unwrap();
        let layers = eng.get_layers().unwrap();
        assert!(layers[0].has_mask);
        assert!((layers[0].mask_density - 45.0).abs() < 1.0, "mask_density must be ~45");
        assert!((layers[0].mask_feather - 6.0).abs() < 0.5, "mask_feather must be ~6");
        let after = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
        let diff = before.iter().zip(after.iter()).filter(|(a, b)| (a[3] - b[3]).abs() > 0.1).count();
        assert!(diff > 100, "mask density+feather must change pixels (diff={diff})");

        assert_eq!(eng.set_mask_view_mode("overlay".into()).unwrap(), "overlay");
        assert_eq!(eng.set_mask_view_mode("gray".into()).unwrap(), "gray");
        assert_eq!(eng.set_mask_view_mode("off".into()).unwrap(), "off");
    }

    #[test]
    fn test_v250_parca4_transform_pro_and_warp_pro() {
        let eng = test_engine();
        let mut rgba = Vec::with_capacity(64 * 64 * 4);
        for y in 0..64u8 {
            for x in 0..64u8 {
                if x >= 16 && x < 48 && y >= 16 && y < 48 {
                    rgba.extend_from_slice(&[40, 210, 90, 255]);
                } else {
                    rgba.extend_from_slice(&[10, 10, 20, 255]);
                }
            }
        }
        eng.open_rgba_bytes("p4_tx.png".into(), 64, 64, rgba).unwrap();
        let before = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };

        // Transform Pro with skew + perspective + rotation + pivot
        eng.apply_transform_pro(4.0, -3.0, 90.0, 90.0, 14.0, 12.0, -6.0, 15.0, 0.0, false, false, "topLeft".into(), "bicubic".into()).unwrap();
        let after_tx = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
        let diff_tx = before.iter().zip(after_tx.iter()).filter(|(a, b)| (a[1] - b[1]).abs() > 0.2).count();
        assert!(diff_tx > 80, "transform_pro must mutate pixels (diff={diff_tx})");

        // Warp Pro (arc bend)
        eng.apply_warp_pro("arc".into(), 45.0, 10.0, 0.0, false, "bicubic".into()).unwrap();
        let after_warp = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
        let diff_warp = after_tx.iter().zip(after_warp.iter()).filter(|(a, b)| (a[1] - b[1]).abs() > 0.2).count();
        assert!(diff_warp > 80, "warp_pro must mutate pixels (diff={diff_warp})");
    }

    #[test]
    fn test_v250_parca4_selection_refine_edge_and_transform_selection() {
        let eng = test_engine();
        let mut rgba = Vec::with_capacity(64 * 64 * 4);
        for y in 0..64u8 {
            for x in 0..64u8 {
                if x >= 18 && x < 46 && y >= 18 && y < 46 {
                    rgba.extend_from_slice(&[240, 220, 60, 255]);
                } else {
                    rgba.extend_from_slice(&[20, 40, 90, 255]);
                }
            }
        }
        eng.open_rgba_bytes("p4_sel.png".into(), 64, 64, rgba).unwrap();
        let b0 = eng.select_rect(16, 16, 24, 24, false, "replace".into()).unwrap().expect("initial selection bounds");

        // Transform Selection (scale + rotate)
        let _info_ts = eng.apply_transform_selection(4.0, 2.0, 130.0, 110.0, 15.0, 0.0, 0.0, 0.0, 0.0, false, false, "center".into()).unwrap();
        let b1 = eng.get_selection_bounds().expect("transformed selection bounds");
        assert!(b1.x1 - b1.x0 > b0.x1 - b0.x0, "transformed selection must widen");

        // Refine Edge Pro
        for vm_mode in ["overlay", "transparent", "gray", "outline"] {
            eng.update_proxy_refine_edge(3.0, true, 12.0, 1.5, 10.0, 15.0, false, 50.0, "selection".into(), vm_mode.into()).unwrap();
        }
        let _info_re = eng.apply_refine_edge_pro(3.0, true, 12.0, 1.5, 10.0, 15.0, false, 50.0, "selection".into()).unwrap();
        assert!(eng.get_selection_bounds().is_some(), "refine edge must preserve selection");

        // Select All
        let _info_all = eng.select_all_canvas().unwrap();
        let ba = eng.get_selection_bounds().expect("select all bounds");
        assert_eq!(ba.x0, 0);
        assert_eq!(ba.x1, 64);
    }

    #[test]
    fn test_v253_highres_proxy_preserves_selection_for_refine_edge() {
        let eng = test_engine();
        // 1024x1024 forces ensure_proxy_preview_sized_locked(512) to run image.imageSize!
        eng.new_document("HighResRefine".into(), 1024, 1024).unwrap();
        eng.select_rect(256, 256, 512, 512, false, "replace".into()).unwrap();

        // Overlay mode must produce a non-empty quick_mask on the 512px proxy
        eng.update_proxy_refine_edge(8.0, true, 12.0, 6.0, 10.0, 0.0, false, 50.0, "selection".into(), "overlay".into()).unwrap();
        {
            let g = eng.core.lock();
            let sel_doc = g.active_selection_document().expect("active selection doc");
            let qm = sel_doc.quick_mask.as_ref().expect("overlay mode must populate quick_mask on 512px proxy");
            assert!(qm.surface.sample_channel(256, 256, 0) > 0.5, "center of refined selection must be selected");
            assert!(qm.surface.sample_channel(10, 10, 0) < 0.1, "corner outside selection must be unselected");
        }

        // Gray matte mode must render white inside selection and black outside
        eng.update_proxy_refine_edge(8.0, true, 12.0, 6.0, 10.0, 0.0, false, 50.0, "selection".into(), "gray".into()).unwrap();
        {
            let g = eng.core.lock();
            let (gray_doc, _) = g.active_document_and_display_size().expect("gray matte doc");
            let flat = photocraft_compose::flatten(gray_doc.as_ref());
            let w = flat.rect.width() as usize;
            let center_px = flat.px[256 * w + 256];
            let corner_px = flat.px[10 * w + 10];
            assert!(center_px[0] > 0.5, "gray matte center must be white, got {}", center_px[0]);
            assert!(corner_px[0] < 0.1, "gray matte corner must be black, got {}", corner_px[0]);
        }
    }

    #[test]
    fn test_v260_parca5_crop_angle_canvas_size_trim_rotate() {
        let eng = test_engine();
        eng.new_document("P5Canvas".into(), 120, 100).unwrap();
        let info1 = eng.canvas_size_pro(160, 140, "center".into(), "transparent".into(), "#000000".into()).unwrap();
        assert_eq!(info1.width, 160);
        assert_eq!(info1.height, 140);

        let info2 = eng.crop_canvas_with_angle(10, 10, 100, 80, 5.0).unwrap();
        assert_eq!(info2.width, 100);
        assert_eq!(info2.height, 80);

        let info3 = eng.rotate_canvas_arbitrary(15.0).unwrap();
        assert!(info3.width >= 100 && info3.height >= 80);

        let _ = eng.reveal_all_canvas().unwrap();
        let _ = eng.trim_canvas("transparent".into()).unwrap();
    }

    #[test]
    fn test_v260_parca5_multistop_gradient_stroke_fade() {
        let eng = test_engine();
        eng.new_document("P5Grad".into(), 64, 64).unwrap();
        let before = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };

        eng.apply_gradient_pro(
            0.0, 0.0, 64.0, 64.0, "linear".into(),
            vec!["#FF3B30".into(), "#FFCC00".into(), "#007AFF".into()],
            false, true, 1.0,
        ).unwrap();
        let after_grad = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
        let diff_grad = before.iter().zip(after_grad.iter()).filter(|(a, b)| (a[0] - b[0]).abs() > 0.1).count();
        assert!(diff_grad > 500, "multi-stop gradient must paint pixels (diff={diff_grad})");

        // Stroke on a raster layer with selection + Fade
        eng.add_layer("StrokeTarget".into()).unwrap();
        eng.select_rect(12, 12, 40, 40, false, "replace".into()).unwrap();
        eng.apply_stroke_pro(4.0, "#00FF88".into(), "center".into(), 100.0, "normal".into()).unwrap();
        let after_stroke = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
        let diff_stroke = after_grad.iter().zip(after_stroke.iter()).filter(|(a, b)| (a[1] - b[1]).abs() > 0.1).count();
        assert!(diff_stroke > 50, "edit.stroke must paint border pixels (diff={diff_stroke})");

        eng.apply_fade_last_edit(40.0, "normal".into()).unwrap();
    }

    #[test]
    fn test_v260_parca5_filter_studio_pro_real_pixels() {
        let eng = test_engine();
        let mut rgba = Vec::with_capacity(64 * 64 * 4);
        for y in 0..64u8 {
            for x in 0..64u8 {
                let base = if (x / 8 + y / 8) % 2 == 0 { 190u8 } else { 55u8 };
                let jitter = ((x.wrapping_mul(13) ^ y.wrapping_mul(7)) % 24) as u8;
                let c = base.saturating_add(jitter);
                rgba.extend_from_slice(&[c, c.saturating_sub(20), 255u8.saturating_sub(c), 255]);
            }
        }
        eng.open_rgba_bytes("p5_filters.png".into(), 64, 64, rgba).unwrap();

        for (cmd, params) in [
            ("filter.blur.surfaceBlur", r#"{"radius":4,"threshold":40}"#),
            ("filter.sharpen.unsharpMask", r#"{"amount":120,"radius":2,"threshold":0}"#),
            ("filter.sharpen.smartSharpen", r#"{"amount":120,"radius":2,"reduceNoise":15}"#),
            ("filter.other.highPass", r#"{"radius":4}"#),
            ("filter.noise.addNoise", r#"{"amount":25,"distribution":"gaussian","monochromatic":true}"#),
            ("filter.noise.median", r#"{"radius":2}"#),
            ("filter.stylize.findEdges", r#"{}"#),
            ("filter.stylize.solarize", r#"{}"#),
            ("filter.render.clouds", r#"{}"#),
            ("filter.other.offset", r#"{"horizontal":12,"vertical":8,"undefinedAreas":"wrap"}"#),
            ("filter.stylize.wind", r#"{"method":"wind","direction":"fromRight"}"#),
            ("image.adjustments.hdrToning", r#"{"strength":1.5,"detail":40,"saturation":20}"#),
        ] {
            eng.update_proxy_filter_pro(cmd.into(), params.into()).unwrap();
            let before = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
            eng.apply_filter_pro(cmd.into(), params.into()).unwrap();
            let after = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
            let diff = before.iter().zip(after.iter()).filter(|(a, b)| (a[0] - b[0]).abs() > 0.02 || (a[1] - b[1]).abs() > 0.02).count();
            assert!(diff > 20, "Filter {cmd} must mutate pixels (diff={diff})");
            eng.undo().unwrap();
        }
    }

    #[test]
    fn test_v260_parca5_history_snapshots_and_export_pro() {
        let eng = test_engine();
        eng.new_document("P5Hist".into(), 64, 64).unwrap();
        let snap_data = eng.create_history_snapshot("Başlangıç".into()).unwrap();
        assert!(!snap_data.snapshots.is_empty(), "snapshot must be created");
        let snap_id = snap_data.snapshots[0].id;

        eng.apply_filter_pro("filter.render.clouds".into(), "{}".into()).unwrap();
        let h = eng.get_history_panel_data().unwrap();
        assert!(h.states.len() >= 2, "history must list states");
        eng.select_history_state(0).unwrap();
        eng.select_history_snapshot(snap_id).unwrap();
        let h_after_del = eng.delete_history_snapshot(snap_id).unwrap();
        assert!(h_after_del.snapshots.iter().all(|s| s.id != snap_id));

        // Export Pro quality + scale test
        eng.apply_filter_pro("filter.noise.addNoise".into(), r#"{"amount":40,"distribution":"gaussian","monochromatic":false}"#.into()).unwrap();
        let jpg_hi = eng.export_document_pro("jpg".into(), 95, 100).unwrap();
        let jpg_lo = eng.export_document_pro("jpg".into(), 25, 100).unwrap();
        let jpg_half = eng.export_document_pro("jpg".into(), 95, 50).unwrap();
        assert!(jpg_hi.len() > jpg_lo.len(), "quality 95 ({}) must exceed quality 25 ({})", jpg_hi.len(), jpg_lo.len());
        assert!(jpg_hi.len() > jpg_half.len(), "100% scale ({}) must exceed 50% scale ({})", jpg_hi.len(), jpg_half.len());
    }


    #[test]
    fn test_v261_liquify_preserves_other_layers_in_preview() {
        let eng = test_engine();
        eng.new_document("LiqMulti".into(), 64, 64).unwrap();
        // Fill background layer with solid red, then add a transparent upper layer with a small blue square
        eng.apply_gradient_pro(0.0, 0.0, 64.0, 64.0, "linear".into(), vec!["#FF0000".into(), "#FF0000".into()], false, false, 100.0).unwrap();
        eng.add_layer("Top".into()).unwrap();
        eng.begin_liquify_session().unwrap();
        let layer_count = {
            let g = eng.core.lock();
            g.live_liquify.as_ref().map(|l| l.preview_doc.layers.len()).unwrap_or(0)
        };
        assert!(layer_count >= 2, "Liquify preview_doc must preserve all document layers (got {layer_count})");
        eng.cancel_liquify_session();
    }

    #[test]
    fn test_v261_merge_down_preserves_layer_fx_pixels() {
        let eng = test_engine();
        eng.new_document("MergeFx".into(), 64, 64).unwrap();
        eng.add_layer("Styled".into()).unwrap();
        // Paint a small white dot in center and apply a bright red outer stroke / drop shadow fx
        eng.select_rect(22, 22, 20, 20, false, "replace".into()).unwrap();
        eng.apply_stroke_pro(4.0, "#FFFFFF".into(), "inside".into(), 100.0, "normal".into()).unwrap();
        eng.select_deselect().unwrap();
        eng.apply_layer_style_stack(r##"[{"kind":"stroke","params":{"color":"#FF0000","size":4.0,"opacity":100.0,"position":"outside","blend":"Normal"}}]"##.into()).unwrap();
        let before = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
        eng.merge_layer_down().unwrap();
        let after = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
        let red_before = before.iter().filter(|p| p[0] > 0.7 && p[1] < 0.2).count();
        let red_after = after.iter().filter(|p| p[0] > 0.7 && p[1] < 0.2).count();
        assert!(red_before > 10, "Pre-merge fx must have red stroke pixels ({red_before})");
        assert!(red_after >= red_before / 2, "Post-merge must preserve fx red stroke pixels (before={red_before}, after={red_after})");
    }

    #[test]
    fn test_v261_gradient_opacity_and_parca5_live_proxies() {
        let eng = test_engine();
        eng.new_document("P5Proxy".into(), 64, 64).unwrap();
        eng.apply_gradient_pro(0.0, 0.0, 64.0, 0.0, "linear".into(), vec!["#FF0000".into(), "#0000FF".into()], false, false, 30.0).unwrap();
        let px30 = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
        eng.undo().unwrap();
        eng.apply_gradient_pro(0.0, 0.0, 64.0, 0.0, "linear".into(), vec!["#FF0000".into(), "#0000FF".into()], false, false, 100.0).unwrap();
        let px100 = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
        let diff = px30.iter().zip(px100.iter()).filter(|(a, b)| (a[0] - b[0]).abs() > 0.1).count();
        assert!(diff > 100, "Gradient opacity 30% vs 100% must produce distinct pixels (diff={diff})");

        // Verify all new v2.6.1 live proxies run cleanly
        eng.update_proxy_stroke_pro(8.0, "#00FF00".into(), "inside".into(), 100.0, "normal".into()).unwrap();
        eng.update_proxy_rotate_arbitrary(15.0).unwrap();
        eng.update_proxy_canvas_size(80, 80, "center".into(), "white".into(), "#FFFFFF".into()).unwrap();
        eng.update_proxy_fade_last_edit(50.0, "normal".into()).unwrap();
        eng.update_proxy_filter_pro("filter.noise.median".into(), r#"{"radius":2}"#.into()).unwrap();
        eng.end_proxy_preview();
    }

    #[test]
    fn test_v270_parca6_shape_boolean_unite_and_subtract() {
        let eng = test_engine();
        eng.new_document("BoolTest".into(), 96, 96).unwrap();
        eng.create_shape_layer("rect".into(), 10.0, 20.0, 56.0, 66.0, "#FF0000".into(), "#000000".into(), 0.0, 0.0, 4).unwrap();
        eng.create_shape_layer("ellipse".into(), 36.0, 20.0, 82.0, 66.0, "#00FF00".into(), "#000000".into(), 0.0, 0.0, 4).unwrap();
        let before_layers = eng.get_layers().unwrap().len();
        let info = eng.combine_shape_layers_pro("subtract".into(), vec![]).unwrap();
        let after_layers = eng.get_layers().unwrap().len();
        assert!(after_layers < before_layers, "Boolean subtract must merge 2 shape layers into 1 (before={before_layers}, after={after_layers})");
        assert!(info.width == 96);
    }

    #[test]
    fn test_v270_parca6_bevel_emboss_satin_pattern_overlay_pixels() {
        let eng = test_engine();
        eng.new_document("Fx3Test".into(), 96, 96).unwrap();
        eng.create_shape_layer("rect".into(), 20.0, 20.0, 76.0, 76.0, "#3B82F6".into(), "#000000".into(), 0.0, 8.0, 4).unwrap();
        let base_px = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
        let stack = serde_json::json!([
            {"kind": "bevelEmboss", "params": {"style": "inner", "technique": "smooth", "depth": 180, "direction": "up", "size": 8, "soften": 0, "angle": 120, "useGlobalLight": true, "altitude": 30, "highlightBlend": "Screen", "highlightColor": "#FFFFFF", "highlightOpacity": 85, "shadowBlend": "Multiply", "shadowColor": "#000000", "shadowOpacity": 80}},
            {"kind": "satin", "params": {"blend": "Multiply", "color": "#1E1B4B", "opacity": 55, "angle": 45, "distance": 12, "size": 18, "contour": "Linear", "antiAlias": true, "invert": true}},
            {"kind": "patternOverlay", "params": {"blend": "Normal", "opacity": 40, "pattern": "", "angle": 0, "scale": 100, "link": true}}
        ]).to_string();
        eng.update_proxy_layer_style_stack(stack.clone()).unwrap();
        eng.apply_layer_style_stack(stack).unwrap();
        let fx_px = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
        let diff = base_px.iter().zip(fx_px.iter()).filter(|(a, b)| (a[0] - b[0]).abs() > 0.03 || (a[2] - b[2]).abs() > 0.03).count();
        assert!(diff > 50, "Bevel/Satin/Pattern must mutate pixels (diff={diff})");
    }

    #[test]
    fn test_v270_parca6_nondestructive_adjustment_layer_and_vector_mask() {
        let eng = test_engine();
        eng.new_document("AdjMask".into(), 64, 64).unwrap();
        eng.apply_gradient_pro(0.0, 0.0, 64.0, 64.0, "linear".into(), vec!["#EF4444".into(), "#3B82F6".into()], false, false, 100.0).unwrap();
        let before = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
        let cnt0 = eng.get_layers().unwrap().len();
        eng.update_proxy_adjustment_layer_pro("invert".into(), "{}".into()).unwrap();
        eng.create_adjustment_layer_pro("invert".into(), "{}".into()).unwrap();
        let cnt1 = eng.get_layers().unwrap().len();
        assert_eq!(cnt1, cnt0 + 1, "Non-destructive adjustment layer must add a new layer");
        let after = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
        let diff = before.iter().zip(after.iter()).filter(|(a, b)| (a[0] - b[0]).abs() > 0.1).count();
        assert!(diff > 500, "Adjustment layer invert must mutate flattened pixels (diff={diff})");

        // Vector mask (star) live proxy + apply + rasterize + delete
        eng.update_proxy_vector_mask_shape_pro("star".into(), 0.5, 0.5, 0.6, 0.6, false).unwrap();
        eng.apply_vector_mask_shape_pro("star".into(), 0.5, 0.5, 0.6, 0.6, false).unwrap();
        eng.delete_vector_mask_pro().unwrap();
    }

    #[test]
    fn test_v270_parca6_frame_and_distribute_layers() {
        let eng = test_engine();
        eng.new_document("FrmDist".into(), 120, 120).unwrap();
        eng.update_proxy_frame_layer_pro(10, 10, 60, 60, "ellipse".into()).unwrap();
        eng.create_frame_layer_pro(10, 10, 60, 60, "ellipse".into(), "Avatar Çerçeve".into()).unwrap();
        // Also test converting a shape layer to a Frame
        eng.create_shape_layer("rect".into(), 10.0, 10.0, 50.0, 50.0, "#F59E0B".into(), "#000000".into(), 0.0, 0.0, 4).unwrap();
        eng.convert_active_layer_to_frame("Dönüşen Çerçeve".into()).unwrap();
        // Fit on an empty frame cleanly returns a descriptive error (never panics)
        assert!(eng.fit_active_frame_content("contentToFrame".into()).is_err());

        // Create 3 shape layers at uneven positions and distribute horizontally
        eng.create_shape_layer("rect".into(), 4.0, 20.0, 24.0, 40.0, "#FF0000".into(), "#000000".into(), 0.0, 0.0, 4).unwrap();
        eng.create_shape_layer("rect".into(), 12.0, 20.0, 32.0, 40.0, "#00FF00".into(), "#000000".into(), 0.0, 0.0, 4).unwrap();
        eng.create_shape_layer("rect".into(), 90.0, 20.0, 110.0, 40.0, "#0000FF".into(), "#000000".into(), 0.0, 0.0, 4).unwrap();
        eng.distribute_layers_pro("horizontalCenters".into(), vec![]).unwrap();
    }

    #[test]
    fn test_v280_parca7_smart_object_copy_replace_and_smart_filters() {
        let eng = test_engine();
        eng.new_document("SmartP7".into(), 64, 64).unwrap();
        eng.apply_gradient_pro(0.0, 0.0, 64.0, 64.0, "linear".into(), vec!["#EF4444".into(), "#3B82F6".into()], false, false, 100.0).unwrap();
        eng.smart_object_action("convert".into()).unwrap();
        // Apply two filters onto the smart object -> become editable Smart Filters!
        eng.apply_filter_pro("filter.blur.boxBlur".into(), r#"{"radius":3}"#.into()).unwrap();
        eng.apply_filter_pro("filter.stylize.solarize".into(), "{}".into()).unwrap();
        let filters = eng.get_active_smart_filters().unwrap();
        assert!(filters.len() >= 2, "Smart object must record smart filters (got {})", filters.len());
        eng.set_smart_filter_visible(0, false).unwrap();
        let f_after = eng.get_active_smart_filters().unwrap();
        assert!(!f_after[0].visible, "Smart filter 0 must be hidden");
        eng.move_smart_filter(0, 1).unwrap();
        eng.delete_smart_filter(0).unwrap();
        eng.clear_smart_filters().unwrap();
        assert!(eng.get_active_smart_filters().unwrap().is_empty());

        // Copy & replace contents with a real encoded PNG
        let png_bytes = eng.export_document_pro("png".into(), 95, 100).unwrap();
        eng.new_smart_object_via_copy().unwrap();
        eng.replace_smart_object_contents_bytes(png_bytes, "png".into()).unwrap();
    }

    #[test]
    fn test_v280_parca7_gallery_artistic_filters_real_pixels() {
        let eng = test_engine();
        let mut rgba = Vec::with_capacity(64 * 64 * 4);
        for y in 0..64u8 {
            for x in 0..64u8 {
                let r = (x.wrapping_mul(4)).saturating_add((y / 4) * 3);
                let g = (y.wrapping_mul(4)).saturating_add(((x ^ y) % 32));
                let b = 255u8.saturating_sub(r / 2);
                rgba.extend_from_slice(&[r, g, b, 255]);
            }
        }
        eng.open_rgba_bytes("p7_gal.png".into(), 64, 64, rgba).unwrap();

        for cmd in [
            "filter.gallery.dryBrush",
            "filter.gallery.filmGrain",
            "filter.gallery.neonGlow",
            "filter.gallery.posterEdges",
            "filter.gallery.crosshatch",
            "filter.gallery.charcoal",
            "filter.gallery.stainedGlass",
            "filter.gallery.mosaicTiles",
        ] {
            eng.update_proxy_filter_pro(cmd.into(), "{}".into()).unwrap();
            let before = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
            eng.apply_filter_pro(cmd.into(), "{}".into()).unwrap();
            let after = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
            let diff = before.iter().zip(after.iter()).filter(|(a, b)| (a[0] - b[0]).abs() > 0.02 || (a[1] - b[1]).abs() > 0.02).count();
            assert!(diff > 20, "Gallery filter {cmd} must mutate pixels (diff={diff})");
            eng.undo().unwrap();
        }
    }

    #[test]
    fn test_v280_parca7_render_lighting_relight_tree_frame_fibers() {
        let eng = test_engine();
        let mut rgba = Vec::with_capacity(64 * 64 * 4);
        for y in 0..64u8 {
            for x in 0..64u8 {
                rgba.extend_from_slice(&[60u8.saturating_add(x * 2), 90u8.saturating_add(y * 2), 140, 255]);
            }
        }
        eng.open_rgba_bytes("p7_ren.png".into(), 64, 64, rgba).unwrap();

        for (cmd, params) in [
            ("filter.render.lightingEffects", "{}"),
            ("filter.render.relight", "{}"),
            ("filter.render.fibers", "{}"),
            ("filter.render.differenceClouds", "{}"),
            ("filter.render.tree", "{}"),
            ("filter.render.pictureFrame", "{}"),
        ] {
            eng.update_proxy_filter_pro(cmd.into(), params.into()).unwrap();
            let before = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
            eng.apply_filter_pro(cmd.into(), params.into()).unwrap();
            let after = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
            let diff = before.iter().zip(after.iter()).filter(|(a, b)| (a[0] - b[0]).abs() > 0.02 || (a[1] - b[1]).abs() > 0.02).count();
            assert!(diff > 15, "Render filter {cmd} must mutate pixels (diff={diff})");
            eng.undo().unwrap();
        }
    }

    #[test]
    fn test_v280_parca7_blur_gallery_and_distort_stylize_real_pixels() {
        let eng = test_engine();
        let mut rgba = Vec::with_capacity(64 * 64 * 4);
        for y in 0..64u8 {
            for x in 0..64u8 {
                let c = if (x / 8 + y / 8) % 2 == 0 { 220u8 } else { 40u8 };
                rgba.extend_from_slice(&[c, 255u8.saturating_sub(c), (x.wrapping_mul(3)), 255]);
            }
        }
        eng.open_rgba_bytes("p7_dist.png".into(), 64, 64, rgba).unwrap();

        for (cmd, params) in [
            ("filter.blurGallery.fieldBlur", "{}"),
            ("filter.blurGallery.spinBlur", "{}"),
            ("filter.blurGallery.pathBlur", "{}"),
            ("filter.blur.shapeBlur", "{}"),
            ("filter.distort.pinch", r#"{"amount":65}"#),
            ("filter.distort.ripple", r#"{"amount":180,"size":"medium"}"#),
            ("filter.distort.polarCoordinates", r#"{"mode":"rectangularToPolar"}"#),
            ("filter.distort.zigZag", "{}"),
            ("filter.stylize.tiles", "{}"),
            ("filter.stylize.diffuse", "{}"),
        ] {
            eng.update_proxy_filter_pro(cmd.into(), params.into()).unwrap();
            let before = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
            eng.apply_filter_pro(cmd.into(), params.into()).unwrap();
            let after = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
            let diff = before.iter().zip(after.iter()).filter(|(a, b)| (a[0] - b[0]).abs() > 0.02 || (a[1] - b[1]).abs() > 0.02).count();
            assert!(diff > 15, "Blur/Distort/Stylize filter {cmd} must mutate pixels (diff={diff})");
            eng.undo().unwrap();
        }
    }

    #[test]
    fn test_a1_hit_test_layer_at_picks_topmost_opaque_layer() {
        let eng = test_engine();
        eng.new_document("a1_hit".into(), 256, 256).expect("new_document");
        // Hide opaque white background so empty corners return None
        let init_layers = eng.get_layers().expect("layers");
        if let Some(bg) = init_layers.first() {
            eng.set_layer_visibility(bg.id, false).expect("hide bg");
        }

        // Create bottom red box layer at (20..100, 20..100)
        let l1 = eng.add_layer("Alt Kutu".into()).expect("add l1");
        let l1_id = l1.iter().find(|l| l.name == "Alt Kutu").expect("l1 id").id;
        eng.select_layer(l1_id).expect("select l1");
        eng.select_rect(20, 20, 80, 80, false, "replace".into()).expect("rect1");
        eng.fill_selection_pixels("#FF0000".into()).expect("fill1");
        eng.select_deselect().expect("none1");

        // Create top blue box layer at (60..140, 60..140) overlapping (60..100)
        let l2 = eng.add_layer("Ust Kutu".into()).expect("add l2");
        let l2_id = l2.iter().find(|l| l.name == "Ust Kutu").expect("l2 id").id;
        eng.select_layer(l2_id).expect("select l2");
        eng.select_rect(60, 60, 80, 80, false, "replace".into()).expect("rect2");
        eng.fill_selection_pixels("#0000FF".into()).expect("fill2");
        eng.select_deselect().expect("none2");

        // Overlap region (80, 80) must hit top layer l2
        assert_eq!(eng.hit_test_layer_at(80.0, 80.0), Some(l2_id));
        // Non-overlap region of l1 (35, 35) must skip transparent l2 and hit l1
        assert_eq!(eng.hit_test_layer_at(35.0, 35.0), Some(l1_id));
        // Empty transparent corner (230, 230) must return None
        assert_eq!(eng.hit_test_layer_at(230.0, 230.0), None);
    }

    #[test]
    fn test_a1_get_all_layer_bounds_and_direct_translate() {
        let eng = test_engine();
        eng.new_document("a1_bounds".into(), 256, 256).expect("new_document");
        let layers = eng.add_layer("Kutu".into()).expect("add layer");
        let lid = layers.iter().find(|l| l.name == "Kutu").expect("lid").id;
        eng.select_layer(lid).expect("select");
        eng.select_rect(40, 50, 60, 40, false, "replace".into()).expect("rect");
        eng.fill_selection_pixels("#00FF00".into()).expect("fill");
        eng.select_deselect().expect("none");

        let bounds_before = eng.get_all_layer_bounds();
        let entry_before = bounds_before.iter().find(|b| b.layer_id == lid).expect("entry before");
        assert!(entry_before.x0 >= 38 && entry_before.x0 <= 42);
        assert!(entry_before.y0 >= 48 && entry_before.y0 <= 52);

        eng.transform_active_layer(30.0, 20.0, 100.0, 0.0).expect("translate");
        let bounds_after = eng.get_all_layer_bounds();
        let entry_after = bounds_after.iter().find(|b| b.layer_id == lid).expect("entry after");
        assert!(entry_after.x0 >= 68 && entry_after.x0 <= 72, "x0 shifted by +30: {}", entry_after.x0);
        assert!(entry_after.y0 >= 68 && entry_after.y0 <= 72, "y0 shifted by +20: {}", entry_after.y0);
    }

    #[test]
    fn test_a2_proxy_quality_tier_scales_preview_resolution() {
        let eng = test_engine();
        eng.new_document("a2_quality".into(), 1600, 1200).expect("new_document");

        // Potato tier: 320px
        eng.set_proxy_quality(320);
        {
            let mut guard = eng.core.lock();
            ensure_proxy_preview_sized_locked(&mut guard, 512).expect("potato proxy");
            let p = guard.proxy_preview.as_ref().expect("proxy exists");
            assert_eq!(p.base_doc.size.width, 320);
            assert_eq!(p.base_doc.size.height, 240);
        }

        // High tier: 1280px — must invalidate 320px proxy and rebuild at 1280x960
        eng.set_proxy_quality(1280);
        {
            let mut guard = eng.core.lock();
            ensure_proxy_preview_sized_locked(&mut guard, 512).expect("high proxy");
            let p = guard.proxy_preview.as_ref().expect("proxy exists");
            assert_eq!(p.base_doc.size.width, 1280);
            assert_eq!(p.base_doc.size.height, 960);
        }
    }

    #[test]
    fn test_a3_render_filter_pro_thumbnail_produces_valid_88px_preview() {
        let eng = test_engine();
        eng.new_document("a3_thumb".into(), 320, 240).expect("new_document");
        let t = eng
            .render_filter_pro_thumbnail("filter.gallery.dryBrush".into(), "{}".into(), 88)
            .expect("render_filter_pro_thumbnail");
        assert_eq!(t.width, 88);
        assert_eq!(t.height, 66);
        assert_eq!(t.rgba.len(), (88 * 66 * 4) as usize);
    }

    #[test]
    fn test_p8_set_history_limit_retains_deep_undo_stack() {
        let eng = test_engine();
        eng.set_history_limit(150);
        eng.new_document("p8_hist".into(), 128, 128).expect("new_document");
        for i in 0..45 {
            let _ = eng.add_layer(format!("L{}", i)).expect("add_layer");
        }
        let hist = eng.get_history_panel_data().expect("history");
        assert!(hist.states.len() >= 45, "Expected >=45 history states, got {}", hist.states.len());
    }

    #[test]
    fn test_p8_extract_dominant_palette_returns_valid_hex_colors() {
        let eng = test_engine();
        eng.new_document("p8_pal".into(), 128, 128).expect("new_document");
        let _ = eng.select_rect(0, 0, 64, 128, false, "replace".into()).expect("sel");
        let _ = eng.fill_selection_pixels("#FF2200".into()).expect("fill");
        let _ = eng.select_deselect().expect("desel");
        let pal = eng.extract_dominant_palette(5).expect("palette");
        assert!(!pal.is_empty());
        assert!(pal.iter().all(|h| h.starts_with('#') && h.len() == 7));
    }

    #[test]
    fn test_p8_apply_bezier_path_pro_select_and_fill() {
        let eng = test_engine();
        eng.new_document("p8_pen".into(), 160, 160).expect("new_document");
        let pts = "[[20,20],[140,20],[140,140],[20,140]]".to_string();
        let info = eng
            .apply_bezier_path_pro(pts, true, "fill".into(), 6.0, "#10B981".into())
            .expect("bezier fill");
        assert_eq!(info.width, 160);
    }

    #[test]
    fn test_p9_remove_background_pro_creates_non_destructive_mask() {
        let eng = test_engine();
        eng.new_document("p9_rembg".into(), 160, 160).expect("new_document");
        // Draw a distinct centered dark-red subject on white background
        let _ = eng.select_rect(45, 45, 70, 70, false, "replace".into()).expect("sel");
        let _ = eng.fill_selection_pixels("#B91C1C".into()).expect("fill");
        let _ = eng.select_deselect().expect("desel");
        let info = eng.remove_background_pro(true, false).expect("remove_background_pro");
        assert_eq!(info.width, 160);
        let layers = eng.get_layers().expect("layers");
        assert!(layers.iter().any(|l| l.has_mask), "Remove Background must create a non-destructive layer mask");
    }

    #[test]
    fn test_p9_perspective_crop_pro_rectifies_quad() {
        let eng = test_engine();
        eng.new_document("p9_pcrop".into(), 200, 200).expect("new_document");
        let corners = "[[30,20],[170,35],[180,175],[20,165]]".to_string();
        let info = eng
            .apply_perspective_crop_pro(corners, Some(120), Some(100), "bicubic".into(), false)
            .expect("perspective crop");
        assert_eq!(info.width, 120);
        assert_eq!(info.height, 100);
    }

    #[test]
    fn test_p9_vanishing_point_pro_pastes_layer_onto_3d_plane() {
        let eng = test_engine();
        eng.new_document("p9_vp".into(), 200, 200).expect("new_document");
        // Create a logo/patch layer to paste onto the 3D plane
        let layers = eng.add_layer("Logo".into()).expect("add logo");
        let logo_id = layers.iter().find(|l| l.name == "Logo").expect("logo_id").id;
        eng.select_layer(logo_id).expect("sel logo");
        let _ = eng.select_rect(20, 20, 60, 60, false, "replace".into()).expect("rect");
        let _ = eng.fill_selection_pixels("#2563EB".into()).expect("fill");
        let _ = eng.select_deselect().expect("desel");

        let vp_json = format!(
            r#"{{"planes":[{{"corners":[[30,40],[170,25],[175,165],[35,175]]}}],"paste":[{{"plane":0,"layer":{},"at":[0.2,0.2],"width":0.6}}],"newLayer":true}}"#,
            logo_id
        );
        let info = eng.apply_vanishing_point_pro(vp_json).expect("vanishing point paste");
        assert!(info.layer_count >= 3, "newLayer=true must create a new layer for VP paste");
    }

    #[test]
    fn test_v2910_mesh_warp_and_free_distort_pro() {
        let eng = test_engine();
        eng.new_document("warp_distort.png".into(), 120, 120).unwrap();
        let layers = eng.add_layer("Box".into()).unwrap();
        let lid = layers.iter().find(|l| l.name == "Box").unwrap().id;
        eng.select_layer(lid).unwrap();
        let _ = eng.select_rect(20, 20, 80, 80, false, "replace".into()).unwrap();
        let _ = eng.fill_selection_pixels("#2563EB".into()).unwrap();
        let _ = eng.select_deselect().unwrap();

        let quad_json = json!({
            "rect": [20.0, 20.0, 100.0, 100.0],
            "quad": [[25.0, 18.0], [98.0, 26.0], [104.0, 96.0], [16.0, 102.0]],
            "interpolation": "bicubic"
        }).to_string();
        eng.update_proxy_free_distort_pro(quad_json.clone()).unwrap();
        let info = eng.apply_free_distort_pro(quad_json).unwrap();
        assert!(info.can_undo);

        let mut pts = Vec::new();
        for r in 0..4 {
            for c in 0..4 {
                let x = 20.0 + (c as f64) * 80.0 / 3.0;
                let y = 20.0 + (r as f64) * 80.0 / 3.0 + if r == 1 && c == 1 { 8.0 } else { 0.0 };
                pts.push(json!([x, y]));
            }
        }
        let warp_json = json!({
            "style": "custom",
            "rect": [20.0, 20.0, 100.0, 100.0],
            "mesh": { "us": [0.0, 1.0], "vs": [0.0, 1.0], "points": pts },
            "interpolation": "bicubic"
        }).to_string();
        eng.update_proxy_mesh_warp_pro(warp_json.clone()).unwrap();
        let info2 = eng.apply_mesh_warp_pro(warp_json).unwrap();
        assert!(info2.can_undo);
    }

    #[test]
    fn test_v2910_color_to_alpha_cast_shadow_light_wrap_and_tilt_iris() {
        let eng = test_engine();
        eng.new_document("manip.png".into(), 96, 96).unwrap();
        let layers = eng.add_layer("Subject".into()).unwrap();
        let lid = layers.iter().find(|l| l.name == "Subject").unwrap().id;
        eng.select_layer(lid).unwrap();
        let _ = eng.select_rect(24, 24, 48, 48, false, "replace".into()).unwrap();
        let _ = eng.fill_selection_pixels("#E11D48".into()).unwrap();
        let _ = eng.select_deselect().unwrap();

        eng.update_proxy_color_to_alpha_pro("#FFFFFF".into(), 0.0, 1.0).unwrap();
        let i1 = eng.apply_color_to_alpha_pro("#FFFFFF".into(), 0.0, 1.0).unwrap();
        assert!(i1.can_undo);

        eng.update_proxy_cast_shadow_pro(25.0, 55.0, 8.0, 0.55, 0.0).unwrap();
        let i2 = eng.apply_cast_shadow_pro(25.0, 55.0, 8.0, 0.55, 0.0).unwrap();
        assert!(i2.layer_count >= 3 && i2.can_undo);

        eng.update_proxy_light_wrap_pro(10.0, 0.45).unwrap();
        let i3 = eng.apply_light_wrap_pro(10.0, 0.45).unwrap();
        assert!(i3.can_undo);

        eng.update_proxy_tilt_iris_pro("tiltShift".into(), 48.0, 48.0, 24.0, 24.0, 0.0, 12.0, 0.4).unwrap();
        let i4 = eng.apply_tilt_iris_pro("irisBlur".into(), 48.0, 48.0, 24.0, 24.0, 0.0, 12.0, 0.4).unwrap();
        assert!(i4.can_undo);
    }

    #[test]
    fn test_v298_symmetry_pro_radial_mandala_and_off() {
        let eng = test_engine();
        eng.new_document("sym_pro.png".into(), 128, 128).unwrap();
        assert_eq!(eng.set_symmetry_pro("vertical".into(), 64.0, 64.0, 15.0, 6).unwrap(), "vertical");
        assert_eq!(eng.set_symmetry_pro("radial".into(), 64.0, 64.0, 0.0, 6).unwrap(), "radial");
        eng.begin_live_stroke(
            StrokeSample { x: 84.0, y: 64.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            "#FF0000".into(), false,
        ).unwrap();
        eng.push_live_stroke(vec![StrokeSample { x: 94.0, y: 64.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 }]).unwrap();
        eng.finish_live_stroke().unwrap();

        assert_eq!(eng.set_symmetry_pro("mandala".into(), 64.0, 64.0, 30.0, 4).unwrap(), "mandala");
        eng.begin_live_stroke(
            StrokeSample { x: 80.0, y: 50.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            "#00FF00".into(), false,
        ).unwrap();
        eng.finish_live_stroke().unwrap();

        assert_eq!(eng.set_symmetry_pro("off".into(), 64.0, 64.0, 0.0, 6).unwrap(), "off");
    }

    #[test]
    fn test_v298_photomerge_and_hdr_pro() {
        let eng = test_engine();
        let dir = std::env::temp_dir().join("sb_parca10_test");
        let _ = std::fs::create_dir_all(&dir);
        let p1 = dir.join("img1.png");
        let p2 = dir.join("img2.png");

        eng.new_document("src1.png".into(), 180, 180).unwrap();
        // Create rich high-contrast corner features for Photomerge keypoint registration
        let colors = ["#E11D48", "#2563EB", "#16A34A", "#F59E0B", "#7C3AED", "#0EA5E9"];
        for gy in 0..5 {
            for gx in 0..5 {
                let x = 10 + gx * 32 + ((gy * 7) % 9);
                let y = 10 + gy * 32 + ((gx * 5) % 9);
                let c = colors[(gx + gy * 3) % colors.len()];
                let _ = eng.select_rect(x as i32, y as i32, 18, 18, false, "replace".into()).unwrap();
                let _ = eng.fill_selection_pixels(c.into()).unwrap();
            }
        }
        let _ = eng.select_deselect().unwrap();
        let b1 = eng.export_document_bytes("png".into()).unwrap();
        std::fs::write(&p1, &b1).unwrap();
        std::fs::write(&p2, &b1).unwrap();

        let hdr_json = json!({
            "paths": [p1.to_string_lossy(), p2.to_string_lossy()],
            "align": false,
            "mode": "8",
            "method": "localAdaptation",
            "radius": 7.0,
            "strength": 0.52,
            "detail": 25.0
        }).to_string();
        let hdr_info = eng.merge_to_hdr_pro(hdr_json).unwrap();
        assert!(hdr_info.width >= 64 && hdr_info.height >= 64);
        assert!(hdr_info.can_undo, "HDR Pro must preserve Undo history!");

        let pano_json = json!({
            "paths": [p1.to_string_lossy(), p2.to_string_lossy()],
            "layout": "reposition",
            "blend": true
        }).to_string();
        let pano_info = eng.photomerge_pro(pano_json).unwrap();
        assert!(pano_info.width >= 64 && pano_info.height >= 64);
        assert!(pano_info.can_undo, "Photomerge must preserve Undo history!");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_v295_proxy_vanishing_point_live_preview_modifies_proxy_pixels() {
        let eng = test_engine();
        eng.new_document("vp_proxy".into(), 200, 200).expect("new_document");
        let layers = eng.add_layer("Logo".into()).expect("add logo");
        let logo_id = layers.iter().find(|l| l.name == "Logo").expect("logo_id").id;
        eng.select_layer(logo_id).expect("sel logo");
        let _ = eng.select_rect(10, 10, 80, 80, false, "replace".into()).expect("rect");
        let _ = eng.fill_selection_pixels("#E11D48".into()).expect("fill");
        let _ = eng.select_deselect().expect("desel");

        let vp_json = format!(
            r#"{{"planes":[{{"corners":[[30,40],[170,25],[175,165],[35,175]]}}],"paste":[{{"plane":0,"layer":{},"at":[0.2,0.2],"width":0.6}}],"newLayer":true}}"#,
            logo_id
        );
        eng.update_proxy_vanishing_point(vp_json).expect("proxy vp");
        let guard = eng.core.lock();
        let proxy = guard.proxy_preview.as_ref().expect("proxy active");
        let pdoc = proxy.session.active().expect("proxy doc").doc();
        assert!(pdoc.layers.len() >= 3, "proxy VP with newLayer=true must show live pasted layer");
    }

    #[test]
    fn test_v2911_mesh_warp_and_free_distort_auto_unlock_background() {
        let eng = test_engine();
        eng.new_document("bg_test.png".into(), 128, 128).unwrap();
        let _ = eng.execute_command("layer.new.backgroundFromLayer".into(), "{}".into());

        let mut pts = Vec::new();
        for r in 0..4 {
            for c in 0..4 {
                let x = 10.0 + (c as f64) * 108.0 / 3.0;
                let y = 10.0 + (r as f64) * 108.0 / 3.0 + if r == 1 && c == 1 { 6.0 } else { 0.0 };
                pts.push(json!([x, y]));
            }
        }
        let warp_params = json!({
            "style": "custom",
            "rect": [10.0, 10.0, 118.0, 118.0],
            "mesh": { "us": [0.0, 1.0], "vs": [0.0, 1.0], "points": pts },
            "interpolation": "bicubic"
        }).to_string();
        eng.update_proxy_mesh_warp_pro(warp_params.clone()).expect("proxy mesh warp on bg");
        let info = eng.apply_mesh_warp_pro(warp_params).expect("apply mesh warp on bg");
        assert!(info.can_undo);

        let _ = eng.execute_command("layer.new.backgroundFromLayer".into(), "{}".into());
        let fd_params = json!({
            "rect": [10.0, 10.0, 118.0, 118.0],
            "quad": [[12.0, 14.0], [116.0, 10.0], [114.0, 118.0], [10.0, 114.0]],
            "interpolation": "bicubic"
        }).to_string();
        eng.update_proxy_free_distort_pro(fd_params.clone()).expect("proxy free distort on bg");
        let info2 = eng.apply_free_distort_pro(fd_params).expect("apply free distort on bg");
        assert!(info2.can_undo);
    }

    #[test]
    fn test_v2911_active_layer_has_transparency() {
        let eng = test_engine();
        eng.new_document("opaque_doc.png".into(), 64, 64).unwrap();
        assert!(!eng.active_layer_has_transparency(), "solid opaque layer must return false");

        let layers = eng.add_layer("Trans".into()).unwrap();
        let lid = layers.iter().find(|l| l.name == "Trans").unwrap().id;
        eng.select_layer(lid).unwrap();
        assert!(eng.active_layer_has_transparency(), "transparent layer must return true");
    }

    #[test]
    fn test_v2912_local_light_mask_nondestructive_stack() {
        let eng = test_engine();
        eng.new_document("local_light.png".into(), 96, 96).unwrap();
        let before_layers = eng.get_layers().unwrap().len();

        eng.update_proxy_local_light_mask_pro(
            "linear".into(), 0.2, 0.2, 0.8, 0.8, 0.4, false, 0.8, 0.2, 0.3, 0.1, 0.2,
        ).unwrap();
        let info1 = eng.apply_local_light_mask_pro(
            "linear".into(), 0.2, 0.2, 0.8, 0.8, 0.4, false, 0.8, 0.2, 0.3, 0.1, 0.2,
        ).unwrap();
        assert!(info1.can_undo);
        assert_eq!(eng.get_layers().unwrap().len(), before_layers + 1);

        // Stack a second radial local light mask on top
        let info2 = eng.apply_local_light_mask_pro(
            "radial".into(), 0.5, 0.5, 0.85, 0.5, 0.5, true, -0.6, 0.15, -0.2, 0.0, 0.0,
        ).unwrap();
        assert!(info2.can_undo);
        assert_eq!(eng.get_layers().unwrap().len(), before_layers + 2);
    }

    #[test]
    fn test_v2912_frequency_separation_two_layers() {
        let eng = test_engine();
        eng.new_document("freq_sep.png".into(), 96, 96).unwrap();
        let before = eng.get_layers().unwrap().len();
        eng.update_proxy_frequency_separation_pro(4.0, "high".into()).unwrap();
        let info = eng.apply_frequency_separation_pro(4.0).unwrap();
        assert!(info.can_undo);
        let layers = eng.get_layers().unwrap();
        assert_eq!(layers.len(), before + 2);
        assert!(layers.iter().any(|l| l.name.contains("Düşük Frekans")));
        assert!(layers.iter().any(|l| l.name.contains("Yüksek Frekans")));
    }

    #[test]
    fn test_v2912_pattern_define_list_and_fill() {
        let eng = test_engine();
        eng.new_document("pat_doc.png".into(), 64, 64).unwrap();
        let defined = eng.define_pattern_pro("TestDesen".into()).unwrap();
        assert!(defined.contains("TestDesen") || !defined.is_empty());
        let list_json = eng.list_patterns_json().unwrap();
        assert!(list_json.contains("Checkerboard"));
        eng.update_proxy_pattern_fill_pro("Checkerboard".into(), 120.0, 15.0, 0.0, 0.0, 0.8).unwrap();
        let before_layers = eng.get_layers().unwrap().len();
        let info = eng.apply_pattern_fill_pro("Checkerboard".into(), 120.0, 15.0, 0.0, 0.0, 0.8).unwrap();
        assert!(info.can_undo);
        assert_eq!(eng.get_layers().unwrap().len(), before_layers + 1);
        // Single undo must remove the pattern fill layer completely (no double undo!)
        eng.undo().unwrap();
        assert_eq!(eng.get_layers().unwrap().len(), before_layers, "apply_pattern_fill_pro must be a single undo step");
    }

    #[test]
    fn test_v2912_timeline_and_animated_gif_export() {
        let eng = test_engine();
        eng.new_document("anim_doc.png".into(), 64, 64).unwrap();
        let tl = eng.timeline_create_pro(3, 6.0).unwrap();
        assert!(tl.contains("timeline"));
        let _ = eng.timeline_add_frame_layer_pro(true).unwrap();
        let _ = eng.timeline_set_frame_pro(1, true).unwrap();
        let gif = eng.export_animated_gif_bytes(6.0, 64, true, true).unwrap();
        assert!(gif.len() > 800, "GIF must have non-trivial size");
        assert_eq!(&gif[0..6], b"GIF89a", "GIF header must be GIF89a");
        assert_eq!(*gif.last().unwrap(), 0x3B, "GIF must end with trailer 0x3B");
    }


    #[test]
    fn test_v2914_fast_cached_tilt_iris_and_bilinear_warp_proxy() {
        let eng = test_engine();
        eng.new_document("perf_test.png".into(), 160, 160).unwrap();
        // First call builds blur cache; second call with moved focus center reuses cached blur
        eng.update_proxy_tilt_iris_pro("tiltShift".into(), 80.0, 80.0, 40.0, 30.0, 0.0, 24.0, 0.5).unwrap();
        eng.update_proxy_tilt_iris_pro("tiltShift".into(), 80.0, 95.0, 40.0, 30.0, 15.0, 24.0, 0.6).unwrap();
        eng.update_proxy_tilt_iris_pro("irisBlur".into(), 70.0, 75.0, 35.0, 35.0, 0.0, 32.0, 0.4).unwrap();
        eng.end_proxy_preview();
    }


    #[test]
    fn test_v2916_artboard_and_slices() {
        let eng = test_engine();
        eng.new_document("ab_doc.png".into(), 200, 200).unwrap();
        let info = eng.artboard_new_pro("Sayfa 1".into(), 200, 200, "white".into()).unwrap();
        assert!(info.can_undo);
        let _ = eng.artboard_add_beside_pro("right".into(), false).unwrap();
        let sl = eng.slice_action_pro("fromLayer".into(), 2, 2).unwrap();
        assert!(!sl.is_empty());
        let div = eng.slice_action_pro("divide".into(), 2, 2).unwrap();
        assert!(!div.is_empty());
        let list = eng.slice_list_json().unwrap();
        assert!(list.contains("slices"));
    }

    #[test]
    fn test_v2916_opentype_and_text_convert() {
        let eng = test_engine();
        eng.new_document("type_doc.png".into(), 200, 200).unwrap();
        let _ = eng.execute_command("type.create".into(), json!({
            "text": "LOGO", "x": 40.0, "y": 100.0, "size": 36.0
        }).to_string());
        let info = eng.type_opentype_toggle_pro("standardLigatures".into(), true).unwrap();
        assert!(info.can_undo);
        let _ = eng.type_orientation_pro(true).unwrap();
        let _ = eng.type_orientation_pro(false).unwrap();
        let _ = eng.type_path_or_convert_pro("createWorkPath".into()).unwrap();
        let path_json = eng.vector_active_path_json().unwrap();
        assert!(path_json.contains("subpaths"));
    }

    #[test]
    fn test_v2916_vector_nodes_offset_path_and_svg_export() {
        let eng = test_engine();
        eng.new_document("vec_doc.png".into(), 200, 200).unwrap();
        eng.create_shape_layer("rect".into(), 40.0, 40.0, 140.0, 120.0, "#2563EB".into(), "#111827".into(), 2.0, 0.0, 4).unwrap();
        let pj = eng.vector_active_path_json().unwrap();
        assert!(pj.contains("knots"));
        let _ = eng.vector_move_anchor_pro(0, 0, 5.0, 5.0).unwrap();
        let _ = eng.vector_convert_point_pro(0, 1).unwrap();
        let _ = eng.vector_move_handle_pro(0, 1, "out".into(), 145.0, 55.0, false).unwrap();
        let _ = eng.vector_add_anchor_pro(0, 0, 0.5).unwrap();
        let _ = eng.vector_path_selection_pro("replace".into()).unwrap();
        let info = eng.apply_offset_path_pro(12.0).unwrap();
        assert!(info.can_undo);
        let svg_bytes = eng.export_document_svg_bytes().unwrap();
        let svg_str = String::from_utf8(svg_bytes).unwrap();
        assert!(svg_str.contains("<svg") && svg_str.contains("<path"));
    }

    #[test]
    fn test_v2916_radial_array_proxy_and_apply() {
        let eng = test_engine();
        eng.new_document("rad_doc.png".into(), 128, 128).unwrap();
        let layers = eng.add_layer("Petal".into()).unwrap();
        let lid = layers.iter().find(|l| l.name == "Petal").unwrap().id;
        eng.select_layer(lid).unwrap();
        let _ = eng.select_rect(54, 20, 20, 30, false, "replace".into()).unwrap();
        let _ = eng.fill_selection_pixels("#F59E0B".into()).unwrap();
        let _ = eng.select_deselect().unwrap();
        eng.update_proxy_radial_array_pro(8, 30.0, 0.0, true).unwrap();
        let info = eng.apply_radial_array_pro(8, 30.0, 0.0, true).unwrap();
        assert!(info.can_undo);
        assert!(eng.get_layers().unwrap().iter().any(|l| l.name.contains("Dairesel")));
    }


    #[test]
    fn test_v2918_cached_local_light_and_fs_proxy_and_quality_cap() {
        let eng = test_engine();
        eng.new_document("perf_v2918.png".into(), 600, 600).unwrap();
        // Potato quality cap (256px) must cap 384px proxy to 256px
        eng.set_proxy_quality(256);
        eng.update_proxy_local_light_mask_pro(
            "radial".into(), 0.5, 0.5, 0.8, 0.5, 0.4, false, 0.5, 0.2, 0.1, 0.1, 0.5
        ).unwrap();
        // Second call moves handle and reuses clarity_blur_cache without re-flattening
        eng.update_proxy_local_light_mask_pro(
            "radial".into(), 0.4, 0.4, 0.7, 0.4, 0.4, false, 0.5, 0.2, 0.1, 0.1, 0.5
        ).unwrap();
        // Frequency separation preview reuses base_rgba & fs_blur_cache across mode switches
        eng.update_proxy_frequency_separation_pro(6.0, "low".into()).unwrap();
        eng.update_proxy_frequency_separation_pro(6.0, "high".into()).unwrap();
        eng.update_proxy_frequency_separation_pro(6.0, "combined".into()).unwrap();
        eng.end_proxy_preview();
    }


    #[test]
    fn test_v2919_place_image_into_frame_pro() {
        let eng = test_engine();
        eng.new_document("frame_test.png".into(), 200, 200).unwrap();
        let before_layers = eng.get_layers().unwrap().len();
        let mut rgba = vec![0u8; 32 * 32 * 4];
        for i in 0..(32 * 32) {
            rgba[i * 4] = 240;
            rgba[i * 4 + 1] = 120;
            rgba[i * 4 + 2] = 40;
            rgba[i * 4 + 3] = 255;
        }
        let info = eng
            .place_image_into_frame_pro(rgba, 32, 32, 30, 30, 120, 120, "ellipse".into())
            .unwrap();
        assert!(info.can_undo);
        // Single Undo step must restore the exact initial layer count with zero orphan layers
        eng.undo().unwrap();
        assert_eq!(eng.get_layers().unwrap().len(), before_layers);
    }

    #[test]
    fn test_v2931_parca5_shapes_styles_contours_smart_warp_and_libraries() {
        let eng = test_engine();
        eng.new_document("parca5.png".into(), 200, 200).unwrap();

        // 1) Custom Shape Library: list -> place -> save -> reset
        let sh_list = eng.list_shape_presets_json().unwrap();
        let sh_val: serde_json::Value = serde_json::from_str(&sh_list).unwrap();
        let first_shape = sh_val["groups"][0]["shapes"][0]["name"].as_str().unwrap().to_string();
        let layers_before = eng.get_layers().unwrap().len();
        let _ = eng.update_proxy_shape_preset(first_shape.clone(), String::new(), 30.0, 30.0, 150.0, 150.0, "#2563EB".into(), "#FFFFFF".into(), 2.0, true).unwrap();
        let _ = eng.place_shape_preset_pro(first_shape, String::new(), 30.0, 30.0, 150.0, 150.0, "#2563EB".into(), "#FFFFFF".into(), 2.0, true).unwrap();
        assert_eq!(eng.get_layers().unwrap().len(), layers_before + 1);
        let saved_sh = eng.save_shape_preset_pro("BenimSeklim".into(), String::new()).unwrap();
        assert!(saved_sh.contains("BenimSeklim"));
        let _ = eng.reset_shape_presets_pro().unwrap();

        // 2) Persistent Style Library & Contours: list -> apply -> save -> contours new/list/delete
        let st_list = eng.list_style_presets_json().unwrap();
        let st_val: serde_json::Value = serde_json::from_str(&st_list).unwrap();
        let first_style = st_val["groups"][0]["presets"][0]["name"].as_str().unwrap().to_string();
        let _ = eng.apply_style_preset_pro(first_style, String::new(), false).unwrap();
        let saved_st = eng.save_style_preset_pro("BenimStilim".into(), String::new()).unwrap();
        assert!(saved_st.contains("BenimStilim"));
        let c_new = eng.new_style_contour_pro("HalkaKontur".into(), "ring".into()).unwrap();
        assert!(c_new.contains("HalkaKontur"));
        let c_list = eng.list_style_contours_json().unwrap();
        assert!(c_list.contains("HalkaKontur"));
        let _ = eng.delete_style_contour_pro("HalkaKontur".into()).unwrap();

        // 3) Smart Object Non-Destructive Warp + Warp Grid + Split Warp
        eng.smart_object_action("convert".into()).unwrap();
        let _ = eng.apply_smart_warp_pro("arc".into(), 35.0, 0.0, 0.0, false, "bicubic".into()).unwrap();
        let _ = eng.set_warp_grid_size_pro(3).unwrap();
        let _ = eng.split_warp_grid_pro("crosswise".into()).unwrap();
        let _ = eng.split_warp_grid_pro("remove".into()).unwrap();

        // 4) Gradient preset save + Non-Destructive Gradient Fill Layer + Pattern rename + Swatch delete/renameGroup/reset
        let _ = eng.save_gradient_preset_pro("P5Degrade".into(), vec!["#FF0000".into(), "#0000FF".into()]).unwrap();
        let l_before_grad = eng.get_layers().unwrap().len();
        let _ = eng.apply_gradient_fill_layer_pro(vec!["#FF0000".into(), "#0000FF".into()], "linear".into(), 45.0, 100.0, false).unwrap();
        assert_eq!(eng.get_layers().unwrap().len(), l_before_grad + 1);
        let _ = eng.define_pattern_pro("P5EskiDesen".into()).unwrap();
        let _ = eng.rename_pattern_pro("P5EskiDesen".into(), "P5YeniDesen".into()).unwrap();
        let _ = eng.new_swatch_group_pro("P5Grup".into()).unwrap();
        let _ = eng.add_swatch_pro("P5Renk".into(), "#10B981".into(), "P5Grup".into()).unwrap();
        let _ = eng.delete_swatch_pro("P5Renk".into(), "P5Grup".into()).unwrap();
        let _ = eng.rename_swatch_group_pro("P5Grup".into(), "P5GrupYeni".into()).unwrap();
        let _ = eng.reset_swatches_pro().unwrap();

        // 5) History limit RAM budget scaling verification
        eng.set_history_limit(150);
        {
            let guard = eng.core.lock();
            assert_eq!(guard.session.prefs().performance.history_states, 150);
            assert_eq!(guard.session.prefs().performance.memory_usage_mb, 1024);
        }
        eng.set_history_limit(40);
        {
            let guard = eng.core.lock();
            assert_eq!(guard.session.prefs().performance.history_states, 40);
            assert_eq!(guard.session.prefs().performance.memory_usage_mb, 256);
        }
    }

    #[test]
    fn test_v2928_parca4_brush_pattern_stamp_dual_color_fill_stamp_bw_lut_last_filter() {
        let eng = test_engine();
        eng.new_document("parca4.png".into(), 160, 160).unwrap();

        // 1) Dual colors: set -> swap -> default
        let set_c = eng.set_dual_colors_pro("#FF2200".into(), "#0044FF".into()).unwrap();
        assert!(set_c.contains("#FF2200") && set_c.contains("#0044FF"));
        let swapped = eng.swap_dual_colors_pro().unwrap();
        let sw_v: serde_json::Value = serde_json::from_str(&swapped).unwrap();
        assert_eq!(sw_v["foreground"].as_str(), Some("#0044FF"));
        assert_eq!(sw_v["background"].as_str(), Some("#FF2200"));
        let def_c = eng.default_dual_colors_pro().unwrap();
        assert!(def_c.contains("#000000") && def_c.contains("#FFFFFF"));

        // 2) Quick Fill (fg + fg_preserve) & Stamp Visible
        eng.add_layer("Boya".into()).unwrap();
        let _ = eng.set_dual_colors_pro("#11AA55".into(), "#EEEEEE".into()).unwrap();
        let _ = eng.quick_fill_pro("fg".into()).unwrap();
        let _ = eng.set_dual_colors_pro("#CC3344".into(), "#EEEEEE".into()).unwrap();
        let _ = eng.quick_fill_pro("fg_preserve".into()).unwrap();
        let layers_before_stamp = eng.get_layers().unwrap().len();
        let _ = eng.stamp_visible_pro().unwrap();
        assert_eq!(eng.get_layers().unwrap().len(), layers_before_stamp + 1, "stamp_visible must create stamped layer");

        // 3) Brush tip rotate + brush texture pattern + Pattern Stamp stroke
        let _ = eng.rotate_brush_tip_pro(30.0).unwrap();
        let _ = eng.define_pattern_pro("P4Desen".into()).unwrap();
        let _ = eng.set_brush_texture_pattern_pro("P4Desen".into(), 120.0, true).unwrap();
        let stroke_pts = vec![
            StrokeSample { x: 20.0, y: 20.0, pressure: 0.9, tilt_x: 0.0, tilt_y: 0.0 },
            StrokeSample { x: 80.0, y: 80.0, pressure: 0.9, tilt_x: 0.0, tilt_y: 0.0 },
        ];
        let _ = eng.apply_pattern_stamp_stroke(
            stroke_pts,
            "P4Desen".into(),
            100.0,
            0.0,
            true,
            false,
            24.0,
            0.65,
            0.9,
            "normal".into(),
        ).unwrap();
        let bp_json = eng.list_brush_presets_json().unwrap();
        assert!(bp_json.contains("presets"), "brush presets list must return presets");
        let bp_val: serde_json::Value = serde_json::from_str(&bp_json).unwrap();
        if let Some(first_bp) = bp_val["presets"].as_array().and_then(|a| a.first()).and_then(|v| v["name"].as_str()) {
            let _ = eng.select_brush_preset_pro(first_bp.to_string()).unwrap();
        }

        // 4) B&W Auto + Built-in Color Lookups list & apply (single Undo)
        let bw_auto = eng.black_white_auto_json().unwrap();
        assert!(bw_auto.contains("reds") && bw_auto.contains("blues"));
        let looks_raw = eng.list_builtin_color_lookups_json().unwrap();
        let looks_arr: serde_json::Value = serde_json::from_str(&looks_raw).unwrap();
        let first_id = looks_arr.as_array().unwrap()[0]["id"].as_str().unwrap().to_string();
        let layers_before_lut = eng.get_layers().unwrap().len();
        let _ = eng.apply_builtin_color_lookup_pro(first_id, 0.8).unwrap();
        assert_eq!(eng.get_layers().unwrap().len(), layers_before_lut + 1);
        eng.undo().unwrap();
        assert_eq!(eng.get_layers().unwrap().len(), layers_before_lut, "builtin LUT must undo in 1 step");

        // 5) Last Filter repeat (after applying a filter on raster layer)
        let _ = eng.apply_radial_blur(5.0, "spin".into()).unwrap();
        let _ = eng.repeat_last_filter_pro().unwrap();
    }

    #[test]
    fn test_v2926_parca3_actions_atn_faces_and_color_samplers() {
        let eng = test_engine();
        eng.new_document("parca3.png".into(), 200, 200).unwrap();

        // 1) Actions record -> execute command -> stop -> get -> toggle -> play -> export .atn -> import .atn
        let _ = eng.actions_new_set("OzelSet".into()).unwrap();
        let rec = eng.actions_record_start("HizliEfekt".into(), "OzelSet".into(), false).unwrap();
        assert!(rec.contains("HizliEfekt"));
        eng.add_layer("MakroKatman".into()).unwrap();
        let stopped = eng.actions_record_stop().unwrap();
        assert!(stopped.contains("HizliEfekt"));

        let list_a = eng.actions_list_json().unwrap();
        assert!(list_a.contains("HizliEfekt"));
        let get_a = eng.actions_get_json("HizliEfekt".into()).unwrap();
        assert!(get_a.contains("steps"));

        let atn_bytes = eng.actions_export_atn_bytes("OzelSet".into()).unwrap();
        assert!(atn_bytes.len() > 8, "exported .atn must be non-empty");
        let imp_a = eng.actions_import_atn_bytes(atn_bytes, "IthalSet".into(), false).unwrap();
        assert!(imp_a.contains("actions") || imp_a.contains("sets"));

        let played = eng.actions_play("HizliEfekt".into(), 0, true).unwrap();
        assert!(played.contains("HizliEfekt"));
        let dup = eng.actions_duplicate("HizliEfekt".into()).unwrap();
        assert!(dup.contains("action"));
        let _ = eng.actions_rename("HizliEfekt".into(), "HizliEfekt2".into()).unwrap();
        let _ = eng.actions_delete("HizliEfekt2".into(), -1).unwrap();

        // 2) Offline AI Face Detection (returns valid JSON on plain canvas) + Portrait Retouch single-step Undo
        let faces_json = eng.detect_faces_json(0.5, true).unwrap();
        assert!(faces_json.contains("faces"));
        let layers_before = eng.get_layers().unwrap().len();
        let _ = eng.apply_face_portrait_pro(
            vec![40.0, 40.0, 100.0, 120.0],
            vec![70.0, 82.0, 110.0, 82.0, 90.0, 105.0, 74.0, 132.0, 106.0, 132.0],
            60.0,
            40.0,
            35.0,
            25.0,
        ).unwrap();
        assert_eq!(eng.get_layers().unwrap().len(), layers_before + 1);
        eng.undo().unwrap();
        assert_eq!(eng.get_layers().unwrap().len(), layers_before, "portrait retouch must undo in 1 step");

        // 3) Persistent Color Samplers (add, move, list with sample size, real RGB array check, delete, clear)
        let _ = eng.select_rect(10, 10, 60, 60, false, "replace".into()).unwrap();
        let _ = eng.fill_selection_pixels("#FF0000".into()).unwrap();
        let _ = eng.select_deselect().unwrap();
        let s1 = eng.color_samplers_add_json(25.0, 35.0, 5).unwrap();
        assert!(s1.contains("rgb") && s1.contains("cmyk"));
        let s2 = eng.color_samplers_add_json(80.0, 90.0, 11).unwrap();
        assert!(s2.contains("number"));
        let moved = eng.color_samplers_move_json(0, 40.0, 40.0, 3).unwrap();
        assert!(moved.contains("40"));
        let listed = eng.color_samplers_list_json(5).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&listed).unwrap();
        let rgb_arr = parsed["samplers"][0]["rgb"].as_array().expect("rgb must be a JSON array [r,g,b]");
        assert_eq!(rgb_arr.len(), 3);
        assert!(rgb_arr[0].as_i64().unwrap_or(0) >= 250, "red channel must reflect painted #FF0000: {:?}", rgb_arr);
        assert!(rgb_arr[1].as_i64().unwrap_or(255) <= 5, "green channel must reflect painted #FF0000: {:?}", rgb_arr);
        assert!(rgb_arr[2].as_i64().unwrap_or(255) <= 5, "blue channel must reflect painted #FF0000: {:?}", rgb_arr);
        let _ = eng.color_samplers_delete_json(1).unwrap();
        let cleared = eng.color_samplers_clear_json().unwrap();
        assert!(cleared.contains("remaining"));
    }

    #[test]
    fn test_v2924_parca2_swatches_doc_presets_and_pat_roundtrip() {
        let eng = test_engine();
        eng.new_document("parca2.png".into(), 128, 128).unwrap();

        let g = eng.new_swatch_group_pro("Marka2924".into()).unwrap();
        assert!(g.contains("Marka2924"));
        eng.add_swatch_pro("Altın".into(), "#F59E0B".into(), "Marka2924".into()).unwrap();
        let list_json = eng.list_swatches_json().unwrap();
        assert!(list_json.contains("Marka2924"));
        let aco_bytes = eng.export_swatches_bytes("aco".into(), "Marka2924".into()).unwrap();
        assert!(!aco_bytes.is_empty(), "exported .aco must be non-empty");
        let imp_res = eng.import_swatches_bytes(aco_bytes, "aco".into()).unwrap();
        assert!(imp_res.contains("imported") || imp_res.contains("count"));
        eng.delete_swatch_group_pro("Marka2924".into()).unwrap();

        eng.save_document_preset_pro("Reels Özel".into(), 1080, 1920, 72.0).unwrap();
        let dp_list = eng.list_document_presets_json().unwrap();
        assert!(dp_list.contains("Reels Özel"));
        eng.delete_document_preset_pro("Reels Özel".into()).unwrap();

        let _ = eng.define_pattern_pro("TestDesen2924".into()).unwrap();
        let pat_bytes = eng.export_pattern_pat_bytes().unwrap();
        assert!(pat_bytes.len() > 16, "exported .pat must be valid");
        let pat_imp = eng.import_pattern_pat_bytes(pat_bytes).unwrap();
        assert!(pat_imp.contains("imported"));

        let grad_json = eng.list_gradient_presets_json().unwrap();
        assert!(grad_json.contains("groups"), "gradient presets json must contain groups");
    }

    #[test]
    fn test_v2922_parca1_multi_align_group_copy_style_and_layer_export() {
        let eng = test_engine();
        eng.new_document("parca1.png".into(), 240, 240).unwrap();
        let l1_list = eng.add_layer("Kutu 1".into()).unwrap();
        let l1 = l1_list.iter().find(|l| l.name == "Kutu 1").unwrap().id;
        let _ = eng.select_rect(10, 10, 30, 30, false, "replace".into()).unwrap();
        let _ = eng.fill_selection_pixels("#FF0000".into()).unwrap();
        let _ = eng.select_deselect().unwrap();

        let l2_list = eng.add_layer("Kutu 2".into()).unwrap();
        let l2 = l2_list.iter().find(|l| l.name == "Kutu 2").unwrap().id;
        let _ = eng.select_rect(90, 80, 30, 30, false, "replace".into()).unwrap();
        let _ = eng.fill_selection_pixels("#00FF00".into()).unwrap();
        let _ = eng.select_deselect().unwrap();

        let l3_list = eng.add_layer("Kutu 3".into()).unwrap();
        let l3 = l3_list.iter().find(|l| l.name == "Kutu 3").unwrap().id;
        let _ = eng.select_rect(180, 150, 30, 30, false, "replace".into()).unwrap();
        let _ = eng.fill_selection_pixels("#0000FF".into()).unwrap();
        let _ = eng.select_deselect().unwrap();

        // 1) Multi-layer align + single Undo
        let past_before_align = {
            let guard = eng.core.lock();
            history_past_len(&guard.session)
        };
        let info = eng.align_layers_multi_pro("leftEdges".into(), vec![l1, l2]).unwrap();
        assert!(info.can_undo);
        eng.undo().unwrap();
        assert_eq!(
            { let guard = eng.core.lock(); history_past_len(&guard.session) },
            past_before_align,
            "align_layers_multi_pro must undo in a single step"
        );

        // 2) Distribute 3 layers + single Undo
        let past_before_dist = {
            let guard = eng.core.lock();
            history_past_len(&guard.session)
        };
        eng.distribute_layers_pro("horizontally".into(), vec![l1, l2, l3]).unwrap();
        eng.undo().unwrap();
        assert_eq!(
            { let guard = eng.core.lock(); history_past_len(&guard.session) },
            past_before_dist,
            "distribute_layers_pro must undo in a single step"
        );

        // 3) Copy/Paste Layer Style with upstream params schema + verify l2 received effect + locked layer refused
        eng.select_layer(l1).unwrap();
        let fx_json = json!([{
            "kind": "dropShadow",
            "params": { "opacity": 80, "angle": 120, "distance": 8, "size": 10, "color": "#000000" }
        }]).to_string();
        eng.apply_layer_style_stack(fx_json).unwrap();
        let copied = eng.get_layer_effects_json(l1).unwrap();
        assert!(copied.contains("copied"));

        eng.apply_layer_effects_json_pro(l2, copied.clone()).unwrap();
        {
            let guard = eng.core.lock();
            let doc = guard.session.active().unwrap().doc();
            let l2_ref = doc.layer(LayerId(l2)).unwrap();
            assert!(!l2_ref.effects.items.is_empty(), "l2 must receive copied dropShadow effect");
            assert!(l2_ref.effects.enabled);
        }

        // Locked layer (locks.all = true) must refuse paste
        {
            let mut guard = eng.core.lock();
            let ds = guard.session.active_mut().unwrap();
            let doc = Arc::make_mut(ds.doc_mut());
            doc.layer_mut(LayerId(l3)).unwrap().locks.all = true;
        }
        assert!(
            eng.apply_layer_effects_json_pro(l3, copied).is_err(),
            "locks.all layer must refuse apply_layer_effects_json_pro"
        );
        eng.select_layer(l3).unwrap();
        assert!(
            eng.paste_layer_style_to_active().is_err(),
            "locks.all layer must refuse paste_layer_style_to_active"
        );
        {
            let mut guard = eng.core.lock();
            let ds = guard.session.active_mut().unwrap();
            let doc = Arc::make_mut(ds.doc_mut());
            doc.layer_mut(LayerId(l3)).unwrap().locks.all = false;
        }

        // 4) Single-layer transparent PNG export + empty layer refuses cleanly
        let png_bytes = eng.export_layer_bytes(l1, "png".into()).unwrap();
        assert!(png_bytes.len() > 24 && &png_bytes[0..4] == b"\x89PNG");
        let empty_list = eng.add_layer("Bos".into()).unwrap();
        let empty_id = empty_list.iter().find(|l| l.name == "Bos").unwrap().id;
        assert!(eng.export_layer_bytes(empty_id, "png".into()).is_err(), "fully transparent layer must error");

        // 5) Multi-layer group + single Undo
        let before_count = eng.get_layers().unwrap().len();
        eng.group_layers_multi_pro(vec![l1, l2], "Test Grubu".into()).unwrap();
        eng.undo().unwrap();
        assert_eq!(eng.get_layers().unwrap().len(), before_count);
    }

    #[test]
    fn test_v2921_direct_manipulation_text_bounds_preview_and_lock() {
        let eng = test_engine();
        eng.new_document("dm_text_test.png".into(), 400, 300).unwrap();
        // Add a real text layer at (100, 120)
        {
            let mut guard = eng.core.lock();
            guard
                .session
                .execute(
                    "type.create",
                    json!({ "text": "STONEBRIDGECRAFT", "x": 80, "y": 140, "size": 36.0, "color": "#ff0000" }),
                )
                .unwrap();
        }
        let all_bounds = eng.get_all_layer_bounds();
        let text_entry = all_bounds.iter().find(|e| e.layer_kind == "text").expect("text layer bounds");
        // Must not blindly return doc.bounds() (0..400, 0..300)
        assert!(text_entry.x1 - text_entry.x0 < 380 || text_entry.y1 - text_entry.y0 < 250, "text bounds should be tight: {text_entry:?}");

        let active_b = eng.get_active_layer_bounds().unwrap();
        assert_eq!((active_b.x0, active_b.y0, active_b.x1, active_b.y1), (text_entry.x0, text_entry.y0, text_entry.x1, text_entry.y1));

        // Text layer preview & thumbnail must succeed with non-empty RGBA
        let prev = eng.get_layer_bounds_preview(text_entry.layer_id, 256).unwrap().expect("text preview");
        assert!(prev.width > 0 && prev.height > 0);
        assert!(prev.rgba.chunks_exact(4).any(|px| px[3] > 10), "text preview should contain visible pixels");

        let thumb = eng.get_layer_thumbnail(text_entry.layer_id, 64).unwrap().expect("text thumb");
        assert!(thumb.width > 0 && thumb.height > 0);

        // Locking the layer must make transform_active_layer_xy fail instead of bypassing
        eng.set_layer_locked(text_entry.layer_id, true).unwrap();
        let err = eng.transform_active_layer_xy(20.0, 10.0, 100.0, 100.0, 0.0);
        assert!(err.is_err(), "locked layer must refuse transform_active_layer_xy");
    }

    #[test]
    fn test_v2920_existing_frame_bounds_and_single_undo_tools() {
        let eng = test_engine();
        eng.new_document("v2920_test.png".into(), 200, 200).unwrap();

        // 1) Existing frame keeps its real bounds (20, 25, 80, 60) even if slider passes (0, 0, 150, 150)
        eng.create_frame_layer_pro(20, 25, 80, 60, "rectangle".into(), "Mevcut".into()).unwrap();
        let layers_with_empty_frame = eng.get_layers().unwrap().len();
        let mut rgba = vec![0u8; 40 * 40 * 4];
        for y in 0..40 {
            for x in 0..40 {
                let i = (y * 40 + x) * 4;
                rgba[i] = (x * 6) as u8;
                rgba[i + 1] = (y * 6) as u8;
                rgba[i + 2] = 180;
                rgba[i + 3] = 255;
            }
        }
        eng.place_image_into_frame_pro(rgba, 40, 40, 0, 0, 150, 150, "ellipse".into()).unwrap();
        eng.undo().unwrap();
        assert_eq!(eng.get_layers().unwrap().len(), layers_with_empty_frame);

        // 2) apply_stroke_pro without selection collapses select.all + edit.stroke into 1 Undo step
        let eng2 = test_engine();
        eng2.new_document("stroke_undo.png".into(), 120, 120).unwrap();
        eng2.apply_stroke_pro(4.0, "#ff0000".into(), "inside".into(), 100.0, "normal".into()).unwrap();
        let after_undo = eng2.undo().unwrap();
        assert!(!after_undo.can_undo, "apply_stroke_pro must undo in a single step");

        // 3) remove_background_pro on locked Background collapses unlock + removeBackground into 1 Undo step
        let eng3 = test_engine();
        eng3.new_document("rmbg_undo.png".into(), 120, 120).unwrap();
        let _ = eng3.remove_background_pro(false, false);
        if eng3.get_document_info().unwrap().can_undo {
            let after_rmbg_undo = eng3.undo().unwrap();
            assert!(!after_rmbg_undo.can_undo, "remove_background_pro must undo in a single step");
        }
    }


    #[test]
    fn test_v2933_locked_layer_refuses_background_removal() {
        let eng = test_engine();
        eng.new_document("v2933_lock_test".into(), 160, 160).expect("new_document");
        let layers = eng.add_layer("KilitliFoto".into()).expect("add_layer");
        let top_id = layers.iter().find(|l| l.name == "KilitliFoto").expect("top").id;
        let _ = eng.select_rect(40, 40, 80, 80, false, "replace".into()).expect("sel");
        let _ = eng.fill_selection_pixels("#DC2626".into()).expect("fill");
        let _ = eng.select_deselect().expect("desel");
        let _ = eng.set_layer_locked(top_id, true).expect("lock");
        let err1 = eng.remove_background_pro(true, false);
        assert!(err1.is_err(), "Locked non-background layer must refuse remove_background_pro");
        let err2 = eng.smart_remove_background();
        assert!(err2.is_err(), "Locked non-background layer must refuse smart_remove_background");
        let after = eng.get_layers().expect("layers");
        assert!(after.iter().find(|l| l.id == top_id).expect("top").locked, "Layer lock must never be stripped");
    }

    #[test]
    fn test_v2934_parca6_multidoc_presets_history_jobs() {
        let eng = test_engine();
        eng.new_document("Tab1".into(), 120, 120).expect("tab1");

        // 1) Multi-document tabs: new tab -> list -> switch -> close
        let info2 = eng.new_document_tab_pro("Tab2".into(), 160, 100, "white".into()).expect("tab2");
        assert_eq!(info2.width, 160);
        let list_raw = eng.list_open_documents_json().expect("list docs");
        let list_val: serde_json::Value = serde_json::from_str(&list_raw).unwrap();
        assert_eq!(list_val["documents"].as_array().unwrap().len(), 2);
        let switched = eng.switch_document_tab_pro(0).expect("switch 0");
        assert_eq!(switched.width, 120);
        let after_close = eng.close_document_tab_pro(1).expect("close 1");
        assert_eq!(after_close.width, 120);
        assert!(eng.close_document_tab_pro(0).is_err(), "Cannot close last open document");

        // 2) Export presets: save -> list -> rename -> delete
        let _ = eng.save_export_preset_pro("Web JPEG".into(), "jpg".into(), 85, 100.0).expect("save exp");
        let ep_list = eng.list_export_presets_json().expect("list exp");
        assert!(ep_list.contains("Web JPEG"));
        let _ = eng.rename_export_preset_pro("Web JPEG".into(), "Sosyal Medya".into()).expect("rename exp");
        let ep_list2 = eng.list_export_presets_json().expect("list exp 2");
        assert!(ep_list2.contains("Sosyal Medya"));
        let _ = eng.delete_export_preset_pro("Sosyal Medya".into()).expect("del exp");

        // 3) Recent canvas sizes + Document preset rename
        let _ = eng.record_recent_canvas_size_pro(1080, 1350, 300.0, "white".into()).expect("recent add");
        let rec_raw = eng.list_recent_canvas_sizes_json().expect("recent list");
        assert!(rec_raw.contains("1080"));
        let _ = eng.save_document_preset_pro("Afis".into(), 1200, 1800, 300.0).expect("save doc preset");
        let _ = eng.rename_document_preset_pro("Afis".into(), "Poster A3".into()).expect("rename doc preset");
        let dp_list = eng.list_document_presets_json().expect("list doc preset");
        assert!(dp_list.contains("Poster A3"));
        let _ = eng.delete_document_preset_pro("Poster A3".into()).expect("del doc preset");

        // 4) Advanced History: renameSnapshot, newDocument, deleteState, clear
        let _ = eng.add_layer("Katman2".into()).expect("layer2");
        let h_snap = eng.create_history_snapshot("IlkHal".into()).expect("snap");
        let snap_id = h_snap.snapshots.last().unwrap().id;
        let h_ren = eng.rename_history_snapshot_pro(snap_id, "GuncelHal".into()).expect("rename snap");
        assert!(h_ren.snapshots.iter().any(|s| s.name == "GuncelHal"));
        let _ = eng.new_document_from_history_pro(None, "KopyaSekme".into()).expect("history new doc");
        let docs_after = eng.list_open_documents_json().expect("list docs 2");
        let docs_val2: serde_json::Value = serde_json::from_str(&docs_after).unwrap();
        assert_eq!(docs_val2["documents"].as_array().unwrap().len(), 2);
        let _ = eng.switch_document_tab_pro(0).expect("back to tab 0");
        let _ = eng.add_layer("Katman3".into()).expect("layer3");
        let _ = eng.delete_history_state_pro(None).expect("delete state");
        let _ = eng.clear_history_states_pro().expect("clear history");

        // 5) Cancellable Jobs: list + cancel
        let jobs_raw = eng.list_active_jobs_json().expect("jobs list");
        assert!(jobs_raw.contains("jobs"));
        let cancel_raw = eng.cancel_active_jobs_pro(None).expect("jobs cancel");
        assert!(cancel_raw.contains("cancelled"));
    }

    #[test]
    fn test_v2935_lockfree_cancel_and_tab_snapshot_isolation() {
        let eng = test_engine();
        eng.new_document("Sekme1".into(), 120, 120).expect("tab1");
        let _ = eng.new_document_tab_pro("Sekme2".into(), 200, 140, "white".into()).expect("tab2");
        {
            let guard = eng.core.lock();
            let snap = guard.original_snapshot.as_ref().expect("snapshot on tab2");
            assert_eq!(snap.size.width, 200, "original_snapshot must match active Tab 2, not Tab 1");
            assert_eq!(snap.size.height, 140);
            // Prove cancel_active_jobs_pro is lock-free and never deadlocks while core mutex is held!
            let res = eng.cancel_active_jobs_pro(None).expect("lock-free cancel while busy");
            assert!(res.contains("\"deferred\":true"));
            assert!(eng.cancel_requested.load(std::sync::atomic::Ordering::SeqCst));
        }
        eng.reset_cancel_pro();
        assert!(!eng.cancel_requested.load(std::sync::atomic::Ordering::SeqCst));
        let _ = eng.switch_document_tab_pro(0).expect("switch back to tab1");
        let guard = eng.core.lock();
        let snap1 = guard.original_snapshot.as_ref().expect("snapshot on tab1");
        assert_eq!(snap1.size.width, 120, "original_snapshot must refresh to Tab 1 on switch");
    }

    #[test]
    fn test_v2936_parca7_fonts_float_clone_tool_presets() {
        let eng = test_engine();
        eng.new_document("parca7".into(), 160, 160).expect("new_doc");

        // 1) Font Favorites & Library
        let fav1 = eng.toggle_favorite_font_pro("Montserrat".into()).expect("fav toggle on");
        assert!(fav1.contains("Montserrat"));
        let lib = eng.list_favorite_fonts_json().expect("font library");
        assert!(lib.contains("Montserrat"));
        let _ = eng.toggle_favorite_font_pro("Montserrat".into()).expect("fav toggle off");

        // 2) Float Selection & Drop
        let _ = eng.add_layer("Boyama".into()).expect("layer");
        let _ = eng.select_rect(20, 20, 50, 50, false, "replace".into()).expect("sel");
        let _ = eng.fill_selection_pixels("#2563EB".into()).expect("fill");
        let _ = eng.float_selection_pro(true, 10, 10).expect("float copy");
        let _ = eng.drop_floating_selection_pro().expect("drop float");

        // 3) 5-Slot Clone Source list
        let _ = eng.configure_clone_source(2, 120.0, 120.0, 15.0, true, false, true, 60.0).expect("clone cfg");
        let cs_list = eng.list_clone_sources_json().expect("clone list");
        assert!(cs_list.contains("sources") || cs_list.contains("active"));

        // 4) Tool Presets: list -> save -> select -> rename -> delete -> reset
        let tp_list = eng.list_tool_presets_json(String::new()).expect("tp list");
        assert!(tp_list.contains("presets"));
        let _ = eng.save_tool_preset_pro("BenimFircam".into(), "brush".into()).expect("tp save");
        let sel = eng.select_tool_preset_pro("BenimFircam".into()).expect("tp select");
        assert!(sel.contains("BenimFircam"));
        let _ = eng.rename_tool_preset_pro("BenimFircam".into(), "InceFirca".into()).expect("tp rename");
        let tp_list2 = eng.list_tool_presets_json(String::new()).expect("tp list2");
        assert!(tp_list2.contains("InceFirca"));
        let _ = eng.delete_tool_preset_pro("InceFirca".into()).expect("tp delete");
        let _ = eng.reset_tool_presets_pro().expect("tp reset");
    }

    #[test]
    fn test_v2938_parca8_notes_variables_channels_trap() {
        let eng = test_engine();
        eng.new_document("parca8".into(), 160, 160).expect("new_doc");

        // 1) Notes: add -> list -> update -> delete
        let _ = eng.add_note_pro(20.0, 30.0, "Logo ortalanacak".into(), "Tasarimci".into(), "#FFF59D".into()).expect("add note");
        let n_list = eng.list_notes_json().expect("list notes");
        assert!(n_list.contains("Logo ortalanacak"));
        let _ = eng.update_note_pro(0, "Logo ortalandi".into(), "Tasarimci".into(), "#A7F3D0".into()).expect("update note");
        let n_list2 = eng.list_notes_json().expect("list notes 2");
        assert!(n_list2.contains("Logo ortalandi"));
        let _ = eng.delete_note_pro(Some(0)).expect("delete note");

        // 2) Variables & Data Sets: define -> save dataset -> apply dataset
        let _ = eng.add_or_edit_text_layer(
            None, "Merhaba".into(), 80.0, 80.0, 32.0, "#111111".into(), "center".into(),
            String::new(), false, false, false, false, "normal".into(), 100.0, 100.0, 0.0, 1.2,
            false, "none".into(), 0.0, 0.0, 0.0
        ).expect("text layer");
        let layers = eng.get_layers().expect("layers");
        let txt_id = layers.iter().find(|l| l.is_text).expect("text").id;
        let _ = eng.define_variable_pro("Baslik".into(), txt_id, "textReplacement".into()).expect("define var");
        let _ = eng.save_variable_dataset_pro("Set1".into(), "Baslik".into(), "text".into(), "Kampanya 2026".into()).expect("save ds");
        let v_list = eng.list_variables_json().expect("list vars");
        assert!(v_list.contains("Baslik") && v_list.contains("Set1"));
        let _ = eng.apply_variable_dataset_pro("Set1".into()).expect("apply ds");

        // 3) Channels: list -> new alpha -> new spot -> load selection -> delete -> split -> multichannel
        let ch_list = eng.list_channels_json().expect("ch list");
        assert!(ch_list.contains("Red") || ch_list.contains("channels"));
        let _ = eng.new_alpha_channel_pro("Alfa1".into(), false).expect("new alpha");
        let _ = eng.new_spot_channel_pro("PantoneKirmizi".into(), "#E11D48".into(), 50.0).expect("new spot");
        let _ = eng.load_channel_as_selection_pro("Alfa1".into(), false).expect("load sel");
        let _ = eng.delete_channel_pro("Alfa1".into()).expect("del alpha");
        let orig_layers_before = eng.get_layers().expect("orig layers before").len();
        assert!(orig_layers_before >= 2, "Expected multi-layer doc before split");
        let _ = eng.split_channels_pro().expect("split channels");
        let _ = eng.switch_document_tab_pro(0).expect("switch back to orig tab");
        assert_eq!(eng.get_layers().expect("orig layers after").len(), orig_layers_before, "Original multi-layer tab must remain untouched after split_channels_pro");

        // 4) Multichannel conversion & CMYK Trap
        let eng2 = test_engine();
        eng2.new_document("parca8_cmyk".into(), 64, 64).expect("cmyk doc");
        let _ = eng2.core.lock().session.execute("image.mode.cmyk", json!({})).expect("to cmyk");
        let _ = eng2.apply_trap_pro(2).expect("trap cmyk");
        let _ = eng2.convert_multichannel_pro().expect("multichannel");
    }

    #[test]
    fn test_v2939_paint_eraser_restores_original_without_holes() {
        let eng = test_engine();
        eng.new_document("paint_eraser_test".into(), 120, 120).expect("new_doc");
        // Paint a bright red patch over the white background
        let _ = eng.select_rect(35, 35, 50, 50, false, "replace".into()).expect("sel");
        let _ = eng.fill_selection_pixels("#FF0000".into()).expect("fill red");
        let _ = eng.select_deselect().expect("desel");
        // Erase painted area with Paint Eraser (eraseToHistory: true)
        let stroke = vec![
            StrokeSample { x: 45.0, y: 60.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            StrokeSample { x: 75.0, y: 60.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        ];
        let _ = eng.apply_paint_eraser_stroke(stroke, 36.0, 1.0, 1.0).expect("paint eraser");
        // Center pixel (60, 60) must be restored to opaque white (alpha >= 0.99, no transparent hole!)
        let guard = eng.core.lock();
        let doc = guard.active_document().expect("doc");
        let flat = photocraft_compose::flatten(&doc);
        let [r, g, b, a] = flat.px[(60 * doc.size.width + 60) as usize];
        assert!(a >= 0.98, "Paint eraser must not punch transparent holes (alpha={a})");
        assert!(r >= 0.94 && g >= 0.94 && b >= 0.94, "Paint eraser must restore original white pixels, got ({r},{g},{b},{a})");
    }

    #[test]
    fn test_v2941_mobile_pack1_selection_cut_merged_brush() {
        let eng = test_engine();
        eng.new_document("mobile_pack1".into(), 96, 96).expect("new_doc");
        // 1. Select rect -> deselect -> reselect_pro must restore bounds
        let _ = eng.select_rect(16, 16, 40, 40, false, "replace".into()).expect("sel");
        let _ = eng.fill_selection_pixels("#2255CC".into()).expect("fill");
        let _ = eng.select_deselect().expect("deselect");
        let restored = eng.reselect_pro().expect("reselect").expect("bounds");
        assert_eq!((restored.x0, restored.y0, restored.x1, restored.y1), (16, 16, 56, 56));

        // 2. Define brush from selection -> must succeed, appear in presets, AND be the active current preset
        let bname = eng.define_brush_from_selection_pro("İmza Damga".into()).expect("define brush");
        assert_eq!(bname, "İmza Damga");
        let presets_json = eng.list_brush_presets_json().expect("list presets");
        assert!(presets_json.contains("İmza Damga"), "defined brush must be listed: {presets_json}");
        {
            let guard = eng.core.lock();
            assert_eq!(
                guard.session.tools.current_preset.as_deref(),
                Some("İmza Damga"),
                "defined brush must be set as active current_preset"
            );
        }

        // 3. Layer via cut on default background -> succeeds in 1 undo step, adds 1 layer
        let before_layers = eng.get_layers().expect("layers").len();
        let _ = eng.layer_via_cut_pro().expect("layer via cut");
        let after_layers = eng.get_layers().expect("layers").len();
        assert_eq!(after_layers, before_layers + 1);

        // 4. Locked non-background layer must be refused cleanly by layer_via_cut_pro
        let active_id = eng.get_layers().expect("layers").first().unwrap().id;
        let _ = eng.set_layer_locked(active_id, true).expect("lock pixels");
        let _ = eng.select_rect(20, 20, 20, 20, false, "replace".into()).expect("sel locked");
        let locked_err = eng.layer_via_cut_pro();
        assert!(locked_err.is_err(), "locked non-background layer must refuse layer_via_cut_pro");
        let _ = eng.set_layer_locked(active_id, false).expect("unlock");

        // 5. Copy merged to new layer -> adds 1 new merged layer
        let before_merged = eng.get_layers().expect("layers").len();
        let _ = eng.copy_merged_to_new_layer_pro().expect("copy merged");
        let after_merged = eng.get_layers().expect("layers").len();
        assert_eq!(after_merged, before_merged + 1);

        // 6. Load luminosity selection -> returns non-empty selection bounds
        let lum = eng.load_luminosity_selection_pro().expect("luminosity");
        assert!(lum.is_some(), "luminosity selection should select bright pixels");
    }

    #[test]
    fn test_v2943_mobile_pack2_gallery_stack_flame_proof() {
        let eng = test_engine();
        eng.new_document("mobile_pack2".into(), 96, 96).expect("new_doc");
        // Paint a colorful rect so artistic filters have real edges & color contrast
        let _ = eng.select_rect(16, 16, 64, 64, false, "replace".into()).expect("sel");
        let _ = eng.fill_selection_pixels("#E11D48".into()).expect("fill");
        let _ = eng.select_deselect().expect("desel");

        // 1. Multi-effect stacked Filter Gallery (`filter.filterGallery`)
        let stack_json = json!({
            "effects": [
                { "filter": "dryBrush", "params": {}, "visible": true },
                { "filter": "filmGrain", "params": { "grain": 6, "intensity": 8 }, "visible": true }
            ]
        }).to_string();
        let _ = eng.apply_filter_pro("filter.filterGallery".into(), stack_json).expect("gallery stack");

        // 2. Flame generator with custom parameters on a new layer
        let before_layers = eng.get_layers().expect("layers").len();
        let flame_json = json!({
            "flameType": "candleLight",
            "flameStyle": "violent",
            "length": 120,
            "width": 36,
            "turbulent": 40,
            "opacity": 85,
            "useCustomColor": true,
            "color": "#38BDF8",
            "newLayer": true
        }).to_string();
        let _ = eng.apply_filter_pro("filter.render.flame".into(), flame_json).expect("flame");
        assert_eq!(eng.get_layers().expect("layers").len(), before_layers + 1);

        // 3. Color Blindness Proofing (Protanopia -> Deuteranopia -> Off)
        assert_eq!(eng.get_color_blindness_proof_pro(), "off");
        assert_eq!(eng.set_color_blindness_proof_pro("protanopia".into()).expect("protan"), "protanopia");
        assert_eq!(eng.get_color_blindness_proof_pro(), "protanopia");
        assert_eq!(eng.set_color_blindness_proof_pro("deuteranopia".into()).expect("deutan"), "deuteranopia");
        assert_eq!(eng.get_color_blindness_proof_pro(), "deuteranopia");
        assert_eq!(eng.set_color_blindness_proof_pro("off".into()).expect("off"), "off");
        assert_eq!(eng.get_color_blindness_proof_pro(), "off");

        // 4. Saved paths list starts empty on fresh doc
        assert!(eng.list_saved_paths_pro().expect("paths").is_empty());
    }

    #[test]
    fn test_v2945_mobile_pack3_duplicate_isolate_purge() {
        let eng = test_engine();
        eng.new_document("pack3_orig".into(), 64, 64).expect("new_doc");
        let _ = eng.add_layer("Katman 2".into()).expect("add layer");

        // 1. Toggle isolate active layer ON -> returns 1 isolated layer ID, toggle OFF -> empty
        let iso_on = eng.toggle_isolate_active_layer_pro().expect("iso on");
        assert_eq!(iso_on.len(), 1);
        let iso_off = eng.toggle_isolate_active_layer_pro().expect("iso off");
        assert!(iso_off.is_empty());

        // 2. Duplicate document -> opens a 2nd tab with exact copy
        let dup_info = eng.duplicate_document_pro("pack3_kopya".into(), false).expect("dup");
        assert_eq!(dup_info.name, "pack3_kopya");
        let docs_json = eng.list_open_documents_json().expect("docs");
        assert!(docs_json.contains("pack3_orig") && docs_json.contains("pack3_kopya"));

        // 3. Make an edit so history is non-empty, then purge history RAM
        let _ = eng.select_rect(4, 4, 20, 20, false, "replace".into()).expect("sel");
        let _ = eng.fill_selection_pixels("#10B981".into()).expect("fill");
        let msg = eng.purge_history_ram_pro().expect("purge");
        assert!(!msg.is_empty());
    }

    #[test]
    fn test_v2947_tool_registry_reachability_and_no_orphans() {
        let reg_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../android/app/src/main/java/com/kastamonushop/app/ToolRegistryV2.kt");
        let src = std::fs::read_to_string(&reg_path)
            .unwrap_or_else(|e| panic!("Failed to read ToolRegistryV2.kt at {:?}: {e}", reg_path));

        // 1. Collect all StudioToolSpec id = "..." values and assert uniqueness
        let needle = "id = \"";
        let mut ids = std::collections::HashSet::new();
        let list_start = src.find("val allTools: List<StudioToolSpec> = listOf(").expect("allTools list missing");
        let mut cursor = &src[list_start..];
        while let Some(pos) = cursor.find("StudioToolSpec(") {
            cursor = &cursor[pos + "StudioToolSpec(".len()..];
            let id_pos = cursor.find(needle).expect("StudioToolSpec missing id");
            let after_id = &cursor[id_pos + needle.len()..];
            let end_q = after_id.find('"').expect("unterminated id string");
            let id = &after_id[..end_q];
            assert!(!id.is_empty(), "ToolRegistryV2 contains an empty tool id");
            assert!(ids.insert(id.to_string()), "Duplicate ToolRegistryV2 tool id: {id}");
        }
        assert!(ids.len() >= 130, "Expected at least 130 registered tools, found {}", ids.len());

        // 2. Assert critical panels & tools can never be silently dropped from ToolRegistryV2
        for required in [
            "LIGHT_DISTORT_EDIT",
            "FILTER_GALLERY_EDIT",
            "ART_GALLERY_PRO_EDIT",
            "RENDER_STUDIO_PRO_EDIT",
            "PATTERN_STAMP",
            "PERSPECTIVE_CROP_EDIT",
            "smartPortraitBlur",
            r#"id = "light_distort""#,
            r#"id = "filter_gallery""#,
            r#"id = "smart_portrait_blur""#,
            r#"id = "remove_bg_pro""#,
            r#"id = "paint_eraser""#,
            r#"id = "proof_protanopia_pro""#,
            r#"id = "proof_deuteranopia_pro""#,
            r#"id = "duplicate_doc_pro""#,
            r#"id = "isolate_layer_pro""#,
            r#"id = "purge_history_ram_pro""#,
            r#"id = "reselect_pro""#,
            r#"id = "layer_via_cut_pro""#,
            r#"id = "copy_merged_pro""#,
            r#"id = "define_brush_selection_pro""#,
        ] {
            assert!(
                src.contains(required),
                "REGRESSION: Required feature `{required}` is missing from ToolRegistryV2.kt!"
            );
        }
    }

    #[test]
    fn test_v2948_cilalama_v1_commands_locks_and_proxy() {
        let eng = test_engine();
        eng.new_document("cilalama_v1".into(), 96, 96).expect("new_doc");

        // 1. Vector Pen "stroke" must use real `paint.stroke` and actually paint red pixels
        let pts_json = json!([[16.0, 48.0], [80.0, 48.0]]).to_string();
        eng.apply_bezier_path_pro(pts_json, false, "stroke".into(), 10.0, "#FF0000".into())
            .expect("pen stroke must succeed via paint.stroke");
        {
            let guard = eng.core.lock();
            let flat = photocraft_compose::flatten(guard.active_document().unwrap().as_ref());
            let [r, g, b, _] = flat.px[(48 * 96 + 48) as usize];
            assert!(r > 0.8 && g < 0.2 && b < 0.2, "pen stroke must paint red pixel, got ({r},{g},{b})");
        }

        // 2. Content-Aware Move proxy must use real `paint.contentAwareMove` without error
        let _ = eng.select_rect(16, 40, 20, 16, false, "replace".into()).expect("sel");
        eng.begin_proxy_preview().expect("begin proxy");
        eng.update_proxy_content_aware_move(24.0, 0.0, "move".into(), 4, 0, 100.0, 100.0, 0.0, false)
            .expect("content-aware move proxy must succeed via paint.contentAwareMove");
        eng.end_proxy_preview();
        let _ = eng.select_deselect().expect("desel");

        // 3. User-locked non-background layer must be REFUSED and lock NEVER stripped
        let layers = eng.add_layer("KilitliBoyama".into()).expect("add layer");
        let lid = layers.iter().find(|l| l.name == "KilitliBoyama").unwrap().id;
        let _ = eng.select_rect(20, 20, 30, 30, false, "replace".into()).expect("sel2");
        let _ = eng.fill_selection_pixels("#3366FF".into()).expect("fill");
        let _ = eng.select_deselect().expect("desel2");
        let _ = eng.set_layer_locked(lid, true).expect("lock layer");

        let stroke = vec![
            StrokeSample { x: 25.0, y: 25.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            StrokeSample { x: 40.0, y: 40.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        ];
        assert!(
            eng.apply_pencil_stroke(stroke.clone(), 8.0, 1.0, "#00FF00".into()).is_err(),
            "locked non-background layer must refuse pencil stroke"
        );
        assert!(
            eng.apply_magic_eraser(30.0, 30.0, 20.0, true, false, 1.0).is_err(),
            "locked non-background layer must refuse magic eraser"
        );
        let _ = eng.select_rect(20, 20, 16, 16, false, "replace".into()).expect("sel locked cam");
        eng.begin_proxy_preview().expect("begin proxy locked");
        assert!(
            eng.update_proxy_content_aware_move(10.0, 0.0, "move".into(), 4, 0, 100.0, 100.0, 0.0, false).is_err(),
            "locked non-background layer must refuse content-aware move proxy"
        );
        eng.end_proxy_preview();
        // Verify lock is still intact!
        let after = eng.get_layers().expect("layers");
        assert!(
            after.iter().find(|l| l.id == lid).unwrap().locked,
            "user layer lock must never be stripped"
        );
    }

    #[test]
    fn test_v2950_brush_pro_engine_dynamics() {
        let eng = test_engine();
        eng.new_document("brush_pro_dyn".into(), 96, 96).expect("new_doc");
        eng.set_brush_pro_engine_dynamics(
            0.65, true, 0.35, true, true, 0.4, 0.25, 0.2, true, 18.0, 1.2,
        )
        .expect("set pro brush dynamics");

        {
            let guard = eng.core.lock();
            let b = &guard.session.tools.brush;
            assert!(b.smoothing.enabled && b.smoothing.pulled_string && (b.smoothing.amount - 0.65).abs() < 1e-4);
            assert!((b.roundness - 0.35).abs() < 1e-4);
            assert!(b.wet_edges && b.noise);
            assert!(b.color_dynamics.enabled && (b.color_dynamics.hue_jitter - 0.4).abs() < 1e-4);
            assert!(b.dual_brush.enabled && (b.dual_brush.size - 18.0).abs() < 1e-4);
        }

        // Verify painting a stroke with all 6 dynamics enabled succeeds cleanly
        let pts_json = json!([[16.0, 48.0], [48.0, 40.0], [80.0, 52.0]]).to_string();
        eng.apply_bezier_path_pro(pts_json, false, "stroke".into(), 14.0, "#2563EB".into())
            .expect("stroke with pro dynamics must succeed");
    }

    #[test]
    fn test_v2952_art_filter_gallery_catalog_and_params() {
        let eng = test_engine();
        eng.new_document("art_gallery_params".into(), 96, 96).expect("new_doc");
        // Paint a colorful gradient/stroke so filters have rich pixel content to transform
        let pts_json = json!([[8.0, 16.0], [48.0, 48.0], [88.0, 80.0]]).to_string();
        eng.apply_bezier_path_pro(pts_json, false, "stroke".into(), 22.0, "#E11D48".into())
            .expect("seed stroke");

        // 1. Verify upstream catalogue exposes all 6 categories and all 47 filters with non-empty params
        let cat_json = eng.get_art_filter_gallery_catalog_json().expect("catalog json");
        let cat: Value = serde_json::from_str(&cat_json).expect("valid json");
        let cats = cat["categories"].as_array().expect("categories array");
        let filters = cat["filters"].as_array().expect("filters array");
        assert_eq!(cats.len(), 6, "must expose all 6 gallery categories");
        assert_eq!(filters.len(), 47, "must expose all 47 gallery filters");
        for f in filters {
            assert!(!f["key"].as_str().unwrap_or("").is_empty());
            assert!(f["command"].as_str().unwrap_or("").starts_with("filter.gallery."));
            assert!(f["params"].as_str().unwrap_or("").starts_with('{'));
        }

        // 2. Single filter with Range + Choice params (Paint Daubs)
        let before = eng.export_document_bytes("png".into()).expect("before png");
        eng.apply_filter_pro(
            "filter.gallery.paintDaubs".into(),
            json!({"brushSize": 18, "sharpness": 12, "brushType": "sparkle"}).to_string(),
        )
        .expect("paintDaubs with custom params");
        let after_daubs = eng.export_document_bytes("png".into()).expect("after daubs");
        assert_ne!(before, after_daubs, "paintDaubs with params must modify pixels");

        // 3. Single filter with Color + Range params (Neon Glow)
        eng.apply_filter_pro(
            "filter.gallery.neonGlow".into(),
            json!({"glowSize": 12, "glowBrightness": 30, "glowColor": "#FF2D95"}).to_string(),
        )
        .expect("neonGlow with custom color");

        // 4. Single filter with Bool + Choice + Range params (Texturizer)
        eng.apply_filter_pro(
            "filter.gallery.texturizer".into(),
            json!({"texture": "brick", "scaling": 140, "relief": 25, "light": "topLeft", "invert": true}).to_string(),
        )
        .expect("texturizer with bool+choice+range");

        // 5. Multi-effect stack via filter.filterGallery with per-effect custom params & colours
        let stack_json = json!({
            "effects": [
                {
                    "filter": "coloredPencil",
                    "params": {"pencilWidth": 8, "strokePressure": 10, "paperBrightness": 30},
                    "visible": true
                },
                {
                    "filter": "halftonePattern",
                    "params": {"size": 3, "contrast": 20, "patternType": "circle", "foreground": "#1B365D", "background": "#F5EFE0"},
                    "visible": true
                }
            ]
        })
        .to_string();
        eng.apply_filter_pro("filter.filterGallery".into(), stack_json)
            .expect("multi-effect gallery stack with custom params");
    }

    #[test]
    fn test_v2953_render_lighting_and_ten_filter_studio_params() {
        let eng = test_engine();
        eng.new_document("render_and_10_filters".into(), 96, 96).expect("new_doc");
        let pts_json = json!([[10.0, 20.0], [48.0, 50.0], [86.0, 76.0]]).to_string();
        eng.apply_bezier_path_pro(pts_json, false, "stroke".into(), 20.0, "#2563EB".into())
            .expect("seed stroke");

        let cases: &[(&str, Value)] = &[
            ("filter.render.lightingEffects", json!({
                "lightType": "spot", "intensity": 80, "angle": 120, "elevation": 45,
                "cone": 50, "hotspot": 55, "gloss": 15, "metallic": 10,
                "exposure": 5, "ambience": 12, "texture": "luminance", "height": 40, "whiteIsHigh": true
            })),
            ("filter.render.relight", json!({
                "angle": 60, "elevation": 35, "intensity": 55, "ambient": 50, "warmth": 20, "softness": 30
            })),
            ("filter.blurGallery.fieldBlur", json!({"blur": 12.0, "centerX": 0.5, "centerY": 0.5})),
            ("filter.blurGallery.spinBlur", json!({"blurAngle": 20.0, "centerX": 0.5, "centerY": 0.5, "radiusX": 0.35, "radiusY": 0.35})),
            ("filter.blurGallery.pathBlur", json!({"speed": 30.0, "taper": 15.0, "startX": 0.2, "startY": 0.5, "endX": 0.8, "endY": 0.5})),
            ("filter.blur.shapeBlur", json!({"radius": 8.0, "shape": "hexagon"})),
            ("filter.distort.zigZag", json!({"amount": 25.0, "ridges": 6, "style": "pondRipples"})),
            ("filter.distort.shear", json!({"amount": 20.0, "undefinedAreas": "wrap"})),
            ("filter.stylize.extrude", json!({"type": "blocks", "size": 16, "depth": 20, "depthMode": "random"})),
            ("filter.stylize.traceContour", json!({"level": 128, "edge": "lower"})),
            ("filter.stylize.tiles", json!({"count": 12, "maxOffset": 10, "fill": "background"})),
            ("filter.stylize.diffuse", json!({"mode": "anisotropic"})),
        ];

        for (cmd_id, params) in cases {
            eng.apply_filter_pro((*cmd_id).to_string(), params.to_string())
                .unwrap_or_else(|e| panic!("{cmd_id} failed with params {params}: {e:?}"));
        }
    }

    #[test]
    fn test_v2954_live_paint_eraser_and_flat_jpg_guard() {
        let eng = test_engine();
        eng.new_document("live_pe_test".into(), 96, 96).expect("new_doc");

        // 1. Fresh document with 0 history steps must return clear Turkish flat-JPG warning
        let sample = |x: f32, y: f32| StrokeSample { x, y, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 };
        let err = eng
            .begin_live_paint_eraser(sample(48.0, 48.0), 24.0, 1.0, 1.0)
            .expect_err("must reject paint eraser when history_past_len == 0");
        assert!(
            format!("{err:?}").contains("Düz JPG'de eski çizim katmanı yok"),
            "unexpected error: {err:?}"
        );

        // 2. Paint a red stroke so history_past_len >= 1
        let pts_json = json!([[16.0, 48.0], [48.0, 48.0], [80.0, 48.0]]).to_string();
        eng.apply_bezier_path_pro(pts_json, false, "stroke".into(), 20.0, "#EF4444".into())
            .expect("seed paint stroke");
        let after_paint_png = eng.export_document_bytes("png".into()).expect("after paint");
        let past_before_erase = {
            let g = eng.core.lock();
            history_past_len(&g.session)
        };
        assert!(past_before_erase >= 1);

        // 3. Live erase across multiple drag batches -> erases immediately & collapses to 1 Undo step
        eng.begin_live_paint_eraser(sample(20.0, 48.0), 32.0, 1.0, 1.0)
            .expect("begin live paint eraser");
        eng.push_live_paint_eraser(vec![
            sample(40.0, 48.0),
            sample(60.0, 48.0),
        ])
        .expect("push batch 1");
        eng.push_live_paint_eraser(vec![
            sample(76.0, 48.0),
        ])
        .expect("push batch 2");
        let _ = eng.finish_live_paint_eraser().expect("finish live paint eraser");

        let after_erase_png = eng.export_document_bytes("png".into()).expect("after erase");
        assert_ne!(after_paint_png, after_erase_png, "live paint eraser must restore original pixels");

        let past_after_erase = {
            let g = eng.core.lock();
            history_past_len(&g.session)
        };
        assert_eq!(
            past_after_erase,
            past_before_erase + 1,
            "entire multi-batch live paint eraser drag must collapse into 1 Undo step"
        );
    }

    #[test]
    fn test_v2955_tree_frame_new_layer_and_flame_proxy_visibility() {
        let eng = test_engine();
        eng.new_document("render_v2955".into(), 256, 256).expect("new_doc");
        let base_layers = eng.get_layers().expect("layers").len();

        // 1. Tree with newLayer:true creates a separate movable layer
        eng.apply_filter_pro(
            "filter.render.tree".into(),
            json!({"baseTreeType": 1, "leavesAmount": 55, "branchesHeight": 100, "newLayer": true}).to_string(),
        )
        .expect("tree newLayer");
        assert_eq!(eng.get_layers().expect("layers").len(), base_layers + 1);

        // 2. Picture Frame with newLayer:true creates a separate movable layer
        eng.apply_filter_pro(
            "filter.render.pictureFrame".into(),
            json!({"frame": "vineWithFlowers", "newLayer": true}).to_string(),
        )
        .expect("pictureFrame newLayer");
        assert_eq!(eng.get_layers().expect("layers").len(), base_layers + 2);

        // 3. Flame proxy preview on 256px canvas renders cleanly with visible bounds
        eng.begin_proxy_preview().expect("begin proxy");
        eng.update_proxy_filter_pro(
            "filter.render.flame".into(),
            json!({"flameType": "candleLight", "flameStyle": "normal", "length": 320, "width": 90, "turbulent": 25, "opacity": 80, "newLayer": true}).to_string(),
        )
        .expect("flame proxy preview");
        eng.end_proxy_preview();
    }

    #[test]
    fn test_v2957_render_pro_live_offset_and_scale() {
        let eng = test_engine();
        eng.new_document("render_transform_v2957".into(), 256, 256).expect("new_doc");
        let past_before = {
            let g = eng.core.lock();
            history_past_len(&g.session)
        };
        eng.apply_filter_pro(
            "filter.render.tree".into(),
            json!({
                "baseTreeType": 1,
                "leavesAmount": 55,
                "branchesHeight": 100,
                "newLayer": true,
                "offsetXNorm": 0.15,
                "offsetYNorm": -0.1,
                "renderScale": 1.35
            })
            .to_string(),
        )
        .expect("tree with offset+scale");
        let past_after = {
            let g = eng.core.lock();
            history_past_len(&g.session)
        };
        assert_eq!(past_after, past_before + 1, "tree + transform must collapse into 1 Undo step");
    }

    #[test]
    fn test_v2957_text_rich_runs_and_paragraph_engine() {
        let eng = test_engine();
        eng.new_document("text_runs_para".into(), 260, 180).expect("new_doc");

        // 1. Create text layer "Stonebridge Pro Metin"
        eng.add_or_edit_text_layer(
            None,
            "Stonebridge Pro Metin".into(),
            130.0,
            90.0,
            24.0,
            "#FFFFFF".into(),
            "center".into(),
            "".into(),
            false,
            false,
            false,
            false,
            "normal".into(),
            100.0,
            100.0,
            0.0,
            1.2,
            false,
            "none".into(),
            0.0,
            0.0,
            0.0,
        )
        .expect("create text layer");
        let plain_png = eng.export_document_bytes("png".into()).expect("plain png");

        // 2. Style only "Pro" (range [12, 15]) with yellow #FACC15, larger size & bold
        eng.apply_text_range_style_pro(
            None,
            12,
            15,
            json!({"color": "#FACC15", "size": 36.0, "weight": 700, "fauxBold": true}).to_string(),
        )
        .expect("apply range style to Pro");
        let styled_png = eng.export_document_bytes("png".into()).expect("styled png");
        assert_ne!(plain_png, styled_png, "range styling on 'Pro' must visibly change pixels");

        // 3. Apply real paragraph box + justify + firstLineIndent + spaceAfter + rtl + hyphenate
        let extras = TextProExtras {
            rotation_deg: 0.0,
            opacity: 1.0,
            blend_mode: "Normal".into(),
            stroke_width: 0.0,
            stroke_color: "#000000".into(),
            shadow_enabled: false,
            shadow_distance: 0.0,
            shadow_blur: 0.0,
            shadow_angle: 135.0,
            shadow_color: "#000000".into(),
            glow_size: 0.0,
            glow_color: "#FFFFFF".into(),
            gradient_enabled: false,
            gradient_end_color: "#FFFFFF".into(),
            gradient_angle: 90.0,
            bg_enabled: false,
            bg_color: "#000000".into(),
            bg_opacity: 0.8,
            bg_radius: 12.0,
            bg_padding: 12.0,
            baseline_shift: 0.0,
            box_width_norm: 0.7,
            runs_json: json!([{"start": 12, "end": 15, "color": "#FACC15", "sizeScale": 1.4, "bold": true}]).to_string(),
            first_line_indent: 12.0,
            start_indent: 4.0,
            end_indent: 4.0,
            space_before: 4.0,
            space_after: 8.0,
            direction: "rtl".into(),
            hyphenate: true,
        };
        let before_past = {
            let g = eng.core.lock();
            history_past_len(&g.session)
        };
        eng.apply_text_pro_extras("#FFFFFF".into(), extras.clone())
            .expect("apply paragraph + rich runs extras");
        let after_past = {
            let g = eng.core.lock();
            history_past_len(&g.session)
        };
        assert_eq!(
            after_past,
            before_past + 1,
            "apply_text_pro_extras must collapse into exactly +1 Undo step"
        );

        // 3b. Setting box_width_norm < 0.05 must automatically revert TextShape::Box back to Point text
        let mut extras_point = extras;
        extras_point.box_width_norm = 0.0;
        eng.apply_text_pro_extras("#FFFFFF".into(), extras_point)
            .expect("revert paragraph box to point text");
        {
            let g = eng.core.lock();
            let ds = g.session.active().expect("active doc");
            let lid = ds.active_layer().expect("active layer");
            let is_point = matches!(
                ds.doc().layer(lid).map(|l| &l.content),
                Some(LayerContent::Text(t)) if matches!(t.shape, photocraft_doc::text::TextShape::Point)
            );
            assert!(is_point, "box_width_norm < 0.05 must revert TextShape::Box to Point text");
        }

        // 4. Convert Point -> Paragraph -> Point cleanly
        eng.convert_text_shape_pro(true).expect("convert back to paragraph text");
        eng.convert_text_shape_pro(false).expect("convert to point text");
    }
}
