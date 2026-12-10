use super::*;

impl WorkspaceController {
    pub(in crate::workspace) fn refresh_tab_sidebar(&self, group_id: usize) {
        let snapshot = {
            let state = self.state.borrow();
            let Some(group) = state.groups.iter().find(|g| g.id == group_id) else {
                return;
            };
            let active_tab = group
                .active_session_id
                .and_then(|sid| state.sessions.get(&sid))
                .map(|s| s.tab_id);
            let tabs = group
                .tab_ids
                .iter()
                .filter_map(|id| state.tabs.get(id))
                .map(|tab| {
                    let mut ids = Vec::new();
                    tab.layout.leaves(&mut ids);
                    let members = ids
                        .iter()
                        .filter_map(|id| {
                            state
                                .sessions
                                .values()
                                .find(|s| s.persistent_id == *id)
                                .map(|s| {
                                    (
                                        s.id,
                                        s.expanded_row.clone(),
                                        s.pane_focus_dot.clone(),
                                        s.title.clone(),
                                        s.cwd.clone(),
                                    )
                                })
                        })
                        .collect::<Vec<_>>();
                    (tab.id, tab.pinned, tab.representative, members)
                })
                .collect::<Vec<_>>();
            (
                group.expanded_list.clone(),
                tabs,
                active_tab,
                group.active_session_id,
            )
        };
        let (list, tabs, active_tab, active_sid) = snapshot;
        self.syncing.set(true);
        for (_, _, _, members) in &tabs {
            for (_, row, _, _, _) in members {
                if let Some(parent) = row.parent().and_then(|w| w.downcast::<gtk::ListBox>().ok()) {
                    parent.unselect_row(row);
                    parent.remove(row);
                }
            }
        }
        while let Some(row) = list.row_at_index(0) {
            list.remove(&row);
        }
        for (tab_id, pinned, representative, members) in tabs {
            let grouped = members.len() > 1;
            for (sid, row, focus_dot, _, _) in &members {
                row.set_visible(!pinned);
                focus_dot.set_visible(!pinned && grouped && Some(*sid) == active_sid);
            }
            if pinned {
                if let Some(tab) = self.state.borrow_mut().tabs.get_mut(&tab_id) {
                    tab.grouped_row = None;
                }
            } else if grouped {
                let container = gtk::Box::new(gtk::Orientation::Vertical, 0);
                container.add_css_class("tab-group-boxed");
                container.set_overflow(gtk::Overflow::Hidden);
                let inner = gtk::ListBox::new();
                inner.add_css_class("tab-group-members");
                inner.set_selection_mode(gtk::SelectionMode::Single);
                for (_, row, _, _, _) in &members {
                    inner.append(row);
                }
                if let Some((_, row, _, _, _)) = members
                    .iter()
                    .find(|(sid, _, _, _, _)| Some(*sid) == active_sid)
                {
                    inner.select_row(Some(row));
                }
                let controller = self.clone();
                inner.connect_row_selected(move |_, selected| {
                    if controller.syncing.get() {
                        return;
                    }
                    let Some(selected) = selected else {
                        return;
                    };
                    let target = {
                        let state = controller.state.borrow();
                        state
                            .sessions
                            .values()
                            .find(|session| {
                                session.expanded_row.upcast_ref::<gtk::ListBoxRow>() == selected
                            })
                            .map(|session| (session.group_id, session.id))
                    };
                    if let Some((gid, sid)) = target {
                        controller.select_session(gid, sid);
                    }
                });
                container.append(&inner);
                let outer = gtk::ListBoxRow::new();
                outer.set_activatable(false);
                outer.set_selectable(false);
                outer.add_css_class("tab-group-row");
                outer.set_child(Some(&container));
                list.append(&outer);
                if let Some(tab) = self.state.borrow_mut().tabs.get_mut(&tab_id) {
                    tab.grouped_row = Some(outer);
                }
            } else if let Some((_, row, _, _, _)) = members.first() {
                list.append(row);
                if active_tab == Some(tab_id) {
                    list.select_row(Some(row));
                }
                if let Some(tab) = self.state.borrow_mut().tabs.get_mut(&tab_id) {
                    tab.grouped_row = None;
                }
            }
            let tooltip = members
                .iter()
                .map(|(_, _, _, title, cwd)| format!("{title} — {cwd}"))
                .collect::<Vec<_>>()
                .join("\n");
            let state = self.state.borrow();
            if pinned {
                if let Some(session) = state.sessions.get(&representative) {
                    session.pinned_tile.set_visible(true);
                    session.pinned_tile.set_active(active_tab == Some(tab_id));
                    session.compact_button.set_visible(true);
                    session
                        .compact_button
                        .set_active(active_tab == Some(tab_id));
                    session.compact_button.set_icon_name(if grouped {
                        "view-grid-symbolic"
                    } else {
                        &session.icon
                    });
                    session.compact_button.set_tooltip_text(Some(&tooltip));
                    session.pinned_tile_icon.set_icon_name(Some(if grouped {
                        "view-grid-symbolic"
                    } else {
                        &session.icon
                    }));
                    session.pinned_tile.set_tooltip_text(Some(&tooltip));
                }
                for (sid, _, _, _, _) in &members {
                    if *sid != representative
                        && let Some(session) = state.sessions.get(sid)
                    {
                        session.pinned_tile.set_visible(false);
                        session.compact_button.set_visible(false);
                    }
                }
            } else {
                for (sid, _, _, title, cwd) in &members {
                    if let Some(session) = state.sessions.get(sid) {
                        session.pinned_tile.set_visible(false);
                        session.compact_button.set_visible(true);
                        session.compact_button.set_active(Some(*sid) == active_sid);
                        session.compact_button.set_icon_name(&session.icon);
                        session
                            .compact_button
                            .set_tooltip_text(Some(&format!("{title} — {cwd}")));
                    }
                }
            }
        }
        self.syncing.set(false);
        self.refresh_pinned_visibility(group_id);
        self.refresh_session_badges(group_id);
    }
}
