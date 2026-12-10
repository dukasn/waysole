use super::*;

impl WorkspaceController {
    pub fn rename_session(&self, session_id: usize, new_title: String) {
        let active_info = {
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
            session.title = new_title.clone();
            session.expanded_row.set_title(&new_title);
            let tip = format!("{new_title} — {}", session.cwd);
            session.expanded_row.set_tooltip_text(Some(&tip));
            session.compact_button.set_tooltip_text(Some(&tip));
            set_pinned_session_description(&session.pinned_tile, &new_title, &session.cwd);
            if Some(session_id) == active_session_id {
                let group_name = state
                    .groups
                    .iter()
                    .find(|group| group.id == session.group_id)
                    .map(|group| group.name.as_str())
                    .unwrap_or("Workspace");
                Some((new_title, format!("{group_name} · {}", session.cwd)))
            } else {
                None
            }
        };

        if let Some((title, subtitle)) = active_info {
            self.ui.content_title.set_title(&title);
            self.ui.content_title.set_subtitle(&subtitle);
        }
        let tab_info = self
            .state
            .borrow()
            .sessions
            .get(&session_id)
            .map(|s| (s.tab_id, s.group_id));
        if let Some((tab_id, group_id)) = tab_info {
            self.refresh_tab_title(tab_id);
            let grouped = self
                .state
                .borrow()
                .tabs
                .get(&tab_id)
                .is_some_and(|tab| !matches!(tab.layout, SplitNode::Leaf { .. }));
            if grouped {
                self.refresh_tab_sidebar(group_id);
            }
        }
        self.refresh_overview_if_open();
        self.mark_dirty();
    }

    pub fn set_session_icon(&self, session_id: usize, new_icon: &'static str) {
        {
            let mut state = self.state.borrow_mut();
            let Some(session) = state.sessions.get_mut(&session_id) else {
                return;
            };
            session.icon = new_icon.to_string();
            session
                .tab_page
                .set_icon(Some(&gtk::gio::ThemedIcon::new(new_icon)));
            session.row_icon.set_icon_name(Some(new_icon));
            session.pinned_tile_icon.set_icon_name(Some(new_icon));
            session.compact_button.set_icon_name(new_icon);
        }
        let tab_info = self
            .state
            .borrow()
            .sessions
            .get(&session_id)
            .map(|s| (s.tab_id, s.group_id));
        if let Some((tab_id, group_id)) = tab_info {
            self.refresh_tab_title(tab_id);
            self.refresh_tab_sidebar(group_id);
        }
        self.refresh_overview_if_open();
        self.mark_dirty();
    }

    pub fn set_session_palette(&self, session_id: usize, palette_id: Option<String>) {
        let palette_id = normalize_palette_id(palette_id);
        let (pane, is_active) = {
            let mut state = self.state.borrow_mut();
            let active_group_id = state.active_group_id;
            let active_session_id = state
                .groups
                .iter()
                .find(|group| group.id == active_group_id)
                .and_then(|group| group.active_session_id);
            let Some(session) = state.sessions.get_mut(&session_id) else {
                return;
            };
            if session.palette_override == palette_id {
                return;
            }
            session.palette_override = palette_id.clone();
            (session.pane.clone(), active_session_id == Some(session_id))
        };

        pane.set_palette_override(palette_id);
        self.mark_dirty();
        self.refresh_overview_if_open();
        if is_active {
            self.refresh_active_chrome();
        }
    }

    pub fn toggle_pin_session(&self, session_id: usize) {
        let tab_info = {
            let state = self.state.borrow();
            let Some(session) = state.sessions.get(&session_id) else {
                return;
            };
            state
                .tabs
                .get(&session.tab_id)
                .map(|tab| (tab.id, tab.pinned))
        };
        let Some((tab_id, pinned)) = tab_info else {
            return;
        };
        if pinned {
            self.set_tab_pinned(tab_id, false);
        } else {
            self.set_session_pinned(session_id, true);
        }
    }

