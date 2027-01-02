//! Non-Destructive Live Stroke Layer (v4.6.7), adapted from Graphite's `brush-types`
//! `Channel<T>` + `Stroke` + `Sample` representation.
//!
//! Stores completed strokes parametrically so size, opacity, color, or brush preset can be
//! edited or deleted later with dirty-rect partial re-rasterization.

use photocraft_doc::LayerId;
use photocraft_geom::Rect;
use photocraft_raster::Surface;
use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq)]
pub enum Channel<T> {
    Uniform(T),
    Samples(Vec<T>),
}

impl<T: Copy> Channel<T> {
    pub fn get(&self, index: usize) -> T {
        match self {
            Self::Uniform(v) => *v,
            Self::Samples(vs) => vs[index.min(vs.len().saturating_sub(1))],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrokeSampleData {
    pub x: f32,
    pub y: f32,
    pub pressure: f32,
    pub tilt_x: f32,
    pub tilt_y: f32,
    pub twist: f32,
    pub time_ms: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NonDestructiveStroke {
    pub positions: Vec<[f32; 2]>,
    pub pressure: Channel<f32>,
    pub tilt: Channel<[f32; 2]>,
    pub twist: Channel<f32>,
    pub time_ms: Channel<f64>,
    pub seed: u64,
}

impl NonDestructiveStroke {
    pub fn from_points_json(points: &[Value], seed: u64) -> Self {
        let mut positions = Vec::with_capacity(points.len());
        let mut pressures = Vec::with_capacity(points.len());
        let mut tilts = Vec::with_capacity(points.len());
        let mut twists = Vec::with_capacity(points.len());
        let mut times = Vec::with_capacity(points.len());
        for p in points {
            let x = p.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let y = p.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let pr = p.get("pressure").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
            let tx = p.get("tiltX").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let ty = p.get("tiltY").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let tw = p.get("rotation").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let tm = p.get("time").and_then(|v| v.as_f64()).unwrap_or(0.0);
            positions.push([x, y]);
            pressures.push(pr.clamp(0.05, 1.0));
            tilts.push([tx, ty]);
            twists.push(tw);
            times.push(tm);
        }
        let all_same_p = pressures.first().is_some_and(|&f| pressures.iter().all(|&v| (v - f).abs() < 1e-4));
        let pressure = if all_same_p {
            Channel::Uniform(pressures.first().copied().unwrap_or(1.0))
        } else {
            Channel::Samples(pressures)
        };
        let all_zero_tilt = tilts.iter().all(|t| t[0].abs() < 1e-4 && t[1].abs() < 1e-4);
        let tilt = if all_zero_tilt { Channel::Uniform([0.0, 0.0]) } else { Channel::Samples(tilts) };
        let all_zero_twist = twists.iter().all(|&v| v.abs() < 1e-4);
        let twist = if all_zero_twist { Channel::Uniform(0.0) } else { Channel::Samples(twists) };
        Self {
            positions,
            pressure,
            tilt,
            twist,
            time_ms: Channel::Samples(times),
            seed,
        }
    }

    pub fn len(&self) -> usize {
        self.positions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    pub fn sample(&self, index: usize) -> StrokeSampleData {
        let pos = self.positions[index];
        let tilt = self.tilt.get(index);
        StrokeSampleData {
            x: pos[0],
            y: pos[1],
            pressure: self.pressure.get(index),
            tilt_x: tilt[0],
            tilt_y: tilt[1],
            twist: self.twist.get(index),
            time_ms: self.time_ms.get(index),
        }
    }

    pub fn to_points_json(&self) -> Vec<Value> {
        (0..self.len())
            .map(|i| {
                let s = self.sample(i);
                json!({
                    "x": s.x,
                    "y": s.y,
                    "pressure": s.pressure,
                    "tiltX": s.tilt_x,
                    "tiltY": s.tilt_y,
                    "rotation": s.twist,
                    "time": s.time_ms
                })
            })
            .collect()
    }

    pub fn bounds_padded(&self, pad_px: f32) -> Rect {
        let Some(&first) = self.positions.first() else {
            return Rect::EMPTY;
        };
        let mut min_x = first[0];
        let mut min_y = first[1];
        let mut max_x = first[0];
        let mut max_y = first[1];
        for p in &self.positions[1..] {
            min_x = min_x.min(p[0]);
            min_y = min_y.min(p[1]);
            max_x = max_x.max(p[0]);
            max_y = max_y.max(p[1]);
        }
        let pad = pad_px.max(2.0);
        Rect::new(
            (min_x - pad).floor() as i32,
            (min_y - pad).floor() as i32,
            (max_x + pad).ceil() as i32,
            (max_y + pad).ceil() as i32,
        )
    }
}

#[derive(Clone, Debug)]
pub struct LiveStrokeRecord {
    pub stroke: NonDestructiveStroke,
    pub brush_preset_id: String,
    pub size: f32,
    pub opacity: f32,
    pub hardness: f32,
    pub color_hex: String,
    pub blend_mode: String,
    pub is_eraser: bool,
    pub is_pencil: bool,
}

impl LiveStrokeRecord {
    pub fn bounds(&self) -> Rect {
        self.stroke.bounds_padded(self.size * 0.65 + 4.0)
    }
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct LiveStrokeSummary {
    pub index: u32,
    pub point_count: u32,
    pub size: f32,
    pub opacity: f32,
    pub color_hex: String,
    pub preset_id: String,
    pub is_eraser: bool,
}

#[derive(Default)]
pub struct NonDestructiveStrokeLayer {
    pub enabled: bool,
    pub target_layer_id: Option<LayerId>,
    pub base_snapshot: Option<Surface>,
    pub records: Vec<LiveStrokeRecord>,
    pub dirty_bounds: Option<Rect>,
}

impl NonDestructiveStrokeLayer {
    pub fn clear(&mut self) {
        self.records.clear();
        self.base_snapshot = None;
        self.target_layer_id = None;
        self.dirty_bounds = None;
    }

    pub fn push_record(&mut self, rec: LiveStrokeRecord) {
        let b = rec.bounds();
        self.dirty_bounds = Some(match self.dirty_bounds {
            Some(prev) => prev.union(&b),
            None => b,
        });
        self.records.push(rec);
    }

    pub fn list_summaries(&self) -> Vec<LiveStrokeSummary> {
        self.records
            .iter()
            .enumerate()
            .map(|(i, r)| LiveStrokeSummary {
                index: i as u32,
                point_count: r.stroke.len() as u32,
                size: r.size,
                opacity: r.opacity,
                color_hex: r.color_hex.clone(),
                preset_id: r.brush_preset_id.clone(),
                is_eraser: r.is_eraser,
            })
            .collect()
    }

    pub fn update_style(
        &mut self,
        index: usize,
        size: f32,
        opacity: f32,
        color_hex: String,
        preset_id: String,
    ) -> Option<Rect> {
        let rec = self.records.get_mut(index)?;
        let old_b = rec.bounds();
        if size.is_finite() && size > 0.5 {
            rec.size = size.clamp(1.0, 500.0);
        }
        if opacity.is_finite() {
            rec.opacity = opacity.clamp(0.01, 1.0);
        }
        if !color_hex.trim().is_empty() {
            rec.color_hex = color_hex.trim().to_string();
        }
        if !preset_id.trim().is_empty() {
            rec.brush_preset_id = preset_id.trim().to_string();
        }
        let new_b = rec.bounds();
        let dirty = old_b.union(&new_b);
        self.dirty_bounds = Some(dirty);
        Some(dirty)
    }

    pub fn delete_record(&mut self, index: usize) -> Option<Rect> {
        if index >= self.records.len() {
            return None;
        }
        let removed = self.records.remove(index);
        let dirty = removed.bounds();
        self.dirty_bounds = Some(dirty);
        Some(dirty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_stroke_layer_update_and_delete_compute_dirty_rect() {
        let mut layer = NonDestructiveStrokeLayer { enabled: true, ..Default::default() };
        let pts = vec![
            json!({"x": 20.0, "y": 30.0, "pressure": 0.8}),
            json!({"x": 80.0, "y": 90.0, "pressure": 0.9}),
        ];
        let rec = LiveStrokeRecord {
            stroke: NonDestructiveStroke::from_points_json(&pts, 7),
            brush_preset_id: "Round".to_string(),
            size: 12.0,
            opacity: 0.9,
            hardness: 0.8,
            color_hex: "#FF0000".to_string(),
            blend_mode: "normal".to_string(),
            is_eraser: false,
            is_pencil: false,
        };
        layer.push_record(rec);
        assert_eq!(layer.list_summaries().len(), 1);

        let dirty_upd = layer.update_style(0, 30.0, 0.5, "#00FF00".to_string(), "Ink".to_string());
        assert!(dirty_upd.is_some());
        let sum = &layer.list_summaries()[0];
        assert!((sum.size - 30.0).abs() < 1e-4);
        assert_eq!(sum.color_hex, "#00FF00");

        let dirty_del = layer.delete_record(0);
        assert!(dirty_del.is_some());
        assert!(layer.list_summaries().is_empty());
    }
}
