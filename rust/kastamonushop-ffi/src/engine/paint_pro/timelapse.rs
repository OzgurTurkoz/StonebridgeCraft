//! Non-blocking Time-Lapse Recorder & Animated GIF Exporter (v4.6.7).
//!
//! Captures 720px-max-side lightweight PNG frames onto disk via a bounded background channel
//! (min 400ms interval, max 300 frames with automatic thinning) without blocking drawing threads.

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
const MIN_CAPTURE_INTERVAL_MS: u64 = 400;
const TIMELAPSE_QUEUE_CAP: usize = 12;

struct RawFrameJob {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

enum TimelapseMsg {
    SetDir(PathBuf),
    WriteFrame(RawFrameJob),
    Clear(Option<mpsc::Sender<()>>),
    Flush(mpsc::Sender<()>),
}

struct TimelapseRuntime {
    tx: SyncSender<TimelapseMsg>,
    dir: Mutex<Option<PathBuf>>,
    enabled: AtomicBool,
    frame_count: AtomicU32,
    last_capture: Mutex<Option<Instant>>,
}

impl TimelapseRuntime {
    fn new() -> Self {
        let (tx, rx) = mpsc::sync_channel::<TimelapseMsg>(TIMELAPSE_QUEUE_CAP);
        let runtime_count = std::sync::Arc::new(AtomicU32::new(0));
        let bg_count = runtime_count.clone();
        let _ = std::thread::Builder::new()
            .name("stonebridge-timelapse".to_string())
            .spawn(move || {
                let mut cur_dir: Option<PathBuf> = None;
                let mut next_seq: u32 = 0;
                while let Ok(msg) = rx.recv() {
                    match msg {
                        TimelapseMsg::SetDir(dir) => {
                            let _ = fs::create_dir_all(&dir);
                            let existing = list_frame_paths(&dir);
                            next_seq = existing.len() as u32;
                            bg_count.store(existing.len() as u32, Ordering::Relaxed);
                            cur_dir = Some(dir);
                        }
                        TimelapseMsg::WriteFrame(job) => {
                            let Some(ref dir) = cur_dir else { continue };
                            next_seq = next_seq.saturating_add(1);
                            let path = dir.join(format!("frame_{next_seq:06}.png"));
                            if save_rgba_png(&path, job.width, job.height, &job.rgba).is_ok() {
                                let count = enforce_frame_cap(dir, MAX_TIMELAPSE_FRAMES);
                                bg_count.store(count as u32, Ordering::Relaxed);
                            }
                        }
                        TimelapseMsg::Clear(ack) => {
                            if let Some(ref dir) = cur_dir {
                                clear_frame_files(dir);
                            }
                            next_seq = 0;
                            bg_count.store(0, Ordering::Relaxed);
                            if let Some(done) = ack {
                                let _ = done.send(());
                            }
                        }
                        TimelapseMsg::Flush(ack) => {
                            let _ = ack.send(());
                        }
                    }
                }
            });
        Self {
            tx,
            dir: Mutex::new(None),
            enabled: AtomicBool::new(true),
            frame_count: AtomicU32::new(0),
            last_capture: Mutex::new(None),
        }
    }
}

fn global_timelapse() -> &'static TimelapseRuntime {
    static TL: OnceLock<TimelapseRuntime> = OnceLock::new();
    TL.get_or_init(TimelapseRuntime::new)
}

fn save_rgba_png(path: &Path, w: u32, h: u32, rgba: &[u8]) -> Result<(), String> {
    let img = image::RgbaImage::from_raw(w, h, rgba.to_vec())
        .ok_or_else(|| "invalid rgba dimensions".to_string())?;
    img.save(path).map_err(|e| e.to_string())
}

pub fn list_frame_paths(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("png"))
        .collect();
    paths.sort();
    paths
}

pub fn enforce_frame_cap(dir: &Path, max_frames: usize) -> usize {
    let paths = list_frame_paths(dir);
    if paths.len() <= max_frames {
        return paths.len();
    }
    // Thin odd-indexed frames (keeping first and last) to stay within cap gracefully.
    let mut kept = 0usize;
    let last_idx = paths.len().saturating_sub(1);
    for (idx, p) in paths.iter().enumerate() {
        if idx == 0 || idx == last_idx || idx % 2 == 0 {
            kept += 1;
        } else {
            let _ = fs::remove_file(p);
        }
    }
    kept
}

fn clear_frame_files(dir: &Path) {
    for p in list_frame_paths(dir) {
        let _ = fs::remove_file(p);
    }
}

pub fn init_timelapse_dir(dir_path: String) {
    let trimmed = dir_path.trim();
    if trimmed.is_empty() {
        return;
    }
    let path = PathBuf::from(trimmed);
    let _ = fs::create_dir_all(&path);
    let count = list_frame_paths(&path).len() as u32;
    let rt = global_timelapse();
    *rt.dir.lock() = Some(path.clone());
    rt.frame_count.store(count, Ordering::Relaxed);
    let _ = rt.tx.try_send(TimelapseMsg::SetDir(path));
}

pub fn set_timelapse_enabled(enabled: bool) {
    global_timelapse().enabled.store(enabled, Ordering::Relaxed);
}

pub fn is_timelapse_enabled() -> bool {
    global_timelapse().enabled.load(Ordering::Relaxed)
}

pub fn get_timelapse_frame_count() -> u32 {
    let rt = global_timelapse();
    let dir_opt = rt.dir.lock().clone();
    if let Some(dir) = dir_opt {
        let count = list_frame_paths(&dir).len() as u32;
        rt.frame_count.store(count, Ordering::Relaxed);
        count
    } else {
        rt.frame_count.load(Ordering::Relaxed)
    }
}