    pub(super) fn pin_dropped_session(&self, group_id: usize, session_id: usize) -> bool {
        let valid = {
            let state = self.state.borrow();
            state
                .sessions
                .get(&session_id)
                .is_some_and(|session| session.group_id == group_id)
        };
        if !valid {
            return false;
        }
        self.set_session_pinned(session_id, true);
        true
    }

    pub(super) fn set_session_pinned(&self, session_id: usize, pinned: bool) {
        let info = {
            let state = self.state.borrow();
            let Some(session) = state.sessions.get(&session_id) else {
                return;
            };
            state.tabs.get(&session.tab_id).map(|tab| {
                (
                    tab.id,
                    tab.pinned,
                    !matches!(tab.layout, SplitNode::Leaf { .. }),
                )
            })
        };
        let Some((tab_id, already_pinned, grouped)) = info else {
            return;
        };
        if pinned && already_pinned {
            return;
        }
        if pinned && grouped {
            self.detach_session_to_tab(session_id);
        }
        let target_tab = if pinned && grouped {
            self.state
                .borrow()
                .sessions
                .get(&session_id)
                .map(|s| s.tab_id)
        } else {
            Some(tab_id)
        };
        if let Some(target_tab) = target_tab {
            self.set_tab_pinned(target_tab, pinned);
        }
    }

    pub(super) fn refresh_pinned_visibility(&self, group_id: usize) {
        let snapshot = {
            let state = self.state.borrow();
            let Some(group) = state.groups.iter().find(|g| g.id == group_id) else {
                return;
            };
            let any_pinned = group
                .tab_ids
                .iter()
                .any(|id| state.tabs.get(id).is_some_and(|t| t.pinned));
            let pinned_reps: Vec<gtk::ToggleButton> = group
                .tab_ids
                .iter()
                .filter_map(|id| state.tabs.get(id))
                .filter(|tab| tab.pinned)
                .filter_map(|tab| state.sessions.get(&tab.representative))
                .map(|s| s.compact_button.clone())
                .collect();
            let unpinned_tabs: Vec<Vec<gtk::ToggleButton>> = group
                .tab_ids
                .iter()
                .filter_map(|id| state.tabs.get(id))
                .filter(|tab| !tab.pinned)
                .map(|tab| {
                    let mut ids = Vec::new();
                    tab.layout.leaves(&mut ids);
                    ids.iter()
                        .filter_map(|uuid| {
                            state
                                .sessions
                                .values()
                                .find(|s| s.persistent_id == *uuid)
                                .map(|s| s.compact_button.clone())
                        })
                        .collect()
                })
                .collect();
            let all_buttons: Vec<gtk::ToggleButton> = group
                .session_ids
                .iter()
                .filter_map(|sid| state.sessions.get(sid))
                .map(|s| s.compact_button.clone())
                .collect();
            (
                group.pinned_flow.clone(),
                group.pinned_empty.clone(),
                group.pinned_separator.clone(),
                group.compact_list.clone(),
                group.compact_pinned_separator.clone(),
                any_pinned,
                pinned_reps,
                unpinned_tabs,
                all_buttons,
            )
        };
        let (
            pinned_flow,
            pinned_empty,
            pinned_separator,
            compact_list,
            compact_pinned_separator,
            any_pinned,
            pinned_reps,
            unpinned_tabs,
            all_buttons,
        ) = snapshot;

        pinned_flow.set_visible(any_pinned);
        pinned_empty.set_visible(!any_pinned);
        pinned_separator.set_visible(true);

        for button in &all_buttons {
            remove_from_box_parent(button);
        }
        while let Some(child) = compact_list.first_child() {
            compact_list.remove(&child);
        }
        for button in pinned_reps {
            compact_list.append(&button);
        }
        compact_pinned_separator.set_visible(any_pinned);
        compact_list.append(&compact_pinned_separator);
        for members in unpinned_tabs {
            if members.len() > 1 {
                let pill = gtk::Box::new(gtk::Orientation::Vertical, 2);
                pill.add_css_class("compact-tab-group");
                pill.set_halign(gtk::Align::Center);
                for button in members {
                    pill.append(&button);
                }
                compact_list.append(&pill);
            } else if let Some(button) = members.into_iter().next() {
                compact_list.append(&button);
            }
        }
    }

