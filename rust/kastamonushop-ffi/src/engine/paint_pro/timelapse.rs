//! Non-blocking Time-Lapse Frame Recorder & GIF Exporter (v4.6.7).
//!
//! Captures throttled (min 400 ms), downscaled (<= 720 px max edge) canvas frames
//! on a dedicated background thread using a compact zero-overhead RGBA frame format
//! (`SBTL` header + raw RGBA8 pixels) capped at 300 frames, and exports an animated
//! GIF89a via `crate::engine::helpers::encode_gif89a_frames`.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, SyncSender};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use parking_lot::Mutex;

use crate::engine::helpers::encode_gif89a_frames;
use crate::engine::types::EngineError;

const MAX_TIMELAPSE_FRAMES: usize = 300;
const MIN_CAPTURE_INTERVAL: Duration = Duration::from_millis(400);
const MAX_FRAME_EDGE: u32 = 720;
const SBTL_MAGIC: &[u8; 4] = b"SBTL";

struct CaptureJob {
    dir: PathBuf,
    rgba: Vec<u8>,
    width: u32,
    height: u32,
}

struct TimelapseState {
    dir: Option<PathBuf>,
    last_capture: Option<Instant>,
    seq: u64,
}

static ENABLED: AtomicBool = AtomicBool::new(false);
static FRAME_COUNT: AtomicU32 = AtomicU32::new(0);
static STATE: OnceLock<Mutex<TimelapseState>> = OnceLock::new();
static WORKER_TX: OnceLock<SyncSender<CaptureJob>> = OnceLock::new();

fn state() -> &'static Mutex<TimelapseState> {
    STATE.get_or_init(|| {
        Mutex::new(TimelapseState {
            dir: None,
            last_capture: None,
            seq: 0,
        })
    })
}

fn worker_tx() -> &'static SyncSender<CaptureJob> {
    WORKER_TX.get_or_init(|| {
        let (tx, rx) = mpsc::sync_channel::<CaptureJob>(4);
        let _ = std::thread::Builder::new()
            .name("sb-timelapse".to_string())
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    let _ = write_downscaled_frame(&job.dir, &job.rgba, job.width, job.height);
                    let cnt = list_frame_paths(&job.dir).len() as u32;
                    FRAME_COUNT.store(cnt, Ordering::Relaxed);
                }
            });
        tx
    })
}

fn list_frame_paths(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("sbtl"))
        .collect();
    paths.sort();
    paths
}

