use super::atomic::write_atomic;
use super::scrollback::clear_all_scrollback;
use crate::color::Rgb;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SavedWorkspaceState {
    pub active_group_index: usize,
    pub groups: Vec<SavedGroup>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SavedGroup {
    pub name: String,
    pub icon: String,
    pub default_bg: [u8; 3],
    pub active_session_index: Option<usize>,
    pub sessions: Vec<SavedSession>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SavedSession {
    #[serde(default)]
    pub snapshot_id: String,
    pub title: String,
    pub icon: String,
    pub cwd: String,
    #[serde(default)]
    pub bg_override: Option<[u8; 3]>,
    #[serde(default)]
    pub palette_override: Option<String>,
    pub pinned: bool,
}

impl SavedWorkspaceState {
    pub fn path() -> PathBuf {
        dirs::state_dir()
            .or_else(dirs::data_local_dir)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("waysole")
            .join("workspace.toml")
    }

    pub fn load() -> Option<Self> {
        let raw = fs::read_to_string(Self::path()).ok()?;
        let state: Self = toml::from_str(&raw).ok()?;
        if state.groups.is_empty() {
            None
        } else {
            Some(state)
        }
    }

    pub fn save(&self) {
        if let Ok(serialized) = toml::to_string_pretty(self) {
            let _ = write_atomic(&Self::path(), serialized.as_bytes());
        }
    }

    pub fn clear() {
        let _ = fs::remove_file(Self::path());
        clear_all_scrollback();
    }
}

pub fn rgb_to_array(rgb: Rgb) -> [u8; 3] {
    [rgb.0, rgb.1, rgb.2]
}

pub fn array_to_rgb(arr: [u8; 3]) -> Rgb {
    Rgb(arr[0], arr[1], arr[2])
}
