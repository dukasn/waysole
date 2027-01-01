use crate::color::Rgb;
use crate::context_menu::{append_context_action, attach_context_menu, make_context_popover};
use crate::palette::{PALETTES, find_palette};
use crate::persistence::{
    SavedGroup, SavedSession, SavedTab, SavedWorkspaceState, SessionId, SplitNode,
    SplitOrientation, TabId, WorkingDirectoryMode, array_to_rgb, load_scrollback_zst,
    remove_scrollback_zst, rgb_to_array, save_scrollback_zst,
};
use crate::session::{SessionEvent, TerminalSessionPane, TerminalTheme};
use crate::ui_tokens::*;
use adw::prelude::*;
use gtk::gio;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;
use uuid::Uuid;

const WORKSPACE_PRESETS: [(&str, Rgb); 5] = [
    ("view-grid-symbolic", Rgb(25, 26, 31)),
    ("folder-symbolic", Rgb(28, 34, 46)),
    ("network-server-symbolic", Rgb(38, 28, 36)),
    ("utilities-terminal-symbolic", Rgb(26, 38, 33)),
    ("preferences-system-symbolic", Rgb(36, 33, 27)),
];

const ICON_CHOICES: [(&str, &str); 10] = [
    ("utilities-terminal-symbolic", "Terminal"),
    ("view-grid-symbolic", "Grid"),
    ("folder-symbolic", "Folder"),
    ("network-server-symbolic", "Server"),
    ("computer-symbolic", "Workstation"),
    ("preferences-system-symbolic", "System"),
    ("system-run-symbolic", "Runner"),
    ("starred-symbolic", "Starred"),
    ("text-x-generic-symbolic", "Notes"),
    ("user-home-symbolic", "Home"),
];

fn normalize_palette_id(palette_id: Option<String>) -> Option<String> {
    palette_id.filter(|id| PALETTES.iter().any(|palette| palette.id == id))
}

fn chrome_backgrounds(
    palette_bg: Rgb,
    bg_override: Option<Rgb>,
    sync_header_bg: bool,
    sidebar_contrast: bool,
) -> (Rgb, Rgb) {
    let chrome_bg = if sync_header_bg {
        bg_override.unwrap_or(palette_bg)
    } else {
        palette_bg
    };
    let sidebar_bg = if sidebar_contrast {
        chrome_bg
    } else {
        palette_bg
    };
    (chrome_bg, sidebar_bg)
}

pub struct SessionEntry {
    pub id: usize,
    pub persistent_id: SessionId,
    pub tab_id: TabId,
    pub snapshot_id: String,
    pub group_id: usize,
    pub title: String,
    pub icon: String,
    pub cwd: String,
    pub bg_override: Option<Rgb>,
    pub palette_override: Option<String>,
    pub pinned: bool,
    pub pane: Rc<TerminalSessionPane>,
    pub tab_page: adw::TabPage,
    pub expanded_row: adw::ActionRow,
    pub row_icon: gtk::Image,
    pub pane_focus_dot: gtk::Box,
    pub shortcut_badge: gtk::Label,
    pub pinned_tile: gtk::ToggleButton,
    pub pinned_tile_icon: gtk::Image,
    pub compact_button: gtk::ToggleButton,
}

pub struct WorkspaceGroup {
    pub id: usize,
    pub name: String,
    pub icon: String,
    pub default_bg: Rgb,
    pub active_session_id: Option<usize>,
    pub last_cwd: Option<String>,
    pub session_ids: Vec<usize>,
    pub tab_ids: Vec<TabId>,
    pub expanded_page: gtk::Box,
    pub pinned_flow: gtk::FlowBox,
    pub pinned_empty: gtk::Label,
    pub pinned_separator: gtk::Separator,
    pub expanded_list: gtk::ListBox,
    pub compact_list: gtk::Box,
    pub compact_pinned_separator: gtk::Separator,
    pub switcher_button: gtk::ToggleButton,
    pub compact_switcher_button: gtk::ToggleButton,
}

