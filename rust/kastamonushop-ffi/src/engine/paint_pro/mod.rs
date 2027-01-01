//! Modular Paint Studio Pro extensions (Faz 3 + Faz 4 + v4.6.6).
//!
//! Keeps `brush_paint.rs` well under its 3500-line Anayasa v2.0 ceiling while
//! hosting:
//! - Graphite-inspired analytical GPU brush pipeline (`gpu_brush`)
//! - Real-engine S-curve brush preset preview generator (`stroke_preview`)
//! - Stroke Feel dynamics: 0-100% stabilizer, pull-string, taper, velocity, tilt & pressure LUT (`stroke_dynamics`)
//! - QuickShape 350ms hold geometric snap (`quick_shape`)
//! - Geometric Shapes & Centripetal Catmull-Rom Spline (`shape_spline_draw`)
//! - Reference-layer gap-closing bucket fill & polygon lasso fill (`reference_fill`)
//! - Lock-free WAL crash recovery (`wal_recovery`)
//! - 64-entry frame-time & stroke telemetry ring buffer (`telemetry`)
//! - UniFFI bridge exports (`paint_pro_ffi`)

pub mod gpu_brush;
pub mod paint_pro_ffi;
pub mod quick_shape;
pub mod reference_fill;
pub mod shape_spline_draw;
pub mod stroke_dynamics;
pub mod stroke_preview;
pub mod telemetry;
pub mod wal_recovery;

pub use quick_shape::QuickShapeResult;
pub use stroke_dynamics::PaintStrokeFeelConfig;
pub use telemetry::PaintTelemetrySnapshot;

use crate::engine::KastamonuEngine;

#[uniffi::export]
impl KastamonuEngine {
    /// Toggles alpha lock on a raster layer (`photocraft-doc` Layer::alpha_lock).
    pub fn set_layer_alpha_lock(
        &self,
        layer_id: String,
        locked: bool,
    ) -> Result<bool, crate::engine::types::EngineError> {
        let mut guard = self.core.lock();
        let target_id = crate::engine::helpers::resolve_layer_id(&guard.session.doc, &layer_id)?;
        let Some(layer) = guard.session.doc.layer_mut(target_id) else {
            return Err(crate::engine::types::EngineError::LayerNotFound { id: layer_id });
        };
        layer.alpha_lock = locked;
        Ok(layer.alpha_lock)
    }

    /// Reads the current alpha lock state of a raster layer.
    pub fn get_layer_alpha_lock(
        &self,
        layer_id: String,
    ) -> Result<bool, crate::engine::types::EngineError> {
        let guard = self.core.lock();
        let target_id = crate::engine::helpers::resolve_layer_id(&guard.session.doc, &layer_id)?;
        let Some(layer) = guard.session.doc.layer(target_id) else {
            return Err(crate::engine::types::EngineError::LayerNotFound { id: layer_id });
        };
        Ok(layer.alpha_lock)
    }
}