/// Non-blocking snapshot capture after a stroke completes (throttled to >= 400ms).
pub fn maybe_capture_doc_frame(doc: &photocraft_doc::Document) {
    let rt = global_timelapse();
    if !rt.enabled.load(Ordering::Relaxed) || rt.dir.lock().is_none() {
        return;
    }
    {
        let mut last = rt.last_capture.lock();
        let now = Instant::now();
        if let Some(prev) = *last {
            if now.duration_since(prev) < Duration::from_millis(MIN_CAPTURE_INTERVAL_MS) {
                return;
            }
        }
        *last = Some(now);
    }
    let sw = doc.size.width.max(1);
    let sh = doc.size.height.max(1);
    let cap = 720u32;
    let (dw, dh) = if sw.max(sh) > cap {
        if sw >= sh {
            (cap, ((sh as f32 * cap as f32 / sw as f32).round() as u32).max(1))
        } else {
            (((sw as f32 * cap as f32 / sh as f32).round() as u32).max(1), cap)
        }
    } else {
        (sw, sh)
    };
    let reduced = photocraft_compose::render_reduced(doc, dw, dh);
    let mut rgba = Vec::with_capacity(reduced.px.len() * 4);
    for p in &reduced.px {
        rgba.push((p[0].clamp(0.0, 1.0) * 255.0).round() as u8);
        rgba.push((p[1].clamp(0.0, 1.0) * 255.0).round() as u8);
        rgba.push((p[2].clamp(0.0, 1.0) * 255.0).round() as u8);
        rgba.push((p[3].clamp(0.0, 1.0) * 255.0).round() as u8);
    }
    let _ = rt.tx.try_send(TimelapseMsg::WriteFrame(RawFrameJob { width: dw, height: dh, rgba }));
}

pub fn clear_timelapse() {
    let rt = global_timelapse();
    if let Some(dir) = rt.dir.lock().clone() {
        clear_frame_files(&dir);
    }
    rt.frame_count.store(0, Ordering::Relaxed);
    *rt.last_capture.lock() = None;
    let (tx, rx) = mpsc::channel();
    if rt.tx.try_send(TimelapseMsg::Clear(Some(tx))).is_ok() {
        let _ = rx.recv_timeout(Duration::from_millis(500));
    }
}

pub fn export_timelapse_gif_bytes(fps: u8) -> Result<Vec<u8>, EngineError> {
    let rt = global_timelapse();
    let Some(dir) = rt.dir.lock().clone() else {
        return Err(EngineError::CommandFailed { detail: "Time-lapse klasörü başlatılmadı".into() });
    };
    let (ftx, frx) = mpsc::channel();
    if rt.tx.try_send(TimelapseMsg::Flush(ftx)).is_ok() {
        let _ = frx.recv_timeout(Duration::from_millis(800));
    }
    export_dir_to_gif(&dir, fps)
}

pub fn export_dir_to_gif(dir: &Path, fps: u8) -> Result<Vec<u8>, EngineError> {
    let paths = list_frame_paths(dir);
    if paths.is_empty() {
        return Err(EngineError::CommandFailed { detail: "Time-lapse için kayıtlı kare yok".into() });
    }
    let mut target_w: u32 = 0;
    let mut target_h: u32 = 0;
    let mut frames_rgba: Vec<Vec<u8>> = Vec::with_capacity(paths.len());
    for p in &paths {
        let Ok(img) = image::open(p) else { continue };
        let rgba_img = img.to_rgba8();
        if target_w == 0 || target_h == 0 {
            target_w = rgba_img.width().max(1);
            target_h = rgba_img.height().max(1);
            frames_rgba.push(rgba_img.into_raw());
        } else if rgba_img.width() == target_w && rgba_img.height() == target_h {
            frames_rgba.push(rgba_img.into_raw());
        } else {
            let resized = image::imageops::resize(
                &rgba_img,
                target_w,
                target_h,
                image::imageops::FilterType::Triangle,
            );
            frames_rgba.push(resized.into_raw());
        }
    }
    if frames_rgba.is_empty() {
        return Err(EngineError::CommandFailed { detail: "Time-lapse kareleri okunamadı".into() });
    }
    let eff_fps = (fps as f32).clamp(1.0, 30.0);
    let delay_cs = ((100.0 / eff_fps).round() as u16).clamp(3, 200);
    Ok(encode_gif89a_frames(&frames_rgba, target_w as u16, target_h as u16, delay_cs, true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timelapse_ring_caps_frames_and_exports_gif() {
        let unique = format!(
            "stonebridge_tl_test_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        );
        let dir = std::env::temp_dir().join(unique);
        assert!(fs::create_dir_all(&dir).is_ok());
        for i in 0..8u8 {
            let mut px = vec![0u8; 16 * 16 * 4];
            for chunk in px.chunks_exact_mut(4) {
                chunk[0] = i.saturating_mul(30);
                chunk[1] = 120;
                chunk[2] = 200;
                chunk[3] = 255;
            }
            let p = dir.join(format!("frame_{i:06}.png"));
            assert!(save_rgba_png(&p, 16, 16, &px).is_ok());
        }
        let kept = enforce_frame_cap(&dir, 5);
        assert!(kept <= 5);
        let gif = export_dir_to_gif(&dir, 10);
        assert!(gif.is_ok());
        if let Ok(bytes) = gif {
            assert!(bytes.starts_with(b"GIF89a"));
        }
        let _ = fs::remove_dir_all(&dir);
    }
}
