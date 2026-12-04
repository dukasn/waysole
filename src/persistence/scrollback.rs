use super::atomic::write_atomic;
use std::fs;
use std::path::PathBuf;

fn scrollback_dir() -> PathBuf {
    dirs::state_dir()
        .or_else(dirs::data_local_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("waysole")
        .join("scrollback")
}

fn scrollback_path(snapshot_id: &str) -> PathBuf {
    scrollback_dir().join(format!("{snapshot_id}.zst"))
}

pub fn save_scrollback_zst(snapshot_id: &str, raw: &[u8]) {
    if snapshot_id.is_empty() {
        return;
    }
    if let Ok(compressed) = zstd::encode_all(raw, 1) {
        let _ = write_atomic(&scrollback_path(snapshot_id), &compressed);
    }
}

pub fn load_scrollback_zst(snapshot_id: &str) -> Option<Vec<u8>> {
    if snapshot_id.is_empty() {
        return None;
    }
    let compressed = fs::read(scrollback_path(snapshot_id)).ok()?;
    zstd::decode_all(compressed.as_slice()).ok()
}

pub fn remove_scrollback_zst(snapshot_id: &str) {
    if !snapshot_id.is_empty() {
        let _ = fs::remove_file(scrollback_path(snapshot_id));
    }
}

pub(super) fn clear_all_scrollback() {
    let _ = fs::remove_dir_all(scrollback_dir());
}
