use std::sync::Arc;
use photocraft_doc::{Document, LayerContent, LayerId};
use photocraft_engine::brush_cmds::LiveStroke;
use photocraft_engine::brush_cmds::mixer_live::LiveMixer;
use photocraft_engine::retouch_cmds::{LiveDab, LiveRetouch};
use photocraft_engine::Session;
use photocraft_geom::Rect;
use photocraft_raster::Surface;
use photocraft_algo::liquify::{LiquifyField, LiquifyStroke, ProxyImage as LiquifyProxyImage};
use photocraft_algo::puppet::PuppetSolver;
use photocraft_algo::wideangle::WideMesh;
use serde_json::Value;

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
    pub is_adjustment: bool,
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
    pub blend_mode: String,
    pub params_json: String,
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

#[derive(Clone, Debug, uniffi::Record)]
pub struct LayerBounds {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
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
    pub oriented_cx: f32,
    pub oriented_cy: f32,
    pub oriented_w: f32,
    pub oriented_h: f32,
    pub rot_deg: f32,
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
    pub extras: TextProExtras,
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
    pub weight: u32,
    pub faux_bold: bool,
    pub faux_italic: bool,
    pub baseline_mode: String,
    pub kerning_mode: String,
    pub anti_alias: String,
    pub variations_json: String,
}

impl Default for TextProExtras {
    fn default() -> Self {
        Self {
            rotation_deg: 0.0,
            opacity: 1.0,
            blend_mode: "Normal".into(),
            stroke_width: 0.0,
            stroke_color: "#000000".into(),
            shadow_enabled: false,
            shadow_distance: 4.0,
            shadow_blur: 6.0,
            shadow_angle: 135.0,
            shadow_color: "#000000".into(),
            glow_size: 0.0,
            glow_color: "#FFFFFF".into(),
            gradient_enabled: false,
            gradient_end_color: "#FFFFFF".into(),
            gradient_angle: 90.0,
            bg_enabled: false,
            bg_color: "#000000".into(),
            bg_opacity: 0.75,
            bg_radius: 12.0,
            bg_padding: 16.0,
            baseline_shift: 0.0,
            box_width_norm: 0.0,
            runs_json: String::new(),
            first_line_indent: 0.0,
            start_indent: 0.0,
            end_indent: 0.0,
            space_before: 0.0,
            space_after: 0.0,
            direction: "ltr".into(),
            hyphenate: false,
            weight: 400,
            faux_bold: false,
            faux_italic: false,
            baseline_mode: "normal".into(),
            kerning_mode: "metrics".into(),
            anti_alias: "sharp".into(),
            variations_json: String::new(),
        }
    }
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
    #[uniffi(default = 0.0)]
    pub twist: f32,
    #[uniffi(default = 0.0)]
    pub time_ms: f64,
}

pub(super) struct ActiveLiveStroke {
    pub(super) live: LiveStroke,
    pub(super) points_json: Vec<Value>,
    pub(super) color_hex: String,
    pub(super) is_eraser: bool,
    pub(super) is_pencil: bool,
    pub(super) target_mask: bool,
    pub(super) size: f32,
    pub(super) smoother: crate::engine::paint_pro::smooth_ink::OnlineInkSmoother,
    pub(super) dynamics: crate::engine::paint_pro::stroke_dynamics::LiveStrokeDynamics,
    pub(super) raw_last_xy: (f32, f32),
    pub(super) guide_lock: crate::engine::paint_pro::perspective_guide::ActiveGuideLock,
}

pub(super) struct LiveAdjustmentSession {
    pub(super) layer_id: u64,
    pub(super) has_updated: bool,
}

pub(super) struct LiveFilterSession {
    pub(super) target_id: LayerId,
    pub(super) prev_active: Option<LayerId>,
    pub(super) was_locked: bool,
    pub(super) has_applied_preview: bool,
}

pub(super) struct ActiveLiveDab {
    pub(super) live: LiveDab,
    pub(super) cmd: String,
    pub(super) base_params: Value,
    pub(super) points_json: Vec<Value>,
    pub(super) target_id: LayerId,
    pub(super) prev_active: Option<LayerId>,
    pub(super) was_locked: bool,
}

pub(super) struct ActiveLiveClone {
    pub(super) live: LiveRetouch,
    pub(super) cmd: String,
    pub(super) base_params: Value,
    pub(super) points_json: Vec<Value>,
    pub(super) target_id: LayerId,
    pub(super) prev_active: Option<LayerId>,
    pub(super) was_locked: bool,
    pub(super) before_past_len: usize,
}

pub(super) struct ActiveLiveMixer {
    pub(super) live: LiveMixer,
    pub(super) target_id: LayerId,
    pub(super) prev_active: Option<LayerId>,
    pub(super) was_locked: bool,
}

pub(super) struct CasProxyBaseCache {
    pub(super) target_layer: Option<LayerId>,
    pub(super) all_layers: bool,
    pub(super) region: Rect,
    pub(super) work_w: usize,
    pub(super) work_h: usize,
    pub(super) work_rgba: Vec<f32>,
    pub(super) skin_mask_cache: Vec<f32>,
    pub(super) base_surf: Surface,
}

