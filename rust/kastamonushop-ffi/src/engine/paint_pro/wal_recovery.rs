//! Lock-free background Write-Ahead Log (WAL) for Paint Studio crash recovery (v4.6.6).
//!
//! Each completed live stroke is pushed non-blockingly (`try_send`) to a bounded channel
//! serviced by a single background writer thread that atomically persists JSON lines via
//! `journal.tmp -> sync_all() -> rename("journal.tmp", "stroke_wal.jsonl")`.

use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, SyncSender};
use std::sync::OnceLock;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

const WAL_FILE_NAME: &str = "stroke_wal.jsonl";
const WAL_TMP_NAME: &str = "journal.tmp";
const WAL_QUEUE_CAP: usize = 64;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct StrokeWalEntry {
    pub cmd_id: String,
    pub color_hex: String,
    pub is_eraser: bool,
    pub is_pencil: bool,
    pub target_mask: bool,
    pub seed: u64,
    pub points: Vec<serde_json::Value>,
}

enum WalMsg {
    SetDir(PathBuf),
    Append(StrokeWalEntry),
    Clear(Option<mpsc::Sender<()>>),
    Flush(mpsc::Sender<()>),
}

struct WalRuntime {
    tx: SyncSender<WalMsg>,
    dir: Mutex<Option<PathBuf>>,
}

impl WalRuntime {
    fn new() -> Self {
        let (tx, rx) = mpsc::sync_channel::<WalMsg>(WAL_QUEUE_CAP);
        let _ = std::thread::Builder::new()
            .name("stonebridge-stroke-wal".to_string())
            .spawn(move || {
                let mut cur_dir: Option<PathBuf> = None;
                let mut cached_entries: Vec<StrokeWalEntry> = Vec::new();
                while let Ok(msg) = rx.recv() {
                    match msg {
                        WalMsg::SetDir(dir) => {
                            let _ = fs::create_dir_all(&dir);
                            cached_entries = read_wal_entries_from_dir(&dir);
                            cur_dir = Some(dir);
                        }
                        WalMsg::Append(entry) => {
                            cached_entries.push(entry);
                            if let Some(ref dir) = cur_dir {
                                let _ = write_wal_atomic(dir, &cached_entries);
                            }
                        }
                        WalMsg::Clear(ack) => {
                            cached_entries.clear();
                            if let Some(ref dir) = cur_dir {
                                remove_wal_files(dir);
                            }
                            if let Some(done) = ack {
                                let _ = done.send(());
                            }
                        }
                        WalMsg::Flush(ack) => {
                            let _ = ack.send(());
                        }
                    }
                }
            });
        Self {
            tx,
            dir: Mutex::new(None),
        }
    }
}

fn global_wal() -> &'static WalRuntime {
    static WAL: OnceLock<WalRuntime> = OnceLock::new();
    WAL.get_or_init(WalRuntime::new)
}

pub fn write_wal_atomic(dir: &Path, entries: &[StrokeWalEntry]) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let tmp_path = dir.join(WAL_TMP_NAME);
    let final_path = dir.join(WAL_FILE_NAME);
    let mut f = File::create(&tmp_path)?;
    for entry in entries {
        if let Ok(line) = serde_json::to_string(entry) {
            f.write_all(line.as_bytes())?;
            f.write_all(b"\n")?;
        }
    }
    f.sync_all()?;
    drop(f);
    fs::rename(&tmp_path, &final_path)?;
    Ok(())
}

pub fn read_wal_entries_from_dir(dir: &Path) -> Vec<StrokeWalEntry> {
    let final_path = dir.join(WAL_FILE_NAME);
    let Ok(file) = File::open(&final_path) else {
        return Vec::new();
    };
    let reader = BufReader::new(file);
    let mut out = Vec::new();
    for line in reader.lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(entry) = serde_json::from_str::<StrokeWalEntry>(trimmed) {
            if !entry.points.is_empty() {
                out.push(entry);
            }
        }
    }
    out
}

pub fn remove_wal_files(dir: &Path) {
    let _ = fs::remove_file(dir.join(WAL_FILE_NAME));
    let _ = fs::remove_file(dir.join(WAL_TMP_NAME));
}

pub fn init_stroke_wal_dir(dir_path: String) {
    let trimmed = dir_path.trim();
    if trimmed.is_empty() {
        return;
    }
    let path = PathBuf::from(trimmed);
    let _ = fs::create_dir_all(&path);
    *global_wal().dir.lock() = Some(path.clone());
    let _ = global_wal().tx.try_send(WalMsg::SetDir(path));
}

pub fn append_stroke_wal_nonblocking(entry: StrokeWalEntry) {
    let _ = global_wal().tx.try_send(WalMsg::Append(entry));
}

pub fn has_pending_stroke_wal() -> bool {
    let dir_opt = global_wal().dir.lock().clone();
    let Some(dir) = dir_opt else {
        return false;
    };
    !read_wal_entries_from_dir(&dir).is_empty()
}

pub fn read_and_clear_pending_wal() -> Vec<StrokeWalEntry> {
    let dir_opt = global_wal().dir.lock().clone();
    let Some(dir) = dir_opt else {
        return Vec::new();
    };
    let (ftx, frx) = mpsc::channel();
    if global_wal().tx.try_send(WalMsg::Flush(ftx)).is_ok() {
        let _ = frx.recv_timeout(std::time::Duration::from_millis(500));
    }
    let entries = read_wal_entries_from_dir(&dir);
    clear_stroke_wal();
    entries
}

pub fn clear_stroke_wal() {
    let dir_opt = global_wal().dir.lock().clone();
    if let Some(dir) = dir_opt {
        remove_wal_files(&dir);
    }
    let (tx, rx) = mpsc::channel();
    if global_wal().tx.try_send(WalMsg::Clear(Some(tx))).is_ok() {
        let _ = rx.recv_timeout(std::time::Duration::from_millis(500));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn atomic_wal_write_and_replay_roundtrip() {
        let unique = format!(
            "stonebridge_wal_test_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        );
        let dir = std::env::temp_dir().join(unique);
        let entry1 = StrokeWalEntry {
            cmd_id: "paint.stroke".to_string(),
            color_hex: "#FF6600".to_string(),
            is_eraser: false,
            is_pencil: false,
            target_mask: false,
            seed: 42,
            points: vec![
                json!({"x": 10.0, "y": 20.0, "pressure": 0.8}),
                json!({"x": 45.0, "y": 60.0, "pressure": 0.9}),
            ],
        };
        let entry2 = StrokeWalEntry {
            cmd_id: "paint.pencil".to_string(),
            color_hex: "#00AAFF".to_string(),
            is_eraser: false,
            is_pencil: true,
            target_mask: false,
            seed: 99,
            points: vec![json!({"x": 5.0, "y": 5.0, "pressure": 1.0})],
        };

        assert!(write_wal_atomic(&dir, &[entry1.clone(), entry2.clone()]).is_ok());
        assert!(dir.join(WAL_FILE_NAME).exists());
        assert!(!dir.join(WAL_TMP_NAME).exists());

        let loaded = read_wal_entries_from_dir(&dir);
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0], entry1);
        assert_eq!(loaded[1], entry2);

        remove_wal_files(&dir);
        assert!(read_wal_entries_from_dir(&dir).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
