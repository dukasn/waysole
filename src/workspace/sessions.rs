use super::*;

type ActiveSessionUpdate = (Option<String>, Option<Rgb>, Option<(String, String)>);

impl WorkspaceController {
    pub fn focus_active_session(&self) {
        let pane = {
            let state = self.state.borrow();
            state
                .groups
                .iter()
                .find(|group| group.id == state.active_group_id)
                .and_then(|group| group.active_session_id)
                .and_then(|session_id| state.sessions.get(&session_id))
                .map(|session| session.pane.clone())
        };
        if let Some(pane) = pane {
            pane.focus();
        }
    }

    pub fn create_session_in_active_group(&self) -> usize {
        let group_id = self.state.borrow().active_group_id;
        let session_id = self.create_session(group_id, true);
        self.select_created_session(group_id, session_id);
        session_id
    }

    pub(super) fn create_session(&self, group_id: usize, announce: bool) -> usize {
        self.create_session_with_source(group_id, None, announce)
    }

    pub(super) fn create_session_with_source(
        &self,
        group_id: usize,
        source_session_id: Option<usize>,
        announce: bool,
    ) -> usize {
        let (title, group_last_cwd, source_cwd) = {
            let state = self.state.borrow();
            let id = state.next_session_id;
            let title = if id == 1 {
                "Local Session".to_string()
            } else {
                format!("Session {id}")
            };
            let group_last_cwd = state
                .groups
                .iter()
                .find(|g| g.id == group_id)
                .and_then(|g| g.last_cwd.clone());
            let source_cwd = source_session_id
                .and_then(|sid| state.sessions.get(&sid))
                .map(|s| s.cwd.clone());
            (title, group_last_cwd, source_cwd)
        };
        let mode = self.ui.cwd_memory_mode.get();
        let default_cwd = self.ui.default_cwd.borrow();
        let cwd = resolve_new_session_cwd(
            mode,
            group_last_cwd.as_deref(),
            source_cwd.as_deref(),
            default_cwd.as_str(),
        );
        drop(default_cwd);
        let sid = self.create_session_raw(
            group_id,
            None,
            String::new(),
            title,
            "utilities-terminal-symbolic".to_string(),
            cwd,
            None,
            None,
            false,
            announce,
        );
        self.mark_dirty();
        sid
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn create_session_raw(
        &self,
        group_id: usize,
        persistent_id: Option<SessionId>,
        snapshot_id: String,
        title: String,
        icon: String,
        cwd: String,
        bg_override: Option<Rgb>,
        palette_override: Option<String>,
        pinned: bool,
        announce: bool,
    ) -> usize {
        let session_id = {
            let mut state = self.state.borrow_mut();
            let id = state.next_session_id;
            state.next_session_id += 1;
            id
        };
        let persistent_id = persistent_id.unwrap_or_else(Uuid::new_v4);
        let tab_id = Uuid::new_v4();
        let snapshot_id = if snapshot_id.is_empty() {
            let ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            format!("s-{ms}-{session_id}")
        } else {
            snapshot_id
        };
        let pane = Rc::new(TerminalSessionPane::new(
            &cwd,
            self.ui.terminal_theme.clone(),
            {
                let controller = self.clone();
                move |event| controller.handle_session_event(session_id, event)
            },
            {
                let controller = self.clone();
                move |menu, actions| {
                    controller.append_terminal_session_menu(menu, actions, session_id);
                }
            },
        ));
        pane.connect_focus({
            let controller = self.clone();
            move || controller.on_pane_focused(session_id)
        });
        pane.set_palette_override(palette_override.clone());
        let tab_root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        tab_root.set_hexpand(true);
        tab_root.set_vexpand(true);
        let tab_page = self.ui.tab_view.append(&tab_root);
        tab_page.set_title(&title);
        tab_page.set_icon(Some(&gtk::gio::ThemedIcon::new(&icon)));

        let expanded_row = adw::ActionRow::builder()
            .title(&title)
            .title_lines(1)
            .build();
        expanded_row.set_tooltip_text(Some(&format!("{title} — {cwd}")));
        let row_icon = gtk::Image::from_icon_name(&icon);
        expanded_row.add_prefix(&row_icon);
        expanded_row.set_activatable(true);
        expanded_row.set_visible(!pinned);

        let pane_focus_dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        pane_focus_dot.add_css_class("pane-focus-dot");
        pane_focus_dot.set_valign(gtk::Align::Center);
        pane_focus_dot.set_visible(false);
        expanded_row.add_suffix(&pane_focus_dot);

        let shortcut_badge = gtk::Label::new(None);
        shortcut_badge.add_css_class("session-index-badge");
        shortcut_badge.set_valign(gtk::Align::Center);
        shortcut_badge.set_visible(false);
        expanded_row.add_suffix(&shortcut_badge);

        let close_button = gtk::Button::from_icon_name("window-close-symbolic");
        close_button.add_css_class("flat");
        close_button.add_css_class("circular");
        close_button.add_css_class("session-close-button");
        close_button.set_valign(gtk::Align::Center);
        close_button.set_tooltip_text(Some("Close session (Ctrl+Shift+W)"));
        {
            let controller = self.clone();
            close_button.connect_clicked(move |_| {
                controller.close_session(session_id);
            });
        }
        expanded_row.add_suffix(&close_button);
        attach_context_menu(&expanded_row, {
            let controller = self.clone();
            move |anchor| controller.build_session_menu(session_id, anchor)
        });
        {
            let drag = gtk::DragSource::new();
            drag.set_actions(gtk::gdk::DragAction::MOVE);
            drag.connect_prepare(move |_, _, _| {
                Some(gtk::gdk::ContentProvider::for_value(
                    &persistent_id.to_string().to_value(),
                ))
            });
            let controller = self.clone();
            drag.connect_drag_begin(move |_, drag| {
                let state = controller.state.borrow();
                if let Some(session) = state.sessions.get(&session_id) {
                    let icon = gtk::DragIcon::for_drag(drag);
                    icon.set_child(Some(&session_drag_preview(&session.title, &session.icon)));
                    drag.set_hotspot(-12, -12);
                }
            });
            expanded_row.add_controller(drag);
        }

        let (pinned_tile, pinned_tile_icon) = pinned_session_button(&title, &cwd, &icon);
        pinned_tile.set_visible(pinned);
        self.attach_singleton_drag(&pinned_tile, session_id, persistent_id);
        {
            let controller = self.clone();
            pinned_tile.connect_clicked(move |button| {
                if controller.syncing.get() {
                    return;
                }
                if !button.is_active() {
                    controller.syncing.set(true);
                    button.set_active(true);
                    controller.syncing.set(false);
                    return;
                }
                let current_group = controller
                    .state
                    .borrow()
                    .sessions
                    .get(&session_id)
                    .map(|session| session.group_id)
                    .unwrap_or(group_id);
                controller.select_session(current_group, session_id);
            });
        }
        attach_context_menu(&pinned_tile, {
            let controller = self.clone();
            move |anchor| controller.build_session_menu(session_id, anchor)
        });

        let compact_button = gtk::ToggleButton::new();
        compact_button.set_icon_name(&icon);
        compact_button.set_tooltip_text(Some(&format!("{title} — {cwd}")));
        compact_button.add_css_class("sidebar-rail-control");
        compact_button.set_size_request(SIDEBAR_CONTROL_SIZE, SIDEBAR_CONTROL_SIZE);
        compact_button.set_halign(gtk::Align::Center);
        compact_button.set_valign(gtk::Align::Center);
        self.attach_singleton_drag(&compact_button, session_id, persistent_id);
        {
            let controller = self.clone();
            compact_button.connect_clicked(move |button| {
                if controller.syncing.get() {
                    return;
                }
                if !button.is_active() {
                    controller.syncing.set(true);
                    button.set_active(true);
                    controller.syncing.set(false);
                    return;
                }
                let current_group = controller
                    .state
                    .borrow()
                    .sessions
                    .get(&session_id)
                    .map(|session| session.group_id)
                    .unwrap_or(group_id);
                controller.select_session(current_group, session_id);
            });
        }
        attach_context_menu(&compact_button, {
            let controller = self.clone();
            move |anchor| controller.build_session_menu(session_id, anchor)
        });

        {
            let mut state = self.state.borrow_mut();
            if let Some(group) = state.groups.iter_mut().find(|group| group.id == group_id) {
                insert_pinned_session(&group.pinned_flow, &pinned_tile);
                group.expanded_list.append(&expanded_row);
                group.compact_list.append(&compact_button);
                group.session_ids.push(session_id);
                group.tab_ids.push(tab_id);
            }
            state.tabs.insert(
                tab_id,
                SessionTab {
                    id: tab_id,
                    group_id,
                    name: None,
                    pinned,
                    focused_session_id: persistent_id,
                    layout: SplitNode::Leaf {
                        session_id: persistent_id,
                    },
                    page: tab_page.clone(),
                    root: tab_root,
                    representative: session_id,
                    grouped_row: None,
                },
            );
            state.sessions.insert(
                session_id,
                SessionEntry {
                    id: session_id,
                    persistent_id,
                    tab_id,
                    snapshot_id,
                    group_id,
                    title: title.clone(),
                    icon,
                    cwd,
                    bg_override,
                    palette_override,
                    pinned,
                    pane,
                    tab_page,
                    expanded_row,
                    row_icon,
                    pane_focus_dot,
                    shortcut_badge,
                    pinned_tile,
                    pinned_tile_icon,
                    compact_button,
                },
            );
        }
        self.render_tab(tab_id);
        self.refresh_pinned_visibility(group_id);
        self.refresh_session_badges(group_id);

        if announce {
            self.ui
                .toast_overlay
                .add_toast(adw::Toast::new(&format!("Opened · {title}")));
        }
        self.refresh_overview_if_open();

        session_id
    }

    pub fn close_active_session(&self) {
        let active_session_id = {
            let state = self.state.borrow();
            state
                .groups
                .iter()
                .find(|group| group.id == state.active_group_id)
                .and_then(|group| group.active_session_id)
        };
        if let Some(session_id) = active_session_id {
            self.close_session(session_id);
        }
    }

    pub fn close_session(&self, session_id: usize) {
        let removal = {
            let mut state = self.state.borrow_mut();
            let Some(entry) = state.sessions.remove(&session_id) else {
                return;
            };
            let was_active = state
                .groups
                .iter()
                .find(|g| g.id == entry.group_id)
                .and_then(|g| g.active_session_id)
                == Some(session_id);
            let tab_id = entry.tab_id;
            let mut next_session_id = None;
            if let Some(group) = state
                .groups
                .iter_mut()
                .find(|group| group.id == entry.group_id)
            {
                remove_pinned_session(&group.pinned_flow, &entry.pinned_tile);
                if let Some(parent) = entry
                    .expanded_row
                    .parent()
                    .and_then(|w| w.downcast::<gtk::ListBox>().ok())
                {
                    parent.unselect_row(&entry.expanded_row);
                    parent.remove(&entry.expanded_row);
                }
                remove_from_box_parent(&entry.compact_button);
                if let Some(pos) = group.session_ids.iter().position(|&id| id == session_id) {
                    group.session_ids.remove(pos);
                    next_session_id = group
                        .session_ids
                        .get(pos.min(group.session_ids.len().saturating_sub(1)))
                        .copied();
                }
            }
            let mut close_page = None;
            let mut render = false;
            if let Some(original) = state.tabs.get(&tab_id).map(|tab| tab.layout.clone()) {
                if let Some(layout) = original.remove(entry.persistent_id) {
                    let mut members = Vec::new();
                    layout.leaves(&mut members);
                    let representative = state
                        .sessions
                        .values()
                        .find(|s| s.persistent_id == members[0])
                        .map(|s| s.id)
                        .unwrap();
                    let tab = state.tabs.get_mut(&tab_id).unwrap();
                    tab.layout = layout;
                    if !tab.layout.contains(tab.focused_session_id) {
                        tab.focused_session_id = members[0];
                    }
                    if matches!(tab.layout, SplitNode::Leaf { .. }) {
                        tab.name = None;
                    }
                    tab.representative = representative;
                    let pinned = tab.pinned;
                    let focused_id = tab.focused_session_id;
                    if pinned {
                        state.sessions.get_mut(&representative).unwrap().pinned = true;
                    }
                    next_session_id = state
                        .sessions
                        .values()
                        .find(|s| s.persistent_id == focused_id)
                        .map(|s| s.id)
                        .or(next_session_id);
                    render = true;
                } else {
                    close_page = state.tabs.remove(&tab_id).map(|t| t.page);
                    if let Some(group) = state.groups.iter_mut().find(|g| g.id == entry.group_id) {
                        group.tab_ids.retain(|id| *id != tab_id);
                    }
                }
            }
            if let Some(group) = state.groups.iter_mut().find(|g| g.id == entry.group_id)
                && group.active_session_id == Some(session_id)
            {
                group.active_session_id = next_session_id;
            }
            (
                entry.group_id,
                entry.snapshot_id,
                tab_id,
                close_page,
                render,
                next_session_id,
                was_active,
            )
        };

        let (group_id, snapshot_id, tab_id, close_page, render, next_session_id, was_active) =
            removal;
        remove_scrollback_zst(&snapshot_id);
        if render {
            self.render_tab(tab_id);
        }
        if let Some(page) = close_page {
            self.syncing.set(true);
            self.ui.tab_view.close_page(&page);
            self.syncing.set(false);
        }
        self.refresh_tab_sidebar(group_id);
        self.refresh_pinned_visibility(group_id);
        self.refresh_session_badges(group_id);
        let active_group_id = self.state.borrow().active_group_id;
        if active_group_id == group_id && was_active {
            if let Some(next_id) = next_session_id {
                self.select_session(group_id, next_id);
            } else {
                self.select_empty_group(group_id);
            }
        }

        self.refresh_overview_if_open();
        self.mark_dirty();
    }

    pub fn switch_group(&self, group_id: usize) {
        let target_session_id = {
            let state = self.state.borrow();
            let Some(group) = state.groups.iter().find(|group| group.id == group_id) else {
                return;
            };
            group
                .active_session_id
                .or_else(|| group.session_ids.first().copied())
        };
        if let Some(session_id) = target_session_id {
            self.select_session(group_id, session_id);
        } else {
            self.select_empty_group(group_id);
        }
    }

    pub(super) fn select_empty_group(&self, group_id: usize) {
        let snapshot = {
            let mut state = self.state.borrow_mut();
            state.active_group_id = group_id;
            let Some(group) = state.groups.iter().find(|group| group.id == group_id) else {
                return;
            };
            let group_name = group.name.clone();
            let default_bg = group.default_bg;
            let switchers: Vec<(usize, gtk::ToggleButton, gtk::ToggleButton)> = state
                .groups
                .iter()
                .map(|g| {
                    (
                        g.id,
                        g.switcher_button.clone(),
                        g.compact_switcher_button.clone(),
                    )
                })
                .collect();
            (group_name, default_bg, switchers)
        };

        let (group_name, default_bg, switchers) = snapshot;
        self.syncing.set(true);
        let page_name = format!("group-{group_id}");
        self.ui
            .expanded_groups_stack
            .set_visible_child_name(&page_name);
        self.ui
            .compact_groups_stack
            .set_visible_child_name(&page_name);
        self.ui.content_view_stack.set_visible_child_name("empty");
        for (id, button, compact_button) in switchers {
            let active = id == group_id;
            button.set_active(active);
            compact_button.set_active(active);
        }
        self.syncing.set(false);

        self.ui.content_title.set_title(&group_name);
        self.ui.content_title.set_subtitle("No open sessions");
        let _ = default_bg;
        self.update_chrome_css(None, None);
        self.mark_dirty();
    }

    pub fn cycle_group(&self, delta: isize) {
        let next_group_id = {
            let state = self.state.borrow();
            if state.groups.len() <= 1 {
                return;
            }
            let current_idx = state
                .groups
                .iter()
                .position(|group| group.id == state.active_group_id)
                .unwrap_or(0) as isize;
            let len = state.groups.len() as isize;
            let next_idx = (current_idx + delta).rem_euclid(len) as usize;
            state.groups[next_idx].id
        };
        self.switch_group(next_group_id);
    }

    pub fn select_session_by_index(&self, index: usize) {
        let target = {
            let state = self.state.borrow();
            state
                .groups
                .iter()
                .find(|group| group.id == state.active_group_id)
                .and_then(|group| group.session_ids.get(index).copied())
                .map(|session_id| (state.active_group_id, session_id))
        };
        if let Some((group_id, session_id)) = target {
            self.select_session(group_id, session_id);
        }
    }

    pub fn select_session(&self, group_id: usize, session_id: usize) {
        let snapshot = {
            let mut state = self.state.borrow_mut();
            state.active_group_id = group_id;
            if let Some(group) = state.groups.iter_mut().find(|group| group.id == group_id) {
                group.active_session_id = Some(session_id);
            }
            if let Some(tab_id) = state.sessions.get(&session_id).map(|s| s.tab_id) {
                let persistent_id = state.sessions[&session_id].persistent_id;
                if let Some(tab) = state.tabs.get_mut(&tab_id) {
                    tab.focused_session_id = persistent_id;
                }
            }
            let Some(session) = state.sessions.get(&session_id) else {
                return;
            };
            let group_name = state
                .groups
                .iter()
                .find(|group| group.id == group_id)
                .map(|group| group.name.clone())
                .unwrap_or_else(|| "Workspace".to_string());

            let switchers: Vec<(usize, gtk::ToggleButton, gtk::ToggleButton)> = state
                .groups
                .iter()
                .map(|group| {
                    (
                        group.id,
                        group.switcher_button.clone(),
                        group.compact_switcher_button.clone(),
                    )
                })
                .collect();
            let group_list = state
                .groups
                .iter()
                .find(|group| group.id == group_id)
                .map(|group| group.expanded_list.clone());
            let tab_pinned = state
                .tabs
                .get(&session.tab_id)
                .is_some_and(|tab| tab.pinned);
            let grouped = state
                .tabs
                .get(&session.tab_id)
                .is_some_and(|tab| !matches!(tab.layout, SplitNode::Leaf { .. }));
            let active_tab_id = session.tab_id;
            let inner_lists: Vec<gtk::ListBox> = state
                .groups
                .iter()
                .find(|group| group.id == group_id)
                .into_iter()
                .flat_map(|group| &group.tab_ids)
                .filter_map(|id| state.tabs.get(id))
                .filter_map(|tab| tab.grouped_row.as_ref())
                .filter_map(|row| row.child())
                .filter_map(|box_w| box_w.downcast::<gtk::Box>().ok())
                .filter_map(|box_w| box_w.first_child())
                .filter_map(|child| child.downcast::<gtk::ListBox>().ok())
                .collect();
            let pinned_tiles: Vec<(TabId, gtk::ToggleButton)> = state
                .groups
                .iter()
                .find(|group| group.id == group_id)
                .into_iter()
                .flat_map(|group| &group.tab_ids)
                .filter_map(|id| {
                    state.tabs.get(id).and_then(|tab| {
                        state
                            .sessions
                            .get(&tab.representative)
                            .map(|s| (*id, s.pinned_tile.clone()))
                    })
                })
                .collect();
            let compact_buttons: Vec<(bool, gtk::ToggleButton)> = state
                .groups
                .iter()
                .find(|group| group.id == group_id)
                .into_iter()
                .flat_map(|group| &group.tab_ids)
                .filter_map(|id| state.tabs.get(id))
                .flat_map(|tab| {
                    let mut out = Vec::new();
                    if tab.pinned {
                        if let Some(s) = state.sessions.get(&tab.representative) {
                            out.push((tab.id == active_tab_id, s.compact_button.clone()));
                        }
                    } else {
                        let mut ids = Vec::new();
                        tab.layout.leaves(&mut ids);
                        for uuid in ids {
                            if let Some(s) =
                                state.sessions.values().find(|s| s.persistent_id == uuid)
                            {
                                out.push((s.id == session_id, s.compact_button.clone()));
                            }
                        }
                    }
                    out
                })
                .collect();

            (
                session.title.clone(),
                session.cwd.clone(),
                session.bg_override,
                session.palette_override.clone(),
                tab_pinned,
                grouped,
                session.pane.clone(),
                session.tab_id,
                session.tab_page.clone(),
                session.expanded_row.clone(),
                group_name,
                switchers,
                group_list,
                inner_lists,
                pinned_tiles,
                compact_buttons,
            )
        };

        let (
            title,
            cwd,
            bg,
            palette_override,
            tab_pinned,
            grouped,
            pane,
            tab_id,
            tab_page,
            expanded_row,
            group_name,
            switchers,
            group_list,
            inner_lists,
            pinned_tiles,
            compact_buttons,
        ) = snapshot;

        self.syncing.set(true);
        let page_name = format!("group-{group_id}");
        self.ui
            .expanded_groups_stack
            .set_visible_child_name(&page_name);
        self.ui
            .compact_groups_stack
            .set_visible_child_name(&page_name);
        self.ui.content_view_stack.set_visible_child_name("tabs");
        self.ui.tab_view.set_selected_page(&tab_page);
        pane.ensure_started();

        let active_parent = expanded_row
            .parent()
            .and_then(|w| w.downcast::<gtk::ListBox>().ok());
        if let Some(list) = &group_list
            && (tab_pinned || grouped)
        {
            list.unselect_all();
        }
        for inner in &inner_lists {
            if tab_pinned || active_parent.as_ref() != Some(inner) {
                inner.unselect_all();
            }
        }
        if !tab_pinned && let Some(parent) = active_parent {
            parent.select_row(Some(&expanded_row));
        }
        for (id, tile) in pinned_tiles {
            tile.set_active(id == tab_id);
        }
        for (active, button) in compact_buttons {
            button.set_active(active);
        }
        for (id, button, compact_button) in switchers {
            let active = id == group_id;
            button.set_active(active);
            compact_button.set_active(active);
        }
        self.syncing.set(false);

        {
            let state = self.state.borrow();
            for session in state.sessions.values().filter(|s| s.group_id == group_id) {
                if session.id == session_id {
                    session.expanded_row.add_css_class("focused-pane");
                    session.pane_focus_dot.set_visible(grouped);
                } else {
                    session.expanded_row.remove_css_class("focused-pane");
                    session.pane_focus_dot.set_visible(false);
                }
            }
        }

        self.ui.content_title.set_title(&title);
        self.ui
            .content_title
            .set_subtitle(&format!("{group_name} · {cwd}"));
        self.update_chrome_css(palette_override.as_deref(), bg);
        self.mark_dirty();
        (self.ui.on_session_activated)();
        pane.focus();
    }

    pub(super) fn on_pane_focused(&self, session_id: usize) {
        let target = {
            let state = self.state.borrow();
            state
                .sessions
                .get(&session_id)
                .map(|s| (s.group_id, s.tab_id))
        };
        let Some((group_id, tab_id)) = target else {
            return;
        };
        let already_focused = {
            let state = self.state.borrow();
            state.active_group_id == group_id
                && state
                    .groups
                    .iter()
                    .find(|g| g.id == group_id)
                    .and_then(|g| g.active_session_id)
                    == Some(session_id)
                && state.tabs.get(&tab_id).is_some_and(|t| {
                    t.focused_session_id == state.sessions[&session_id].persistent_id
                })
        };
        if !already_focused && !self.syncing.get() {
            self.select_session(group_id, session_id);
        }
    }

    pub(super) fn handle_session_event(&self, session_id: usize, event: SessionEvent) {
        let mut toast_message: Option<String> = None;
        let mut active_update: Option<ActiveSessionUpdate> = None;
        let mut preview_cwd = None;
        let mut changed_tab = None;

        match event {
            SessionEvent::TitleChanged(title) => {
                self.rename_session(session_id, title);
                return;
            }
            SessionEvent::Exited => {
                self.close_session(session_id);
                return;
            }
            SessionEvent::BackgroundChanged(color) => {
                let mut state_ref = self.state.borrow_mut();
                let state = &mut *state_ref;
                let active_group_id = state.active_group_id;
                let active_session_id = state
                    .groups
                    .iter()
                    .find(|group| group.id == active_group_id)
                    .and_then(|group| group.active_session_id);
                let Some(session) = state.sessions.get_mut(&session_id) else {
                    return;
                };
                session.bg_override = color;
                if Some(session_id) == active_session_id {
                    active_update = Some((session.palette_override.clone(), color, None));
                }
            }
            SessionEvent::CwdChanged(path) => {
                let mut state_ref = self.state.borrow_mut();
                let state = &mut *state_ref;
                let active_group_id = state.active_group_id;
                let active_session_id = state
                    .groups
                    .iter()
                    .find(|group| group.id == active_group_id)
                    .and_then(|group| group.active_session_id);
                let Some(session) = state.sessions.get_mut(&session_id) else {
                    return;
                };
                if session.cwd == path {
                    return;
                }
                session.cwd = path.clone();
                let session_group_id = session.group_id;
                changed_tab = Some((session.tab_id, session_group_id));
                preview_cwd = Some((session.pane.clone(), path.clone()));
                let tip = format!("{} — {path}", session.title);
                session.expanded_row.set_tooltip_text(Some(&tip));
                session.compact_button.set_tooltip_text(Some(&tip));
                set_pinned_session_description(&session.pinned_tile, &session.title, &path);
                if let Some(group) = state.groups.iter_mut().find(|g| g.id == session_group_id) {
                    group.last_cwd = Some(path.clone());
                }
                if Some(session_id) == active_session_id {
                    let group_name = state
                        .groups
                        .iter()
                        .find(|group| group.id == session_group_id)
                        .map(|group| group.name.as_str())
                        .unwrap_or("Workspace");
                    active_update = Some((
                        session.palette_override.clone(),
                        session.bg_override,
                        Some((session.title.clone(), format!("{group_name} · {path}"))),
                    ));
                }
            }
            SessionEvent::Activity(activity) => {
                toast_message = Some(format!("Session activity · {activity}"));
            }
        }

        if let Some((pane, cwd)) = preview_cwd {
            pane.set_preview_fallback(&cwd);
        }
        let refresh_group = changed_tab.and_then(|(tab_id, group_id)| {
            self.state
                .borrow()
                .tabs
                .get(&tab_id)
                .filter(|tab| !matches!(tab.layout, SplitNode::Leaf { .. }))
                .map(|_| group_id)
        });
        if let Some(group_id) = refresh_group {
            self.refresh_tab_sidebar(group_id);
        }
        if let Some((palette_override, bg, title_sub)) = active_update {
            self.update_chrome_css(palette_override.as_deref(), bg);
            if let Some((title, subtitle)) = title_sub {
                self.ui.content_title.set_title(&title);
                self.ui.content_title.set_subtitle(&subtitle);
            }
        }
        if let Some(msg) = toast_message {
            self.ui.toast_overlay.add_toast(adw::Toast::new(&msg));
        }
        self.mark_dirty();
    }
}

pub(super) fn resolve_new_session_cwd(
    mode: WorkingDirectoryMode,
    group_last_cwd: Option<&str>,
    source_session_cwd: Option<&str>,
    default_cwd: &str,
) -> String {
    let non_empty = |s: Option<&str>| {
        s.map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_string)
    };
    let fallback_default = || non_empty(Some(default_cwd)).unwrap_or_else(|| "~".to_string());

