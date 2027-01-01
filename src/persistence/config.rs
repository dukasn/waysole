use super::atomic::write_atomic;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WorkingDirectoryMode {
    /// Remember CWD per session and inherit when splitting; standalone sessions use `default_cwd`.
    #[default]
    Session,
    /// Remember the last active CWD per workspace for all new and split sessions.
    Workspace,
    /// Always start new and split sessions in `~/`.
    Root,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct AppConfig {
    pub color_scheme: String,
    pub palette: String,
    pub zoom_percent: u32,
    pub use_system_font: bool,
    pub custom_font: String,
    pub line_spacing: f64,
    pub column_spacing: f64,
    pub blinking_text: String,
    pub cursor_shape: String,
    pub cursor_blinking: String,
    pub cursor_color: Option<[u8; 3]>,
    pub cursor_thickness: u32,
    pub sync_header_bg: bool,
    pub sidebar_contrast: bool,
    pub smooth_sidebar: bool,
    pub sidebar_expanded: bool,
    pub overlay_titlebar: bool,
    pub wrap_on_resize: bool,
    pub cwd_memory_mode: WorkingDirectoryMode,
    pub default_cwd: String,
    pub restore_on_startup: bool,
    pub restore_scrollback: bool,
    pub scrollback_lines: usize,
    pub scroll_past_end: bool,
    pub window_width: i32,
    pub window_height: i32,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            color_scheme: "system".to_string(),
            palette: "gnome".to_string(),
            zoom_percent: 100,
            use_system_font: true,
            custom_font: "Monospace 11".to_string(),
            line_spacing: 1.0,
            column_spacing: 1.0,
            blinking_text: "always".to_string(),
            cursor_shape: "block".to_string(),
            cursor_blinking: "system".to_string(),
            cursor_color: None,
            cursor_thickness: 2,
            sync_header_bg: true,
            sidebar_contrast: true,
            smooth_sidebar: true,
            sidebar_expanded: true,
            overlay_titlebar: false,
            wrap_on_resize: true,
            cwd_memory_mode: WorkingDirectoryMode::Session,
            default_cwd: "~/Projects/waysole".to_string(),
            restore_on_startup: true,
            restore_scrollback: true,
            scrollback_lines: 10_000,
            scroll_past_end: false,
            window_width: 1100,
            window_height: 720,
        }
    }
}

impl AppConfig {
    pub fn path() -> PathBuf {
        super::config_dir().join("config.toml")
    }

    pub fn load() -> Self {
        let path = Self::path();
        let Ok(raw) = fs::read_to_string(&path) else {
            return Self::default();
        };
        toml::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(serialized) = toml::to_string_pretty(self) {
            let _ = write_atomic(&Self::path(), serialized.as_bytes());
        }
    }
}