pub struct WorkspaceUi {
    pub tab_view: adw::TabView,
    pub content_view_stack: gtk::Stack,
    pub window_stack: gtk::Stack,
    pub overview_sections: gtk::Box,
    pub toast_overlay: adw::ToastOverlay,
    pub content_title: adw::WindowTitle,
    pub expanded_groups_stack: gtk::Stack,
    pub compact_groups_stack: gtk::Stack,
    pub switcher_strip: gtk::Box,
    pub compact_switcher_strip: gtk::Box,
    pub css_provider: gtk::CssProvider,
    pub update_css: fn(&gtk::CssProvider, Rgb, Rgb, bool),
    pub sync_header_bg: Rc<Cell<bool>>,
    pub sidebar_contrast: Cell<bool>,
    pub active_palette: Rc<RefCell<String>>,
    pub terminal_theme: Rc<RefCell<TerminalTheme>>,
    pub cwd_memory_mode: Rc<Cell<WorkingDirectoryMode>>,
    pub default_cwd: Rc<RefCell<String>>,
    pub restore_on_startup: bool,
    pub restore_scrollback: Rc<Cell<bool>>,
    pub on_session_activated: Rc<dyn Fn()>,
    pub narrow_tiling: Rc<Cell<bool>>,
}

pub struct SessionTab {
    pub id: TabId,
    pub group_id: usize,
    pub name: Option<String>,
    pub pinned: bool,
    pub focused_session_id: SessionId,
    pub layout: SplitNode,
    pub page: adw::TabPage,
    pub root: gtk::Box,
    pub representative: usize,
    pub grouped_row: Option<gtk::ListBoxRow>,
}

struct WorkspaceState {
    next_group_id: usize,
    next_session_id: usize,
    active_group_id: usize,
    groups: Vec<WorkspaceGroup>,
    sessions: HashMap<usize, SessionEntry>,
    tabs: HashMap<TabId, SessionTab>,
}

mod context_menu;
mod groups;
mod overview;
mod session_actions;
mod sessions;
mod tabs;
mod widgets;

pub(crate) use tabs::TileEdge;
use widgets::*;

/// Manages workspaces (groups), tab sessions, and synchronized sidebar/content transitions.
#[derive(Clone)]
pub struct WorkspaceController {
    state: Rc<RefCell<WorkspaceState>>,
    ui: Rc<WorkspaceUi>,
    overview_css: gtk::CssProvider,
    syncing: Rc<Cell<bool>>,
    save_scheduled: Rc<Cell<bool>>,
}