    match mode {
        WorkingDirectoryMode::Root => "~".to_string(),
        WorkingDirectoryMode::Workspace => non_empty(group_last_cwd)
            .or_else(|| non_empty(source_session_cwd))
            .unwrap_or_else(fallback_default),
        WorkingDirectoryMode::Session => {
            non_empty(source_session_cwd).unwrap_or_else(fallback_default)
        }
    }
}

#[cfg(test)]
mod cwd_tests {
    use super::resolve_new_session_cwd;
    use crate::persistence::{AppConfig, WorkingDirectoryMode};

    #[test]
    fn resolve_new_session_cwd_respects_all_three_modes() {
        // Session mode: splits inherit source session CWD; standalone sessions use default_cwd.
        assert_eq!(
            resolve_new_session_cwd(
                WorkingDirectoryMode::Session,
                Some("/workspace/last"),
                Some("/session/current"),
                "/default/dir",
            ),
            "/session/current"
        );
        assert_eq!(
            resolve_new_session_cwd(
                WorkingDirectoryMode::Session,
                Some("/workspace/last"),
                None,
                "/default/dir",
            ),
            "/default/dir"
        );
        assert_eq!(
            resolve_new_session_cwd(WorkingDirectoryMode::Session, None, None, "   "),
            "~"
        );

        // Workspace mode: every new or split session uses the workspace's last CWD.
        assert_eq!(
            resolve_new_session_cwd(
                WorkingDirectoryMode::Workspace,
                Some("/workspace/last"),
                Some("/session/current"),
                "/default/dir",
            ),
            "/workspace/last"
        );
        assert_eq!(
            resolve_new_session_cwd(
                WorkingDirectoryMode::Workspace,
                None,
                Some("/session/current"),
                "/default/dir",
            ),
            "/session/current"
        );
        assert_eq!(
            resolve_new_session_cwd(WorkingDirectoryMode::Workspace, None, None, "/default/dir"),
            "/default/dir"
        );

        // Root mode: always starts at `~`.
        assert_eq!(
            resolve_new_session_cwd(
                WorkingDirectoryMode::Root,
                Some("/workspace/last"),
                Some("/session/current"),
                "/default/dir",
            ),
            "~"
        );
    }

    #[test]
    fn cwd_memory_mode_is_backward_compatible_in_app_config() {
        let legacy: AppConfig = toml::from_str("default_cwd = '/tmp'\n").expect("legacy config");
        assert_eq!(legacy.cwd_memory_mode, WorkingDirectoryMode::Session);

        for mode in [
            WorkingDirectoryMode::Session,
            WorkingDirectoryMode::Workspace,
            WorkingDirectoryMode::Root,
        ] {
            let cfg = AppConfig {
                cwd_memory_mode: mode,
                ..AppConfig::default()
            };
            let encoded = toml::to_string(&cfg).expect("encode config");
            let decoded: AppConfig = toml::from_str(&encoded).expect("decode config");
            assert_eq!(decoded.cwd_memory_mode, mode);
        }
    }
}
