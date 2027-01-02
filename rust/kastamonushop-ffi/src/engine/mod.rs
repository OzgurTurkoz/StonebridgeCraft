//! StonebridgeCraft FFI Engine — modularized facade over PhotoCraft core.

mod types;
mod helpers;
mod proxy;
mod adjustments;
mod filters;
mod filters_pro;
mod brush_live;
mod brush_paint;
mod brush_retouch;
pub mod paint_pro;
mod quick_select_roi;
mod warp_liquify;
mod layers;
mod layers_pro;
mod text_ops;
mod text_vector;
mod vector_shapes;
mod vector_pro;
mod selection;
mod document_io;
mod ai_pro;
#[cfg(test)]
mod tests;

pub use paint_pro::{ImpastoConfig, LiveStrokeSummary, PaintStrokeFeelConfig, PaintTelemetrySnapshot, PerspectiveGuideConfig, QuickShapeResult, SwatchGroupSummary, VanishingPoint};
pub use types::{
    AbrBrushSummary, AiLayerRasterInput, AutoLevelsResult, CafSamplingStrokeInput, CameraRawPresetValues,
    DocumentInfo, EngineError, GalleryFilterMeta, GalleryParamMeta, GalleryThumbEntry, HistogramData, HistoryPanelData, HistorySnapshotItem,
    HistoryStateItem, LayerBounds, LayerBoundsEntry, LayerSummary, LayerThumbnail,
    LiquifyHistoryState, PuppetPinPoint, SampledColorInfo, SelectionBounds, SmartFilterItem,
    DetectedFace, StrokeSample, TextLayerStyle, TextProExtras, VectorscopeData,
};

use std::sync::Arc;
use parking_lot::Mutex;
use photocraft_color::{ColorMode, PixelFormat, SampleType};
use photocraft_doc::{Document, Layer, LayerContent, LayerId};
use photocraft_engine::Session;
use photocraft_geom::Rect;
use photocraft_raster::Surface;
use serde_json::json;
use self::types::{ActiveLiquifySession, ActiveLiveClone, ActiveLiveDab, ActiveLiveMixer, ActiveLivePaintEraser, ActiveLiveStroke, CachedPuppetState, CachedRefineEdgeState, CachedWideAngleState, LiveAdjustmentSession, LiveFilterSession, ProxyPreviewSession, RadialSymmetryConfig};
use self::helpers::unlock_initial_background_layer;
use self::proxy::CachedProxyBase;