    pub(super) fn refresh_session_badges(&self, group_id: usize) {
        let state = self.state.borrow();
        let Some(group) = state.groups.iter().find(|g| g.id == group_id) else {
            return;
        };
        for (idx, sid) in group.session_ids.iter().enumerate() {
            if let Some(session) = state.sessions.get(sid) {
                if idx < 9 {
                    session.shortcut_badge.set_text(&format!("^{}", idx + 1));
                    session.shortcut_badge.set_visible(true);
                } else {
                    session.shortcut_badge.set_visible(false);
                }
            }
        }
    }

    pub fn move_session_to_group(&self, session_id: usize, target_group_id: usize) {
        if self
            .state
            .borrow()
            .sessions
            .get(&session_id)
            .is_some_and(|session| session.group_id == target_group_id)
        {
            return;
        }
        let tab_id = self
            .state
            .borrow()
            .sessions
            .get(&session_id)
            .map(|s| s.tab_id);
        if let Some(tab_id) = tab_id {
            let grouped = self
                .state
                .borrow()
                .tabs
                .get(&tab_id)
                .is_some_and(|tab| !matches!(tab.layout, SplitNode::Leaf { .. }));
            if grouped {
                self.detach_session_to_tab(session_id);
            }
        }
        let move_info = {
            let mut state = self.state.borrow_mut();
            let Some(entry) = state.sessions.get(&session_id) else {
                return;
            };
            let old_group_id = entry.group_id;
            if old_group_id == target_group_id {
                return;
            }
            let row = entry.expanded_row.clone();
            let pinned_tile = entry.pinned_tile.clone();
            let compact_button = entry.compact_button.clone();
            let tab_id = entry.tab_id;

            let mut replacement_id = None;
            if let Some(old_group) = state.groups.iter_mut().find(|g| g.id == old_group_id) {
                remove_pinned_session(&old_group.pinned_flow, &pinned_tile);
                old_group.expanded_list.unselect_row(&row);
                old_group.expanded_list.remove(&row);
                remove_from_box_parent(&compact_button);
                old_group.tab_ids.retain(|id| *id != tab_id);
                if let Some(pos) = old_group
                    .session_ids
                    .iter()
                    .position(|&id| id == session_id)
                {
                    old_group.session_ids.remove(pos);
                    if !old_group.session_ids.is_empty() {
                        let next_idx = pos.min(old_group.session_ids.len() - 1);
                        replacement_id = Some(old_group.session_ids[next_idx]);
                    }
                }
                if old_group.active_session_id == Some(session_id) {
                    old_group.active_session_id = replacement_id;
                }
            }

            if let Some(target_group) = state.groups.iter_mut().find(|g| g.id == target_group_id) {
                insert_pinned_session(&target_group.pinned_flow, &pinned_tile);
                target_group.expanded_list.append(&row);
                target_group.compact_list.append(&compact_button);
                target_group.session_ids.push(session_id);
                target_group.tab_ids.push(tab_id);
                target_group.active_session_id = Some(session_id);
            }
            if let Some(tab) = state.tabs.get_mut(&tab_id) {
                tab.group_id = target_group_id;
            }

            if let Some(entry) = state.sessions.get_mut(&session_id) {
                entry.group_id = target_group_id;
            }

            (
                old_group_id,
                state.active_group_id == old_group_id || state.active_group_id == target_group_id,
            )
        };

        let (old_group_id, should_select) = move_info;
        self.refresh_tab_sidebar(old_group_id);
        self.refresh_tab_sidebar(target_group_id);
        self.refresh_pinned_visibility(old_group_id);
        self.refresh_pinned_visibility(target_group_id);
        self.refresh_session_badges(old_group_id);
        self.refresh_session_badges(target_group_id);
        if should_select {
            self.select_session(target_group_id, session_id);
        }
        self.refresh_overview_if_open();
        self.mark_dirty();
    }
}
