//! Isolated pro drawing engine extensions (Graphite-inspired).
//! Faz 2 (`smooth_ink`), Faz 3 (`gpu_kernel`, `gpu_brush`), and Faz 4
//! (`stroke_preview`, `quick_shape`, `reference_fill`, `stroke_dynamics`,
//! `shape_spline_draw`, `paint_pro_ffi`) live here without modifying or deleting
//! any code in `third_party/photocraft/crates/paint`.

pub mod gpu_brush;
pub mod gpu_kernel;
pub mod paint_pro_ffi;
pub mod quick_shape;
pub mod reference_fill;
pub mod shape_spline_draw;
pub mod smooth_ink;
pub mod stroke_dynamics;
pub mod stroke_preview;
pub mod telemetry;
pub mod impasto;
pub mod perspective_guide;
pub mod pigment_mix;
pub mod stroke_layer;
pub mod timelapse;
pub mod wal_recovery;

pub use quick_shape::QuickShapeResult;
pub use stroke_dynamics::PaintStrokeFeelConfig;
pub use impasto::ImpastoConfig;
pub use paint_pro_ffi::SwatchGroupSummary;
pub use perspective_guide::{PerspectiveGuideConfig, VanishingPoint};
pub use stroke_layer::LiveStrokeSummary;
pub use telemetry::PaintTelemetrySnapshot;

use super::types::StrokeSample;
use super::KastamonuEngine;

#[uniffi::export]
impl KastamonuEngine {
    /// Smooths raw stylus/finger stroke samples using Graphite's corner-preserving stabilizer
    /// while keeping pressure, tilt, twist, and timestamp channels intact.
    pub fn smooth_stroke_samples_pro(
        &self,
        samples: Vec<StrokeSample>,
        zoom: f32,
        strength: f32,
    ) -> Vec<StrokeSample> {
        smooth_ink::smooth_stroke_samples(&samples, zoom, strength)
    }

    /// Returns whether the currently configured brush is eligible for the wgpu 30
    /// analytical GPU brush path (pure round brush without custom tip/texture/wet/dual overrides).
    pub fn is_gpu_analytical_brush_eligible_pro(&self) -> bool {
        let guard = self.core.lock();
        let b = &guard.session.tools.brush;
        let is_round = matches!(*b.tip, photocraft_paint::TipShape::Round);
        let eligibility = gpu_brush::GpuBrushEligibility {
            is_round_analytical: is_round && !b.noise && !b.color_dynamics.enabled,
            has_custom_tip: !is_round,
            has_texture: b.texture.enabled,
            has_scatter: b.scattering.enabled,
            has_dual_brush: b.dual_brush.enabled,
            is_mixer_or_wet: b.wet_edges,
            is_eraser_or_mask: guard.mask_paint_mode,
        };
        gpu_brush::is_gpu_analytical_eligible(&eligibility)
    }
}
