//! Lock-free / ultra-low-contention 64-entry ring buffer for Paint Studio frame-time
//! and CPU/GPU stroke telemetry (v4.6.6).

use std::sync::OnceLock;
use parking_lot::Mutex;

const RING_CAP: usize = 64;

#[derive(Clone, Copy, Debug, Default, PartialEq, uniffi::Record)]
pub struct PaintTelemetrySnapshot {
    pub last_input_latency_ms: f32,
    pub avg_cpu_dab_ms: f32,
    pub avg_gpu_upload_ms: f32,
    pub avg_frame_ms: f32,
    pub fps_estimate: f32,
    pub dropped_frames: u32,
    pub sample_count: u32,
}

#[derive(Clone, Copy, Debug)]
struct RingBuf {
    data: [f32; RING_CAP],
    head: usize,
    len: usize,
}

impl Default for RingBuf {
    fn default() -> Self {
        Self {
            data: [0.0; RING_CAP],
            head: 0,
            len: 0,
        }
    }
}

impl RingBuf {
    fn push(&mut self, v: f32) {
        if !v.is_finite() || v < 0.0 {
            return;
        }
        self.data[self.head] = v;
        self.head = (self.head + 1) % RING_CAP;
        if self.len < RING_CAP {
            self.len += 1;
        }
    }

    fn avg(&self) -> f32 {
        if self.len == 0 {
            return 0.0;
        }
        let mut sum = 0.0f64;
        for i in 0..self.len {
            sum += self.data[i] as f64;
        }
        (sum / self.len as f64) as f32
    }

    fn clear(&mut self) {
        self.data = [0.0; RING_CAP];
        self.head = 0;
        self.len = 0;
    }
}

#[derive(Debug, Default)]
pub struct PaintTelemetryRing {
    last_input_latency_ms: f32,
    cpu_dab: RingBuf,
    gpu_upload: RingBuf,
    frame_ms: RingBuf,
    dropped_frames: u32,
    sample_count: u32,
}

impl PaintTelemetryRing {
    pub fn record_cpu_dab(&mut self, cpu_dab_ms: f32, input_latency_ms: f32) {
        self.cpu_dab.push(cpu_dab_ms);
        if input_latency_ms.is_finite() && input_latency_ms >= 0.0 {
            self.last_input_latency_ms = input_latency_ms;
        }
        self.sample_count = self.sample_count.saturating_add(1);
    }

    pub fn record_frame(&mut self, frame_ms: f32, gpu_upload_ms: f32) {
        if frame_ms.is_finite() && frame_ms >= 0.0 {
            self.frame_ms.push(frame_ms);
            if frame_ms > 20.0 {
                self.dropped_frames = self.dropped_frames.saturating_add(1);
            }
        }
        if gpu_upload_ms.is_finite() && gpu_upload_ms >= 0.0 {
            self.gpu_upload.push(gpu_upload_ms);
        }
    }

    pub fn snapshot(&self) -> PaintTelemetrySnapshot {
        let avg_frame = self.frame_ms.avg();
        let fps = if avg_frame > 0.05 {
            (1000.0 / avg_frame).clamp(1.0, 240.0)
        } else {
            0.0
        };
        PaintTelemetrySnapshot {
            last_input_latency_ms: self.last_input_latency_ms,
            avg_cpu_dab_ms: self.cpu_dab.avg(),
            avg_gpu_upload_ms: self.gpu_upload.avg(),
            avg_frame_ms: avg_frame,
            fps_estimate: fps,
            dropped_frames: self.dropped_frames,
            sample_count: self.sample_count,
        }
    }

    pub fn reset(&mut self) {
        self.last_input_latency_ms = 0.0;
        self.cpu_dab.clear();
        self.gpu_upload.clear();
        self.frame_ms.clear();
        self.dropped_frames = 0;
        self.sample_count = 0;
    }
}

fn global_ring() -> &'static Mutex<PaintTelemetryRing> {
    static RING: OnceLock<Mutex<PaintTelemetryRing>> = OnceLock::new();
    RING.get_or_init(|| Mutex::new(PaintTelemetryRing::default()))
}

pub fn record_cpu_dab(cpu_dab_ms: f32, input_latency_ms: f32) {
    if let Some(mut guard) = global_ring().try_lock() {
        guard.record_cpu_dab(cpu_dab_ms, input_latency_ms);
    }
}

pub fn record_frame(frame_ms: f32, gpu_upload_ms: f32) {
    if let Some(mut guard) = global_ring().try_lock() {
        guard.record_frame(frame_ms, gpu_upload_ms);
    }
}

pub fn snapshot() -> PaintTelemetrySnapshot {
    global_ring().lock().snapshot()
}

pub fn reset() {
    global_ring().lock().reset();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_buffer_computes_avg_frame_and_fps() {
        let mut ring = PaintTelemetryRing::default();
        for _ in 0..10 {
            ring.record_frame(16.6667, 2.5);
            ring.record_cpu_dab(1.25, 3.1);
        }
        ring.record_frame(25.0, 4.0);
        let snap = ring.snapshot();
        assert_eq!(snap.sample_count, 10);
        assert_eq!(snap.dropped_frames, 1);
        assert!((snap.avg_cpu_dab_ms - 1.25).abs() < 0.01);
        assert!((snap.last_input_latency_ms - 3.1).abs() < 0.01);
        assert!(snap.avg_frame_ms > 17.0 && snap.avg_frame_ms < 18.0);
        assert!(snap.fps_estimate > 55.0 && snap.fps_estimate < 60.0);

        ring.reset();
        let cleared = ring.snapshot();
        assert_eq!(cleared.sample_count, 0);
        assert_eq!(cleared.dropped_frames, 0);
        assert_eq!(cleared.avg_frame_ms, 0.0);
    }
}