pub(super) struct ProxyPreviewSession {
    pub(super) session_uid: u64,
    pub(super) base_generation: u64,
    pub(super) base_doc: Arc<Document>,
    pub(super) session: Session,
    pub(super) scale: f32,
    pub(super) real_size: (u32, u32),
    pub(super) selection_only: bool,
    pub(super) tilt_base_rgba: Option<(usize, usize, Vec<[f32; 4]>)>,
    pub(super) clarity_blur_cache: Option<(usize, Vec<[f32; 4]>)>,
    pub(super) mesh_warp_base_cache: Option<(Option<LayerId>, bool, Surface)>,
    pub(super) camera_raw_base_px: Option<(u64, usize, usize, Arc<Vec<[f32; 4]>>)>,
    pub(super) cas_base_cache: Option<CasProxyBaseCache>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CachedPuppetKey {
    pub(crate) base_generation: u64,
    pub(crate) active_id: u64,
    pub(crate) all_layers: bool,
    pub(crate) proxy_size: (u32, u32),
    pub(crate) density_tag: u8,
    pub(crate) expansion_bits: u64,
    pub(crate) pin_src_bits: Vec<(u64, u64)>,
    pub(crate) fixed_rot: Vec<bool>,
}

pub(crate) struct CachedPuppetState {
    pub(crate) key: CachedPuppetKey,
    pub(crate) solver: PuppetSolver,
    pub(crate) base_surf: Surface,
    pub(crate) bounds: Rect,
    pub(crate) mask_surf: Option<Surface>,
    pub(crate) last_deformed: Option<Vec<[f64; 2]>>,
    pub(crate) proxy_target_layer_id: Option<LayerId>,
}

pub(crate) struct CachedWideAngleState {
    pub(crate) key_hash: u64,
    pub(crate) mesh: WideMesh,
    pub(crate) tris: Vec<[usize; 3]>,
    pub(crate) base_surf: Surface,
    pub(crate) bounds: Rect,
}

pub(crate) struct CachedRefineEdgeState {
    pub(crate) key_hash: u64,
    pub(crate) refined_doc: Arc<Document>,
}

pub(super) struct ActiveLiquifySession {
    pub(super) target_layer_id: LayerId,
    pub(super) all_layers: bool,
    pub(super) bounds: Rect,
    pub(super) cell: f64,
    pub(super) field: LiquifyField,
    pub(super) proxy: LiquifyProxyImage,
    pub(super) proxy_rgba: Vec<[u8; 4]>,
    pub(super) preview_doc: Arc<Document>,
    pub(super) real_size: (u32, u32),
    pub(super) last_point: Option<[f64; 3]>,
    pub(super) current_stroke: LiquifyStroke,
    pub(super) undo_stack: Vec<LiquifyField>,
    pub(super) redo_stack: Vec<LiquifyField>,
    pub(super) pin_edges: bool,
}

impl ActiveLiquifySession {
    pub(super) fn sync_proxy_rect_to_preview_doc(&mut self, r: [usize; 4]) {
        let [x0, y0, x1, y1] = [
            r[0].min(self.proxy.w),
            r[1].min(self.proxy.h),
            r[2].min(self.proxy.w),
            r[3].min(self.proxy.h),
        ];
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let Some(layer) = Arc::make_mut(&mut self.preview_doc).layer_mut(self.target_layer_id) else {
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

    pub(super) fn apply_pin_edges_if_enabled(&mut self) {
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

#[derive(Clone, Debug)]
pub(super) struct RadialSymmetryConfig {
    pub(super) is_mandala: bool,
    pub(super) center_x: f64,
    pub(super) center_y: f64,
    pub(super) rotation_deg: f64,
    pub(super) segments: u32,
}

pub(super) struct ActiveLivePaintEraser {
    pub(super) live: LiveRetouch,
    pub(super) base_params: Value,
    pub(super) points_json: Vec<Value>,
    pub(super) target_id: LayerId,
    pub(super) prev_active: Option<LayerId>,
    pub(super) was_locked: bool,
    pub(super) before_past_len: usize,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct GalleryParamMeta {
    pub key: String,
    pub kind: String,
    pub min_val: f32,
    pub max_val: f32,
    pub default_val: f32,
    pub choices: Vec<String>,
    pub default_bool: bool,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct GalleryFilterMeta {
    pub key: String,
    pub name: String,
    pub category: String,
    pub command_id: String,
    pub uses_foreground: bool,
    pub uses_background: bool,
    pub uses_glow_color: bool,
    pub params: Vec<GalleryParamMeta>,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct GalleryThumbEntry {
    pub key: String,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AiLayerRasterInput {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}


#[derive(uniffi::Record, Clone, Debug)]
pub struct VectorscopeData {
    pub hues: u32,
    pub saturations: u32,
    pub samples: u64,
    pub max_count: u32,
    pub counts: Vec<u32>,
}

#[derive(uniffi::Record, Clone, Debug)]
pub struct DetectedFace {
    pub score: f32,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub landmarks_xy: Vec<f32>,
}