pub(crate) struct EngineCore {
    pub session: Session,
    pub render_generation: u64,
    pub selection_generation: u64,
    pub pending_dirty: Option<Rect>,
    pub force_full_redraw: bool,
    pub(super) live_stroke: Option<ActiveLiveStroke>,
    pub(super) live_dab: Option<ActiveLiveDab>,
    pub(super) live_clone: Option<ActiveLiveClone>,
    pub(super) live_mixer: Option<ActiveLiveMixer>,
    pub(super) live_paint_eraser: Option<ActiveLivePaintEraser>,
    pub(super) custom_brush_spacing: bool,
    pub(super) live_adjustment: Option<LiveAdjustmentSession>,
    pub(super) live_filter: Option<LiveFilterSession>,
    pub(super) proxy_preview: Option<ProxyPreviewSession>,
    pub(crate) cached_puppet: Option<CachedPuppetState>,
    pub(crate) cached_wide_angle: Option<CachedWideAngleState>,
    pub(crate) fs_blur_cache: Option<(u32, Surface)>,
    pub(crate) proxy_adj_cache: Option<(String, Option<LayerId>, bool, LayerId)>,
    pub(crate) cached_refine_edge: Option<CachedRefineEdgeState>,
    pub(crate) cached_filter_thumb_base: Option<(u64, u32, Arc<Document>)>,
    pub(super) cached_proxy_base: Option<CachedProxyBase>,
    pub proxy_max_dim: u32,
    pub copied_effects: Option<photocraft_doc::Effects>,
    pub(super) live_liquify: Option<ActiveLiquifySession>,
    pub(super) transform_hidden_layer: Option<LayerId>,
    pub(super) original_snapshot: Option<Arc<Document>>,
    pub(super) compare_original: bool,
    pub(super) mask_paint_mode: bool,
    pub(super) mask_view_mode: Option<String>,
    pub(super) radial_symmetry: Option<RadialSymmetryConfig>,
    pub effect_target_all_layers: bool,
    pub live_text_bounds_doc: Option<LayerBounds>,
    pub live_text_preview_thumb: Option<LayerThumbnail>,
    pub live_text_proxy_layer_id: Option<u64>,
    pub live_text_bg_proxy_layer_id: Option<u64>,
    pub live_text_hidden_in_proxy: bool,
    pub(super) ai_matte_before_past: Option<(usize, String)>,
    pub(crate) gpu_stroke_overlay: Option<paint_pro::gpu_brush::ActiveGpuStrokeOverlay>,
    pub(crate) stroke_feel: paint_pro::stroke_dynamics::PaintStrokeFeelConfig,
    pub(crate) brush_preview_cache: paint_pro::stroke_preview::BrushPreviewCache,
    pub(crate) stroke_layer: paint_pro::stroke_layer::NonDestructiveStrokeLayer,
    pub(crate) impasto: paint_pro::impasto::ImpastoSurface,
    pub(crate) perspective_guide: paint_pro::perspective_guide::PerspectiveGuideConfig,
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
            let _ = photocraft_raster::memory::refresh();
            photocraft_compose::set_effect_cache_budget(64 << 20);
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
        unlock_initial_background_layer(&mut session);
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
            cached_puppet: None,
            cached_wide_angle: None,
            fs_blur_cache: None,
            proxy_adj_cache: None,
            cached_refine_edge: None,
            cached_filter_thumb_base: None,
            cached_proxy_base: None,
            proxy_max_dim: 1280,
            copied_effects: None,
            live_liquify: None,
            transform_hidden_layer: None,
            original_snapshot: initial_snapshot,
            compare_original: false,
            mask_paint_mode: false,
            mask_view_mode: None,
            radial_symmetry: None,
            effect_target_all_layers: false,
            live_text_bounds_doc: None,
            live_text_preview_thumb: None,
            live_text_proxy_layer_id: None,
            live_text_bg_proxy_layer_id: None,
            live_text_hidden_in_proxy: false,
            ai_matte_before_past: None,
            gpu_stroke_overlay: None,
            stroke_feel: paint_pro::stroke_dynamics::PaintStrokeFeelConfig::default(),
            brush_preview_cache: paint_pro::stroke_preview::BrushPreviewCache::new(),
            stroke_layer: paint_pro::stroke_layer::NonDestructiveStrokeLayer::default(),
            impasto: paint_pro::impasto::ImpastoSurface::default(),
            perspective_guide: paint_pro::perspective_guide::PerspectiveGuideConfig::default(),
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
        if let Some(active_eraser) = &self.live_paint_eraser {
            return Some(Arc::clone(&active_eraser.live.doc));
        }
        self.session.active().map(|ds| Arc::clone(ds.doc()))
    }

    pub fn active_document_and_display_size(&self) -> Option<(Arc<Document>, (u32, u32))> {
        if let Some(liq) = &self.live_liquify {
            return Some((Arc::clone(&liq.preview_doc), liq.real_size));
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
            if let Some(l) = cloned.layer_mut(hid) {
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

    pub(crate) fn clear_proxy_preview(&mut self) -> bool {
        let had = self.proxy_preview.take().is_some();
        self.cached_puppet = None;
        self.cached_wide_angle = None;
        self.fs_blur_cache = None;
        self.proxy_adj_cache = None;
        self.cached_refine_edge = None;
        had
    }

    pub(crate) fn clear_all_live_sessions(&mut self) {
        self.live_stroke = None;
        self.live_dab = None;
        self.live_clone = None;
        self.live_mixer = None;
        self.live_paint_eraser = None;
        self.live_liquify = None;
        self.live_adjustment = None;
        self.live_filter = None;
        self.cached_filter_thumb_base = None;
        self.clear_proxy_preview();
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
        self.cached_proxy_base = None;
        self.force_full_redraw = true;
        self.pending_dirty = None;
        self.render_generation = self.render_generation.wrapping_add(1);
        if self.session.active().is_some_and(|ds| ds.doc().quick_mask.is_some()) {
            self.selection_generation = self.selection_generation.wrapping_add(1);
        }
    }

    pub fn mark_proxy_frame_dirty(&mut self) {
        self.force_full_redraw = true;
        self.pending_dirty = None;
        self.render_generation = self.render_generation.wrapping_add(1);
        if let Some(ref mut c) = self.cached_proxy_base {
            c.render_generation = self.render_generation;
        }
        if self.session.active().is_some_and(|ds| ds.doc().quick_mask.is_some()) {
            self.selection_generation = self.selection_generation.wrapping_add(1);
            if let Some(ref mut c) = self.cached_proxy_base {
                c.selection_generation = self.selection_generation;
            }
        }
    }

    pub fn mark_region_dirty(&mut self, rect: Rect) {
        self.cached_proxy_base = None;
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

pub(super) struct ProgressResetGuard<'a>(&'a std::sync::atomic::AtomicU32);

impl Drop for ProgressResetGuard<'_> {
    fn drop(&mut self) {
        self.0.store(0, std::sync::atomic::Ordering::Relaxed);
    }
}

#[derive(uniffi::Object)]
pub struct KastamonuEngine {
    pub(super) core: Arc<Mutex<EngineCore>>,
    cancel_requested: Arc<std::sync::atomic::AtomicBool>,
    progress_permille: Arc<std::sync::atomic::AtomicU32>,
    pub(super) cas_preview_gen: Arc<std::sync::atomic::AtomicU64>,
}

impl KastamonuEngine {
    pub(crate) fn from_shared(core: Arc<Mutex<EngineCore>>) -> Self {
        Self {
            core,
            cancel_requested: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            progress_permille: Arc::new(std::sync::atomic::AtomicU32::new(0)),
            cas_preview_gen: Arc::new(std::sync::atomic::AtomicU64::new(0)),
        }
    }

    pub(super) fn start_progress_scope(&self) -> ProgressResetGuard<'_> {
        self.progress_permille.store(0, std::sync::atomic::Ordering::Relaxed);
        ProgressResetGuard(&self.progress_permille)
    }

    pub(super) fn set_progress_permille(&self, val: u32) {
        self.progress_permille
            .store(val.min(1000), std::sync::atomic::Ordering::Relaxed);
    }
}

#[uniffi::export]
impl KastamonuEngine {
    pub fn get_progress_permille(&self) -> u32 {
        self.progress_permille
            .load(std::sync::atomic::Ordering::Relaxed)
            .min(1000)
    }
}
