mod atomic;
mod config;
mod scrollback;
mod workspace;

use std::path::PathBuf;

pub use config::{AppConfig, WorkingDirectoryMode};
pub use scrollback::{load_scrollback_zst, remove_scrollback_zst, save_scrollback_zst};
pub use workspace::{
    SavedGroup, SavedSession, SavedTab, SavedWorkspaceState, SessionId, SplitNode,
    SplitOrientation, TabId, array_to_rgb, rgb_to_array,
};

fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

pub(crate) fn config_dir() -> PathBuf {
    env_dir("WAYSOLE_CONFIG_DIR").unwrap_or_else(|| {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("waysole")
    })
}

pub(crate) fn state_dir() -> PathBuf {
    env_dir("WAYSOLE_STATE_DIR").unwrap_or_else(|| {
        dirs::state_dir()
            .or_else(dirs::data_local_dir)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("waysole")
    })
}