fn downscale_rgba_bilinear(rgba: &[u8], w: u32, h: u32, max_edge: u32) -> (Vec<u8>, u32, u32) {
    if w == 0 || h == 0 || rgba.len() < (w as usize * h as usize * 4) {
        return (Vec::new(), 0, 0);
    }
    let long_edge = w.max(h);
    let (tw, th) = if long_edge <= max_edge {
        (w, h)
    } else {
        let scale = max_edge as f32 / long_edge as f32;
        (((w as f32 * scale).round() as u32).max(1), ((h as f32 * scale).round() as u32).max(1))
    };
    if tw == w && th == h {
        return (rgba[..(w as usize * h as usize * 4)].to_vec(), w, h);
    }
    let mut out = vec![0u8; tw as usize * th as usize * 4];
    for y in 0..th {
        let sy = ((y as f32 + 0.5) * (h as f32 / th as f32) - 0.5).clamp(0.0, (h - 1) as f32);
        let y0 = sy.floor() as u32;
        let y1 = (y0 + 1).min(h - 1);
        let fy = sy - y0 as f32;
        for x in 0..tw {
            let sx = ((x as f32 + 0.5) * (w as f32 / tw as f32) - 0.5).clamp(0.0, (w - 1) as f32);
            let x0 = sx.floor() as u32;
            let x1 = (x0 + 1).min(w - 1);
            let fx = sx - x0 as f32;
            let i00 = ((y0 * w + x0) * 4) as usize;
            let i10 = ((y0 * w + x1) * 4) as usize;
            let i01 = ((y1 * w + x0) * 4) as usize;
            let i11 = ((y1 * w + x1) * 4) as usize;
            let di = ((y * tw + x) * 4) as usize;
            for c in 0..4 {
                let top = rgba[i00 + c] as f32 * (1.0 - fx) + rgba[i10 + c] as f32 * fx;
                let bot = rgba[i01 + c] as f32 * (1.0 - fx) + rgba[i11 + c] as f32 * fx;
                out[di + c] = (top * (1.0 - fy) + bot * fy).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    (out, tw, th)
}

fn write_sbtl_file(path: &Path, rgba: &[u8], w: u32, h: u32) -> Result<(), String> {
    let mut buf = Vec::with_capacity(12 + rgba.len());
    buf.extend_from_slice(SBTL_MAGIC);
    buf.extend_from_slice(&w.to_le_bytes());
    buf.extend_from_slice(&h.to_le_bytes());
    buf.extend_from_slice(rgba);
    fs::write(path, &buf).map_err(|e| e.to_string())
}

fn read_sbtl_file(path: &Path) -> Option<(Vec<u8>, u32, u32)> {
    let bytes = fs::read(path).ok()?;
    if bytes.len() < 12 || &bytes[0..4] != SBTL_MAGIC {
        return None;
    }
    let w = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    let h = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    let expected = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
    if bytes.len() < 12 + expected || w == 0 || h == 0 {
        return None;
    }
    Some((bytes[12..12 + expected].to_vec(), w, h))
}

fn write_downscaled_frame(dir: &Path, rgba: &[u8], w: u32, h: u32) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let (scaled, tw, th) = downscale_rgba_bilinear(rgba, w, h, MAX_FRAME_EDGE);
    if scaled.is_empty() {
        return Err("Boş kare".to_string());
    }
    let mut existing = list_frame_paths(dir);
    while existing.len() >= MAX_TIMELAPSE_FRAMES {
        if let Some(oldest) = existing.first() {
            let _ = fs::remove_file(oldest);
        }
        existing.remove(0);
    }
    let next_seq = {
        let mut st = state().lock();
        st.seq = st.seq.saturating_add(1);
        st.seq
    };
    let path = dir.join(format!("frame_{:06}.sbtl", next_seq));
    write_sbtl_file(&path, &scaled, tw, th)
}

pub fn init_timelapse_dir(dir_path: String) {
    let trimmed = dir_path.trim();
    if trimmed.is_empty() {
        return;
    }
    let pb = PathBuf::from(trimmed);
    let _ = fs::create_dir_all(&pb);
    let existing = list_frame_paths(&pb);
    let cnt = existing.len() as u32;
    let mut st = state().lock();
    st.dir = Some(pb);
    st.seq = existing.len() as u64;
    FRAME_COUNT.store(cnt, Ordering::Relaxed);
}

pub fn set_timelapse_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
}

pub fn is_timelapse_enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub fn get_timelapse_frame_count() -> u32 {
    FRAME_COUNT.load(Ordering::Relaxed)
}

pub fn clear_timelapse() {
    let dir_opt = state().lock().dir.clone();
    if let Some(dir) = dir_opt {
        for p in list_frame_paths(&dir) {
            let _ = fs::remove_file(p);
        }
    }
    let mut st = state().lock();
    st.seq = 0;
    st.last_capture = None;
    FRAME_COUNT.store(0, Ordering::Relaxed);
}

/// Non-blocking throttled frame capture (drops frame if worker queue is full or < 400ms elapsed).
pub fn maybe_capture_frame_rgba(rgba: Vec<u8>, width: u32, height: u32) {
    if !is_timelapse_enabled() || width == 0 || height == 0 {
        return;
    }
    let dir_opt = {
        let mut st = state().lock();
        let now = Instant::now();
        if let Some(prev) = st.last_capture {
            if now.duration_since(prev) < MIN_CAPTURE_INTERVAL {
                return;
            }
        }
        st.last_capture = Some(now);
        st.dir.clone()
    };
    let Some(dir) = dir_opt else { return };
    let _ = worker_tx().try_send(CaptureJob { dir, rgba, width, height });
}


/// Non-blocking document snapshot capture for time-lapse recording.
pub fn maybe_capture_doc_frame(doc: &photocraft_doc::Document) {
    if !is_timelapse_enabled() {
        return;
    }
    let flat = photocraft_compose::flatten(doc);
    let w = flat.rect.width() as u32;
    let h = flat.rect.height() as u32;
    let mut rgba = vec![0u8; (w as usize) * (h as usize) * 4];
    for (i, px) in flat.px.iter().enumerate() {
        let off = i * 4;
        rgba[off] = (px[0].clamp(0.0, 1.0) * 255.0).round() as u8;
        rgba[off + 1] = (px[1].clamp(0.0, 1.0) * 255.0).round() as u8;
        rgba[off + 2] = (px[2].clamp(0.0, 1.0) * 255.0).round() as u8;
        rgba[off + 3] = (px[3].clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    maybe_capture_frame_rgba(rgba, w, h);
}

pub fn export_timelapse_gif_bytes(fps: u8) -> Result<Vec<u8>, EngineError> {
    let dir = state()
        .lock()
        .dir
        .clone()
        .ok_or_else(|| EngineError::CommandFailed { detail: "Time-lapse dizini başlatılmadı".into() })?;
    let paths = list_frame_paths(&dir);
    if paths.is_empty() {
        return Err(EngineError::CommandFailed { detail: "Henüz kayıtlı time-lapse karesi yok".into() });
    }
    let mut frames_rgba: Vec<Vec<u8>> = Vec::with_capacity(paths.len());
    let mut target_w: u32 = 0;
    let mut target_h: u32 = 0;
    for p in &paths {
        let Some((rgba, w, h)) = read_sbtl_file(p) else { continue };
        if target_w == 0 {
            target_w = w;
            target_h = h;
            frames_rgba.push(rgba);
        } else if w == target_w && h == target_h {
            frames_rgba.push(rgba);
        } else {
            // Simple nearest resize to match first frame dimensions
            let mut resized = vec![0u8; target_w as usize * target_h as usize * 4];
            for y in 0..target_h {
                let sy = ((y as u64 * h as u64) / target_h as u64).min((h - 1) as u64) as u32;
                for x in 0..target_w {
                    let sx = ((x as u64 * w as u64) / target_w as u64).min((w - 1) as u64) as u32;
                    let si = ((sy * w + sx) * 4) as usize;
                    let di = ((y * target_w + x) * 4) as usize;
                    resized[di..di + 4].copy_from_slice(&rgba[si..si + 4]);
                }
            }
            frames_rgba.push(resized);
        }
    }
    if frames_rgba.is_empty() || target_w == 0 || target_h == 0 {
        return Err(EngineError::CommandFailed { detail: "Time-lapse kareleri okunamadı".into() });
    }
    let clamped_fps = fps.clamp(1, 24) as u16;
    let delay_cs = (100u16 / clamped_fps).max(4);
    Ok(encode_gif89a_frames(&frames_rgba, target_w as u16, target_h as u16, delay_cs, true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timelapse_ring_caps_frames_and_exports_gif() {
        let tmp = std::env::temp_dir().join("sb_timelapse_test_v467");
        let _ = fs::remove_dir_all(&tmp);
        init_timelapse_dir(tmp.to_string_lossy().to_string());
        let frame_a = vec![255u8, 40, 40, 255].repeat(16 * 16);
        let frame_b = vec![40u8, 120, 255, 255].repeat(16 * 16);
        write_downscaled_frame(&tmp, &frame_a, 16, 16).expect("write frame 1");
        write_downscaled_frame(&tmp, &frame_b, 16, 16).expect("write frame 2");
        let gif = export_timelapse_gif_bytes(8).expect("export gif");
        assert!(gif.starts_with(b"GIF89a"), "expected valid GIF89a header");
        clear_timelapse();
        assert_eq!(get_timelapse_frame_count(), 0);
        let _ = fs::remove_dir_all(&tmp);
    }
}
