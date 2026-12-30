//! Isolated pro drawing engine extensions (Graphite-inspired).
//! Future Faz 3-5 modules (`gpu_brush`, `quick_shape`, `reference_fill`, `stroke_layer`) plug in here.

pub mod smooth_ink;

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
}
