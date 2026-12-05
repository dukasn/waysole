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
        let title = {
            let state = self.state.borrow();
            let id = state.next_session_id;
            if id == 1 {
                "Local Session".to_string()
            } else {
                format!("Session {id}")
            }
        };
        let default_cwd = {
            let raw = self.ui.default_cwd.borrow();
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                "~/Projects/waysole".to_string()
            } else {
                trimmed.to_string()
            }
        };
        let sid = self.create_session_raw(
            group_id,
            String::new(),
            title,
            "utilities-terminal-symbolic".to_string(),
            default_cwd,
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
        pane.set_palette_override(palette_override.clone());
        let tab_page = self.ui.tab_view.append(pane.widget());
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
                    &(session_id as u64).to_value(),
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
            }
            state.sessions.insert(
                session_id,
                SessionEntry {
                    id: session_id,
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
                    shortcut_badge,
                    pinned_tile,
                    pinned_tile_icon,
                    compact_button,
                },
            );
        }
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
            let mut next_session_id = None;
            if let Some(group) = state
                .groups
                .iter_mut()
                .find(|group| group.id == entry.group_id)
            {
                group.pinned_flow.remove(&entry.pinned_tile);
                group.expanded_list.remove(&entry.expanded_row);
                group.compact_list.remove(&entry.compact_button);
                if let Some(pos) = group.session_ids.iter().position(|&id| id == session_id) {
                    group.session_ids.remove(pos);
                    if !group.session_ids.is_empty() {
                        let next_index = pos.min(group.session_ids.len() - 1);
                        next_session_id = Some(group.session_ids[next_index]);
                    }
                }
                if group.active_session_id == Some(session_id) {
                    group.active_session_id = next_session_id;
                }
            }
            (
                entry.group_id,
                entry.snapshot_id,
                entry.tab_page,
                next_session_id,
            )
        };

        let (group_id, snapshot_id, tab_page, next_session_id) = removal;
        remove_scrollback_zst(&snapshot_id);
        self.refresh_pinned_visibility(group_id);
        self.refresh_session_badges(group_id);
        let active_group_id = self.state.borrow().active_group_id;
        if active_group_id == group_id {
            if let Some(next_id) = next_session_id {
                self.select_session(group_id, next_id);
            } else {
                self.select_empty_group(group_id);
            }
        }

        self.syncing.set(true);
        self.ui.tab_view.close_page(&tab_page);
        self.syncing.set(false);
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
            let pinned_tiles: Vec<(usize, gtk::ToggleButton)> = state
                .sessions
                .values()
                .filter(|item| item.group_id == group_id)
                .map(|item| (item.id, item.pinned_tile.clone()))
                .collect();
            let compact_buttons: Vec<(usize, gtk::ToggleButton)> = state
                .sessions
                .values()
                .filter(|item| item.group_id == group_id)
                .map(|item| (item.id, item.compact_button.clone()))
                .collect();

            (
                session.title.clone(),
                session.cwd.clone(),
                session.bg_override,
                session.palette_override.clone(),
                session.pinned,
                session.pane.clone(),
                session.tab_page.clone(),
                session.expanded_row.clone(),
                group_name,
                switchers,
                group_list,
                pinned_tiles,
                compact_buttons,
            )
        };

        let (
            title,
            cwd,
            bg,
            palette_override,
            is_pinned,
            pane,
            tab_page,
            expanded_row,
            group_name,
            switchers,
            group_list,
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

        if let Some(list) = group_list {
            if is_pinned {
                list.unselect_all();
            } else {
                list.select_row(Some(&expanded_row));
            }
        }
        for (id, tile) in pinned_tiles {
            tile.set_active(id == session_id);
        }
        for (id, button) in compact_buttons {
            button.set_active(id == session_id);
        }
        for (id, button, compact_button) in switchers {
            let active = id == group_id;
            button.set_active(active);
            compact_button.set_active(active);
        }
        self.syncing.set(false);

        self.ui.content_title.set_title(&title);
        self.ui
            .content_title
            .set_subtitle(&format!("{group_name} · {cwd}"));
        self.update_chrome_css(palette_override.as_deref(), bg);
        self.mark_dirty();
        (self.ui.on_session_activated)();
        pane.focus();
    }

    pub(super) fn handle_session_event(&self, session_id: usize, event: SessionEvent) {
        let mut toast_message: Option<String> = None;
        let mut active_update: Option<ActiveSessionUpdate> = None;
        let mut preview_cwd = None;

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
                preview_cwd = Some((session.pane.clone(), path.clone()));
                let tip = format!("{} — {path}", session.title);
                session.expanded_row.set_tooltip_text(Some(&tip));
                session.compact_button.set_tooltip_text(Some(&tip));
                set_pinned_session_description(&session.pinned_tile, &session.title, &path);
                if Some(session_id) == active_session_id {
                    let group_id = session.group_id;
                    let group_name = state
                        .groups
                        .iter()
                        .find(|group| group.id == group_id)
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
