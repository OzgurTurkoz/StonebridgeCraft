//! Real-engine S-curve brush preset stroke preview renderer + 64-entry LRU PNG cache.
//! Renders each built-in (36+) or custom/ABR brush onto an isolated transparent temporary
//! `photocraft` document so the UI shows genuine tip, texture, wetness, and scatter marks.

use photocraft_engine::Session;
use serde_json::json;

use crate::engine::types::EngineError;

const PREVIEW_CACHE_CAPACITY: usize = 64;

/// In-memory LRU cache mapping `(preset_name_lower, width, height)` to PNG bytes.
#[derive(Default, Debug)]
pub struct BrushPreviewCache {
    entries: Vec<((String, u32, u32), Vec<u8>)>,
}

impl BrushPreviewCache {
    pub fn new() -> Self {
        Self {
            entries: Vec::with_capacity(PREVIEW_CACHE_CAPACITY),
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&mut self, key: &(String, u32, u32)) -> Option<Vec<u8>> {
        if let Some(pos) = self.entries.iter().position(|(k, _)| k == key) {
            let item = self.entries.remove(pos);
            let bytes = item.1.clone();
            self.entries.push(item);
            return Some(bytes);
        }
        None
    }

    pub fn insert(&mut self, key: (String, u32, u32), bytes: Vec<u8>) {
        if let Some(pos) = self.entries.iter().position(|(k, _)| k == &key) {
            self.entries.remove(pos);
        } else if self.entries.len() >= PREVIEW_CACHE_CAPACITY {
            self.entries.remove(0);
        }
        self.entries.push((key, bytes));
    }
}

/// Renders a 32-sample white S-curve stroke on a transparent `width x height` canvas
/// using the exact `photocraft-paint` preset settings, returning PNG bytes.
pub fn render_brush_preset_preview(
    session: &Session,
    cache: &mut BrushPreviewCache,
    preset_name: &str,
    width: u32,
    height: u32,
) -> Result<(Vec<u8>, bool), EngineError> {
    let w = width.clamp(120, 480);
    let h = height.clamp(36, 128);
    let clean_name = preset_name.trim();
    let cache_key = (clean_name.to_ascii_lowercase(), w, h);

    if let Some(hit) = cache.get(&cache_key) {
        return Ok((hit, true));
    }

    let mut brush = session
        .tools
        .presets
        .iter()
        .find(|p| p.name.eq_ignore_ascii_case(clean_name))
        .map(|p| p.brush.clone())
        .unwrap_or_else(|| (*session.tools.brush).clone());

    // Normalize preview diameter so giant presets (e.g. 150px) stay crisp inside a 56px banner
    let max_preview_diam = (h as f32 * 0.42).clamp(8.0, 34.0);
    let min_preview_diam = (h as f32 * 0.14).clamp(4.0, 12.0);
    brush.size = brush.size.clamp(min_preview_diam, max_preview_diam);
    brush.opacity = brush.opacity.clamp(0.45, 1.0);
    brush.flow = brush.flow.clamp(0.35, 1.0);

    let mut tmp = Session::new();
    tmp.patterns = session.patterns.clone();
    tmp.execute(
        "file.new",
        json!({
            "name": "BrushPreview",
            "width": w,
            "height": h,
            "resolution": 72.0,
            "background": "transparent"
        }),
    )
    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;

    *tmp.tools.brush = brush;
    tmp.tools.brush_changed();
    let _ = tmp.execute("tools.setColors", json!({ "foreground": "#FFFFFF" }));

    // 32-sample horizontal S-curve with gentle pressure ramp 0.15 -> 1.0 -> 0.15
    let samples = 32usize;
    let mut pts = Vec::with_capacity(samples);
    let x_start = w as f64 * 0.12;
    let x_span = w as f64 * 0.76;
    let y_mid = h as f64 * 0.50;
    let y_amp = h as f64 * 0.24;
    for i in 0..samples {
        let t = i as f64 / (samples - 1) as f64;
        let x = x_start + x_span * t;
        let y = y_mid - y_amp * (t * std::f64::consts::TAU).sin();
        let pressure = 0.15 + 0.85 * (t * std::f64::consts::PI).sin().powf(0.65);
        pts.push(json!({
            "x": x,
            "y": y,
            "pressure": pressure,
            "time": i as f64 * 8.0
        }));
    }

    tmp.execute(
        "paint.stroke",
        json!({
            "points": pts,
            "color": "#FFFFFF",
            "seed": 42u64
        }),
    )
    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;

    let doc = tmp
        .active()
        .ok_or(EngineError::NoActiveDocument)?
        .doc();
    let exported = photocraft_io::export(
        doc,
        "preview.png",
        &photocraft_io::ExportOptions::default(),
    )
    .map_err(|e| EngineError::IoFailed { detail: e.to_string() })?;

    let bytes = exported.bytes;
    cache.insert(cache_key, bytes.clone());
    Ok((bytes, false))
}

#[cfg(test)]
mod tests {
    use super::{BrushPreviewCache, render_brush_preset_preview};
    use photocraft_engine::Session;

    #[test]
    fn renders_non_empty_png_and_hits_cache() {
        let session = Session::new();
        let preset_name = session
            .tools
            .presets
            .first()
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "Hard Round".to_string());
        let mut cache = BrushPreviewCache::new();

        let (png1, hit1) = match render_brush_preset_preview(&session, &mut cache, &preset_name, 280, 56) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "first preview render failed: {e}");
                return;
            }
        };
        assert!(!hit1, "first call must be a cache miss");
        assert!(png1.len() > 64, "PNG output too small: {}", png1.len());
        assert_eq!(&png1[0..8], &[137, 80, 78, 71, 13, 10, 26, 10], "invalid PNG header");

        let (png2, hit2) = match render_brush_preset_preview(&session, &mut cache, &preset_name, 280, 56) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "cached preview render failed: {e}");
                return;
            }
        };
        assert!(hit2, "second call must hit LRU cache");
        assert_eq!(png1, png2);
    }
}
