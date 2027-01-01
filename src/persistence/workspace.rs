use super::atomic::write_atomic;
use super::scrollback::clear_all_scrollback;
use crate::color::Rgb;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use uuid::Uuid;

pub type SessionId = Uuid;
pub type TabId = Uuid;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SavedWorkspaceState {
    pub active_group_index: usize,
    pub groups: Vec<SavedGroup>,
    #[serde(default)]
    pub sessions: Vec<SavedSession>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SavedGroup {
    pub name: String,
    pub icon: String,
    pub default_bg: [u8; 3],
    pub active_session_id: Option<SessionId>,
    #[serde(default)]
    pub last_cwd: Option<String>,
    #[serde(default)]
    pub tabs: Vec<SavedTab>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SavedTab {
    pub id: TabId,
    pub name: Option<String>,
    pub pinned: bool,
    pub focused_session_id: SessionId,
    pub layout: SplitNode,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SplitNode {
    Leaf {
        session_id: SessionId,
    },
    Split {
        orientation: SplitOrientation,
        ratio: f64,
        first: Box<SplitNode>,
        second: Box<SplitNode>,
    },
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SplitOrientation {
    Horizontal,
    Vertical,
}

impl SplitNode {
    pub fn leaves(&self, out: &mut Vec<SessionId>) {
        match self {
            Self::Leaf { session_id } => out.push(*session_id),
            Self::Split { first, second, .. } => {
                first.leaves(out);
                second.leaves(out);
            }
        }
    }
    pub fn contains(&self, id: SessionId) -> bool {
        match self {
            Self::Leaf { session_id } => *session_id == id,
            Self::Split { first, second, .. } => first.contains(id) || second.contains(id),
        }
    }
    pub fn insert(
        &mut self,
        target: SessionId,
        incoming: SessionId,
        orientation: SplitOrientation,
        before: bool,
    ) -> bool {
        match self {
            Self::Leaf { session_id } if *session_id == target => {
                let old = Self::Leaf { session_id: target };
                let new = Self::Leaf {
                    session_id: incoming,
                };
                let (first, second) = if before { (new, old) } else { (old, new) };
                *self = Self::Split {
                    orientation,
                    ratio: 0.5,
                    first: Box::new(first),
                    second: Box::new(second),
                };
                true
            }
            Self::Split { first, second, .. } => {
                first.insert(target, incoming, orientation, before)
                    || second.insert(target, incoming, orientation, before)
            }
            _ => false,
        }
    }
    pub fn remove(self, id: SessionId) -> Option<Self> {
        match self {
            Self::Leaf { session_id } => (session_id != id).then_some(Self::Leaf { session_id }),
            Self::Split {
                orientation,
                ratio,
                first,
                second,
            } => match (first.remove(id), second.remove(id)) {
                (Some(first), Some(second)) => Some(Self::Split {
                    orientation,
                    ratio,
                    first: Box::new(first),
                    second: Box::new(second),
                }),
                (Some(node), None) | (None, Some(node)) => Some(node),
                (None, None) => None,
            },
        }
    }
    fn repair(self, valid: &HashSet<SessionId>, seen: &mut HashSet<SessionId>) -> Option<Self> {
        match self {
            Self::Leaf { session_id } => (valid.contains(&session_id) && seen.insert(session_id))
                .then_some(Self::Leaf { session_id }),
            Self::Split {
                orientation,
                ratio,
                first,
                second,
            } => match (first.repair(valid, seen), second.repair(valid, seen)) {
                (Some(first), Some(second)) => Some(Self::Split {
                    orientation,
                    ratio: if ratio.is_finite() {
                        ratio.clamp(0.1, 0.9)
                    } else {
                        0.5
                    },
                    first: Box::new(first),
                    second: Box::new(second),
                }),
                (Some(node), None) | (None, Some(node)) => Some(node),
                (None, None) => None,
            },
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SavedSession {
    pub id: SessionId,
    #[serde(default)]
    pub snapshot_id: String,
    pub title: String,
    pub icon: String,
    pub cwd: String,
    #[serde(default)]
    pub bg_override: Option<[u8; 3]>,
    #[serde(default)]
    pub palette_override: Option<String>,
}

#[derive(Deserialize)]
struct LegacyWorkspaceState {
    active_group_index: usize,
    groups: Vec<LegacyGroup>,
}
#[derive(Deserialize)]
struct LegacyGroup {
    name: String,
    icon: String,
    default_bg: [u8; 3],
    active_session_index: Option<usize>,
    sessions: Vec<LegacySession>,
}
#[derive(Deserialize)]
struct LegacySession {
    #[serde(default)]
    snapshot_id: String,
    title: String,
    icon: String,
    cwd: String,
    #[serde(default)]
    bg_override: Option<[u8; 3]>,
    #[serde(default)]
    palette_override: Option<String>,
    pinned: bool,
}

impl From<LegacyWorkspaceState> for SavedWorkspaceState {
    fn from(legacy: LegacyWorkspaceState) -> Self {
        let mut sessions = Vec::new();
        let groups = legacy
            .groups
            .into_iter()
            .map(|group| {
                let mut tabs = Vec::new();
                let mut ids = Vec::new();
                for session in group.sessions {
                    let id = Uuid::new_v4();
                    ids.push(id);
                    tabs.push(SavedTab {
                        id: Uuid::new_v4(),
                        name: None,
                        pinned: session.pinned,
                        focused_session_id: id,
                        layout: SplitNode::Leaf { session_id: id },
                    });
                    sessions.push(SavedSession {
                        id,
                        snapshot_id: session.snapshot_id,
                        title: session.title,
                        icon: session.icon,
                        cwd: session.cwd,
                        bg_override: session.bg_override,
                        palette_override: session.palette_override,
                    });
                }
                SavedGroup {
                    name: group.name,
                    icon: group.icon,
                    default_bg: group.default_bg,
                    active_session_id: group.active_session_index.and_then(|i| ids.get(i).copied()),
                    last_cwd: None,
                    tabs,
                }
            })
            .collect();
        Self {
            active_group_index: legacy.active_group_index,
            groups,
            sessions,
        }
    }
}

impl SavedWorkspaceState {
    pub fn path() -> PathBuf {
        super::state_dir().join("workspace.toml")
    }
    pub fn load() -> Option<Self> {
        Self::parse(&fs::read_to_string(Self::path()).ok()?)
    }
    pub fn parse(raw: &str) -> Option<Self> {
        let value: toml::Value = toml::from_str(raw).ok()?;
        let is_new = value.get("sessions").is_some()
            || value
                .get("groups")
                .and_then(toml::Value::as_array)
                .is_some_and(|groups| groups.iter().any(|group| group.get("tabs").is_some()));
        let mut state = if is_new {
            toml::from_str::<Self>(raw).ok()?
        } else {
            Self::from(toml::from_str::<LegacyWorkspaceState>(raw).ok()?)
        };
        if state.groups.is_empty() {
            return None;
        }
        state.repair();
        Some(state)
    }
    fn repair(&mut self) {
        let mut valid = HashSet::new();
        self.sessions.retain(|session| valid.insert(session.id));
        let mut seen = HashSet::new();
        let mut tab_ids = HashSet::new();
        for group in &mut self.groups {
            group.tabs.retain_mut(|tab| {
                if !tab_ids.insert(tab.id) {
                    tab.id = Uuid::new_v4();
                }
                let Some(layout) = tab.layout.clone().repair(&valid, &mut seen) else {
                    return false;
                };
                tab.layout = layout;
                if !tab.layout.contains(tab.focused_session_id) {
                    let mut leaves = Vec::new();
                    tab.layout.leaves(&mut leaves);
                    tab.focused_session_id = leaves[0];
                }
                if matches!(tab.layout, SplitNode::Leaf { .. }) {
                    tab.name = None;
                }
                true
            });
            if !group.tabs.iter().any(|tab| {
                group
                    .active_session_id
                    .is_some_and(|id| tab.layout.contains(id))
            }) {
                group.active_session_id = group.tabs.first().map(|tab| tab.focused_session_id);
            }
        }
        if let Some(group) = self.groups.first_mut() {
            for session in &self.sessions {
                if seen.insert(session.id) {
                    group.tabs.push(SavedTab {
                        id: Uuid::new_v4(),
                        name: None,
                        pinned: false,
                        focused_session_id: session.id,
                        layout: SplitNode::Leaf {
                            session_id: session.id,
                        },
                    });
                }
            }
            if group.active_session_id.is_none() {
                group.active_session_id = group.tabs.first().map(|tab| tab.focused_session_id);
            }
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn split_edits_and_round_trip() {
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        let c = Uuid::new_v4();
        let mut layout = SplitNode::Leaf { session_id: a };
        assert!(layout.insert(a, b, SplitOrientation::Horizontal, false));
        assert!(layout.insert(b, c, SplitOrientation::Vertical, true));
        assert_eq!(
            {
                let mut ids = Vec::new();
                layout.leaves(&mut ids);
                ids
            },
            vec![a, c, b]
        );
        let encoded = toml::to_string(&SavedTab {
            id: Uuid::new_v4(),
            name: None,
            pinned: true,
            focused_session_id: b,
            layout: layout.clone(),
        })
        .unwrap();
        let decoded: SavedTab = toml::from_str(&encoded).unwrap();
        assert_eq!(decoded.layout, layout);
        assert_eq!(
            layout.remove(b).unwrap().remove(c).unwrap(),
            SplitNode::Leaf { session_id: a }
        );
    }
    #[test]
    fn legacy_migration_keeps_snapshots_and_pin() {
        let state = SavedWorkspaceState::parse("active_group_index = 0\n[[groups]]\nname = 'Work'\nicon = 'folder-symbolic'\ndefault_bg = [1, 2, 3]\nactive_session_index = 0\n[[groups.sessions]]\nsnapshot_id = 'old-output'\ntitle = 'Shell'\nicon = 'utilities-terminal-symbolic'\ncwd = '/tmp'\npinned = true\n").unwrap();
        assert_eq!(state.groups[0].tabs.len(), 1);
        assert!(state.groups[0].tabs[0].pinned);
        assert_eq!(state.sessions[0].snapshot_id, "old-output");
        assert_eq!(
            state.groups[0].active_session_id,
            Some(state.sessions[0].id)
        );
    }
    #[test]
    fn malformed_references_restore_orphaned_sessions() {
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        let mut state = SavedWorkspaceState {
            active_group_index: 0,
            groups: vec![SavedGroup {
                name: "Work".into(),
                icon: "folder-symbolic".into(),
                default_bg: [1, 2, 3],
                active_session_id: Some(b),
                last_cwd: None,
                tabs: vec![SavedTab {
                    id: Uuid::new_v4(),
                    name: Some("Broken".into()),
                    pinned: true,
                    focused_session_id: b,
                    layout: SplitNode::Split {
                        orientation: SplitOrientation::Horizontal,
                        ratio: 1.4,
                        first: Box::new(SplitNode::Leaf { session_id: a }),
                        second: Box::new(SplitNode::Leaf { session_id: a }),
                    },
                }],
            }],
            sessions: [a, b]
                .into_iter()
                .map(|id| SavedSession {
                    id,
                    snapshot_id: id.to_string(),
                    title: "Shell".into(),
                    icon: "utilities-terminal-symbolic".into(),
                    cwd: "/tmp".into(),
                    bg_override: None,
                    palette_override: None,
                })
                .collect(),
        };
        state.repair();
        assert_eq!(state.groups[0].tabs.len(), 2);
        assert_eq!(
            state.groups[0].tabs[0].layout,
            SplitNode::Leaf { session_id: a }
        );
        assert!(state.groups[0].tabs[0].name.is_none());
        assert_eq!(
            state.groups[0].tabs[1].layout,
            SplitNode::Leaf { session_id: b }
        );
        let encoded = toml::to_string_pretty(&state).unwrap();
        assert_eq!(
            SavedWorkspaceState::parse(&encoded).unwrap().groups[0]
                .tabs
                .len(),
            2
        );
    }
}
