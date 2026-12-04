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
            session.tab_page.set_title(&new_title);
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
        let pinned = {
            let state = self.state.borrow();
            let Some(session) = state.sessions.get(&session_id) else {
                return;
            };
            !session.pinned
        };
        self.set_session_pinned(session_id, pinned);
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
        let group_id = {
            let mut state = self.state.borrow_mut();
            let active_group_id = state.active_group_id;
            let Some(session) = state.sessions.get_mut(&session_id) else {
                return;
            };
            if session.pinned == pinned {
                return;
            }
            self.syncing.set(true);
            session.pinned = pinned;
            session.pinned_tile.set_visible(pinned);
            session.expanded_row.set_visible(!pinned);
            let group_id = session.group_id;
            let tile = session.pinned_tile.clone();
            let row = session.expanded_row.clone();
            let group = state.groups.iter().find(|group| group.id == group_id);
            if let Some(group) = group
                && active_group_id == group_id
                && group.active_session_id == Some(session_id)
            {
                tile.set_active(pinned);
                if pinned {
                    group.expanded_list.unselect_all();
                } else {
                    group.expanded_list.select_row(Some(&row));
                }
            }
            self.syncing.set(false);
            group_id
        };
        self.refresh_pinned_visibility(group_id);
        self.refresh_session_badges(group_id);
        self.mark_dirty();
    }

    pub(super) fn refresh_pinned_visibility(&self, group_id: usize) {
        let state = self.state.borrow();
        let Some(group) = state.groups.iter().find(|g| g.id == group_id) else {
            return;
        };
        let any_pinned = group
            .session_ids
            .iter()
            .filter_map(|sid| state.sessions.get(sid))
            .any(|s| s.pinned);
        group.pinned_flow.set_visible(any_pinned);
        group.pinned_empty.set_visible(!any_pinned);
        group.pinned_separator.set_visible(true);
        let mut previous: Option<gtk::Widget> = None;
        for session in group
            .session_ids
            .iter()
            .filter_map(|sid| state.sessions.get(sid))
            .filter(|session| session.pinned)
        {
            group
                .compact_list
                .reorder_child_after(&session.compact_button, previous.as_ref());
            previous = Some(session.compact_button.clone().upcast());
        }
        group
            .compact_list
            .reorder_child_after(&group.compact_pinned_separator, previous.as_ref());
        previous = Some(group.compact_pinned_separator.clone().upcast());
        for session in group
            .session_ids
            .iter()
            .filter_map(|sid| state.sessions.get(sid))
            .filter(|session| !session.pinned)
        {
            group
                .compact_list
                .reorder_child_after(&session.compact_button, previous.as_ref());
            previous = Some(session.compact_button.clone().upcast());
        }
        group.compact_pinned_separator.set_visible(any_pinned);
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

            let mut replacement_id = None;
            if let Some(old_group) = state.groups.iter_mut().find(|g| g.id == old_group_id) {
                old_group.pinned_flow.remove(&pinned_tile);
                old_group.expanded_list.remove(&row);
                old_group.compact_list.remove(&compact_button);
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
                target_group.active_session_id = Some(session_id);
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