impl WorkspaceController {
    pub fn new(ui: WorkspaceUi) -> Self {
        let overview_css = gtk::CssProvider::new();
        gtk::style_context_add_provider_for_display(
            &gtk::gdk::Display::default().expect("GTK display unavailable"),
            &overview_css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        let controller = Self {
            state: Rc::new(RefCell::new(WorkspaceState {
                next_group_id: 1,
                next_session_id: 1,
                active_group_id: 0,
                groups: Vec::new(),
                sessions: HashMap::new(),
                tabs: HashMap::new(),
            })),
            ui: Rc::new(ui),
            overview_css,
            syncing: Rc::new(Cell::new(false)),
            save_scheduled: Rc::new(Cell::new(false)),
        };

        controller.wire_tab_view();
        controller.restore_or_init();
        {
            let controller_weak = controller.clone();
            gtk::glib::timeout_add_local(Duration::from_secs(5), move || {
                controller_weak.save_scrollback_now();
                gtk::glib::ControlFlow::Continue
            });
        }
        controller
    }

    fn restore_or_init(&self) {
        if self.ui.restore_on_startup
            && let Some(saved) = SavedWorkspaceState::load()
        {
            let restore_scroll = self.ui.restore_scrollback.get();
            let mut created_group_ids = Vec::with_capacity(saved.groups.len());
            for saved_group in &saved.groups {
                let gid = self.create_group_raw(
                    saved_group.name.clone(),
                    saved_group.icon.clone(),
                    array_to_rgb(saved_group.default_bg),
                );
                if let Some(group) = self
                    .state
                    .borrow_mut()
                    .groups
                    .iter_mut()
                    .find(|g| g.id == gid)
                {
                    group.last_cwd = saved_group.last_cwd.clone();
                }
                let mut group_session_ids = Vec::new();
                for tab in &saved_group.tabs {
                    tab.layout.leaves(&mut group_session_ids);
                }
                for session_uuid in group_session_ids {
                    let Some(saved_session) = saved.sessions.iter().find(|s| s.id == session_uuid)
                    else {
                        continue;
                    };
                    let sid = self.create_session_raw(
                        gid,
                        Some(saved_session.id),
                        saved_session.snapshot_id.clone(),
                        saved_session.title.clone(),
                        saved_session.icon.clone(),
                        saved_session.cwd.clone(),
                        saved_session.bg_override.map(array_to_rgb),
                        normalize_palette_id(saved_session.palette_override.clone()),
                        false,
                        false,
                    );
                    if restore_scroll
                        && !saved_session.snapshot_id.is_empty()
                        && let Some(bytes) = load_scrollback_zst(&saved_session.snapshot_id)
                        && let Some(entry) = self.state.borrow().sessions.get(&sid)
                    {
                        entry.pane.restore_snapshot_bytes(&bytes);
                    }
                    let _ = sid;
                }
                self.restore_group_tabs(gid, &saved_group.tabs);
                if let Some(active_uuid) = saved_group.active_session_id
                    && let Some(sid) = self.session_by_uuid(active_uuid)
                    && let Some(group) = self
                        .state
                        .borrow_mut()
                        .groups
                        .iter_mut()
                        .find(|g| g.id == gid)
                {
                    group.active_session_id = Some(sid);
                }
                created_group_ids.push(gid);
            }
            if let Some(&active_gid) = created_group_ids
                .get(saved.active_group_index)
                .or_else(|| created_group_ids.first())
            {
                self.switch_group(active_gid);
                return;
            }
        }
        self.create_group(Some("Default workspace".to_string()), false);
    }

    pub fn save_now(&self) {
        self.save_scheduled.set(false);
        let snapshot = {
            let state = self.state.borrow();
            let active_group_index = state
                .groups
                .iter()
                .position(|g| g.id == state.active_group_id)
                .unwrap_or(0);
            let groups = state
                .groups
                .iter()
                .map(|group| {
                    let active_session_id = group
                        .active_session_id
                        .and_then(|id| state.sessions.get(&id))
                        .map(|s| s.persistent_id);
                    let tabs = group
                        .tab_ids
                        .iter()
                        .filter_map(|id| state.tabs.get(id))
                        .map(|tab| SavedTab {
                            id: tab.id,
                            name: tab.name.clone(),
                            pinned: tab.pinned,
                            focused_session_id: tab.focused_session_id,
                            layout: tab.layout.clone(),
                        })
                        .collect();
                    SavedGroup {
                        name: group.name.clone(),
                        icon: group.icon.clone(),
                        default_bg: rgb_to_array(group.default_bg),
                        active_session_id,
                        last_cwd: group.last_cwd.clone(),
                        tabs,
                    }
                })
                .collect();
            let sessions = state
                .groups
                .iter()
                .flat_map(|group| group.session_ids.iter())
                .filter_map(|id| state.sessions.get(id))
                .map(|s| SavedSession {
                    id: s.persistent_id,
                    snapshot_id: s.snapshot_id.clone(),
                    title: s.title.clone(),
                    icon: s.icon.clone(),
                    cwd: s.cwd.clone(),
                    bg_override: s.bg_override.map(rgb_to_array),
                    palette_override: s.palette_override.clone(),
                })
                .collect();
            SavedWorkspaceState {
                active_group_index,
                groups,
                sessions,
            }
        };
        snapshot.save();
        self.save_scrollback_now();
    }

    pub fn save_scrollback_now(&self) {
        if !self.ui.restore_scrollback.get() {
            return;
        }
        let targets: Vec<(String, Rc<TerminalSessionPane>)> = {
            let state = self.state.borrow();
            state
                .sessions
                .values()
                .filter(|s| s.pane.has_started())
                .map(|s| (s.snapshot_id.clone(), s.pane.clone()))
                .collect()
        };
        for (snapshot_id, pane) in targets {
            if let Some(bytes) = pane.encode_snapshot_bytes() {
                save_scrollback_zst(&snapshot_id, &bytes);
            }
        }
    }

    fn mark_dirty(&self) {
        if self.save_scheduled.replace(true) {
            return;
        }
        let controller = self.clone();
        gtk::glib::timeout_add_local_once(Duration::from_millis(300), move || {
            controller.save_now();
        });
    }

    pub fn show_toast(&self, message: &str) {
        self.ui.toast_overlay.add_toast(adw::Toast::new(message));
    }

    pub fn reset_all(&self) {
        SavedWorkspaceState::clear();
        let (groups, pages) = {
            let mut state = self.state.borrow_mut();
            let pages: Vec<adw::TabPage> = state.tabs.drain().map(|(_, tab)| tab.page).collect();
            state.sessions.clear();
            let groups = std::mem::take(&mut state.groups);
            state.next_group_id = 1;
            state.next_session_id = 1;
            state.active_group_id = 0;
            (groups, pages)
        };

        self.syncing.set(true);
        for page in pages {
            self.ui.tab_view.close_page(&page);
        }
        self.syncing.set(false);

        for group in groups {
            self.ui.expanded_groups_stack.remove(&group.expanded_page);
            self.ui.compact_groups_stack.remove(&group.compact_list);
            self.ui.switcher_strip.remove(&group.switcher_button);
            self.ui
                .compact_switcher_strip
                .remove(&group.compact_switcher_button);
        }

        self.create_group(Some("Default workspace".to_string()), false);
        self.refresh_overview_if_open();
        self.show_toast("Workspace state reset");
    }

    fn update_chrome_css(&self, palette_override: Option<&str>, bg_override: Option<Rgb>) {
        let default_palette = self.ui.active_palette.borrow();
        let palette_id = palette_override.unwrap_or(default_palette.as_str());
        let palette_bg = find_palette(palette_id).bg;
        let contrast = self.ui.sidebar_contrast.get();
        let (chrome_bg, sidebar_bg) = chrome_backgrounds(
            palette_bg,
            bg_override,
            self.ui.sync_header_bg.get(),
            contrast,
        );
        (self.ui.update_css)(&self.ui.css_provider, chrome_bg, sidebar_bg, contrast);
    }

    pub fn set_sidebar_contrast(&self, contrast: bool) {
        self.ui.sidebar_contrast.set(contrast);
        self.refresh_active_chrome();
    }

    pub fn clear_active_bg_override(&self) {
        let changed = {
            let mut state = self.state.borrow_mut();
            let active_group_id = state.active_group_id;
            let active_sid = state
                .groups
                .iter()
                .find(|g| g.id == active_group_id)
                .and_then(|g| g.active_session_id);
            if let Some(sid) = active_sid
                && let Some(session) = state.sessions.get_mut(&sid)
                && session.bg_override.is_some()
            {
                session.bg_override = None;
                true
            } else {
                false
            }
        };
        if changed {
            self.mark_dirty();
        }
    }

    pub fn refresh_active_chrome(&self) {
        let (palette_override, bg_override) = {
            let state = self.state.borrow();
            let active_group_id = state.active_group_id;
            let active_session_id = state
                .groups
                .iter()
                .find(|g| g.id == active_group_id)
                .and_then(|g| g.active_session_id);
            active_session_id
                .and_then(|sid| state.sessions.get(&sid))
                .map(|session| (session.palette_override.clone(), session.bg_override))
                .unwrap_or((None, None))
        };
        self.update_chrome_css(palette_override.as_deref(), bg_override);
        self.refresh_terminal_views();
        self.refresh_overview_if_open();
    }

    pub fn refresh_terminal_views(&self) {
        let panes: Vec<Rc<TerminalSessionPane>> = {
            let state = self.state.borrow();
            state.sessions.values().map(|s| s.pane.clone()).collect()
        };
        for pane in panes {
            pane.queue_draw();
        }
    }

    fn wire_tab_view(&self) {
        let controller = self.clone();
        self.ui.tab_view.connect_selected_page_notify(move |view| {
            if controller.syncing.get() {
                return;
            }
            let Some(page) = view.selected_page() else {
                return;
            };
            let found = {
                let state = controller.state.borrow();
                state
                    .tabs
                    .values()
                    .find(|tab| tab.page == page)
                    .and_then(|tab| {
                        state
                            .sessions
                            .values()
                            .find(|s| s.persistent_id == tab.focused_session_id)
                            .map(|session| (session.id, session.group_id))
                    })
            };
            if let Some((session_id, group_id)) = found {
                controller.select_session(group_id, session_id);
            }
        });
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
