use super::*;

mod layout;
mod sidebar;
use layout::detach_pane;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileEdge {
    Left,
    Right,
    Top,
    Bottom,
}

impl TileEdge {
    fn split(self) -> (SplitOrientation, bool) {
        match self {
            Self::Left => (SplitOrientation::Horizontal, true),
            Self::Right => (SplitOrientation::Horizontal, false),
            Self::Top => (SplitOrientation::Vertical, true),
            Self::Bottom => (SplitOrientation::Vertical, false),
        }
    }
}

impl WorkspaceController {
    pub fn tile_session(&self, source: usize, target: usize, edge: TileEdge) -> bool {
        if source == target {
            return false;
        }
        let (source_id, target_id, source_tab, target_tab, source_pane, target_pane, group_id) = {
            let state = self.state.borrow();
            let (Some(source), Some(target)) =
                (state.sessions.get(&source), state.sessions.get(&target))
            else {
                return false;
            };
            if source.group_id != target.group_id {
                return false;
            }
            (
                source.persistent_id,
                target.persistent_id,
                source.tab_id,
                target.tab_id,
                source.pane.clone(),
                target.pane.clone(),
                target.group_id,
            )
        };
        let (orientation, before) = edge.split();
        let (target_w, target_h) = target_pane.minimum_tile_size();
        let (source_w, source_h) = source_pane.minimum_tile_size();
        let (min_w, min_h) = (target_w.max(source_w), target_h.max(source_h));
        let required = if orientation == SplitOrientation::Horizontal {
            min_w * 2 + 12
        } else {
            min_h * 2 + 12
        };
        let current = if orientation == SplitOrientation::Horizontal {
            target_pane.widget().width()
        } else {
            target_pane.widget().height()
        };
        if current > 0 && current < required {
            self.show_toast("Not enough room to split this pane");
            return false;
        }
        let source_empty = source_tab != target_tab
            && self
                .state
                .borrow()
                .tabs
                .get(&source_tab)
                .is_some_and(|tab| matches!(tab.layout, SplitNode::Leaf { .. }));
        {
            let mut state = self.state.borrow_mut();
            if source_tab == target_tab {
                let Some(layout) = state
                    .tabs
                    .get(&source_tab)
                    .and_then(|tab| tab.layout.clone().remove(source_id))
                else {
                    return false;
                };
                let Some(tab) = state.tabs.get_mut(&source_tab) else {
                    return false;
                };
                tab.layout = layout;
                if !tab.layout.insert(target_id, source_id, orientation, before) {
                    return false;
                }
                tab.focused_session_id = source_id;
            } else {
                let Some(source_layout) = state
                    .tabs
                    .get(&source_tab)
                    .map(|tab| tab.layout.clone().remove(source_id))
                else {
                    return false;
                };
                if let Some(layout) = source_layout {
                    let mut leaves = Vec::new();
                    layout.leaves(&mut leaves);
                    let representative = state
                        .sessions
                        .values()
                        .find(|session| session.persistent_id == leaves[0])
                        .map(|s| s.id);
                    if let Some(tab) = state.tabs.get_mut(&source_tab) {
                        tab.layout = layout;
                        if let Some(representative) = representative {
                            tab.representative = representative;
                        }
                        if !tab.layout.contains(tab.focused_session_id) {
                            tab.focused_session_id = leaves[0];
                        }
                        if matches!(tab.layout, SplitNode::Leaf { .. }) {
                            tab.name = None;
                        }
                    }
                }
                let Some(tab) = state.tabs.get_mut(&target_tab) else {
                    return false;
                };
                if !tab.layout.insert(target_id, source_id, orientation, before) {
                    return false;
                }
                tab.focused_session_id = source_id;
                let target_page = tab.page.clone();
                if let Some(entry) = state.sessions.get_mut(&source) {
                    entry.tab_id = target_tab;
                    entry.tab_page = target_page;
                    entry.pinned = false;
                }
            }
        }
        if source_tab == target_tab
            || !self.render_new_split(target_tab, target_id, source_id, &target_pane, &source_pane)
        {
            self.render_tab(target_tab);
        }
        if source_tab != target_tab {
            if !source_empty {
                self.render_tab(source_tab);
            }
            let remove_page = {
                let mut state = self.state.borrow_mut();
                if source_empty {
                    state.tabs.remove(&source_tab).map(|tab| tab.page)
                } else {
                    None
                }
            };
            if let Some(page) = remove_page {
                self.syncing.set(true);
                self.ui.tab_view.close_page(&page);
                self.syncing.set(false);
                if let Some(group) = self
                    .state
                    .borrow_mut()
                    .groups
                    .iter_mut()
                    .find(|g| g.id == group_id)
                {
                    group.tab_ids.retain(|id| *id != source_tab);
                }
            }
        }
        self.refresh_tab_sidebar(group_id);
        self.select_session(group_id, source);
        self.mark_dirty();
        true
    }

    pub fn split_focused(&self, edge: TileEdge) {
        let target = {
            let state = self.state.borrow();
            state
                .groups
                .iter()
                .find(|g| g.id == state.active_group_id)
                .and_then(|g| g.active_session_id)
        };
        let Some(target) = target else {
            return;
        };
        let group_id = self.state.borrow().active_group_id;
        let source = self.create_session_with_source(group_id, Some(target), false);
        if !self.tile_session(source, target, edge) {
            self.close_session(source);
        }
    }

    pub fn focus_direction(&self, edge: TileEdge) {
        let (current, candidates) = {
            let state = self.state.borrow();
            let Some(current) = state
                .groups
                .iter()
                .find(|g| g.id == state.active_group_id)
                .and_then(|g| g.active_session_id)
            else {
                return;
            };
            let Some(tab) = state
                .sessions
                .get(&current)
                .and_then(|s| state.tabs.get(&s.tab_id))
            else {
                return;
            };
            let mut ids = Vec::new();
            tab.layout.leaves(&mut ids);
            let candidates = ids
                .iter()
                .filter_map(|id| {
                    let session = state.sessions.values().find(|s| s.persistent_id == *id)?;
                    let widget = session.pane.widget();
                    let point = gtk::graphene::Point::new(
                        widget.width() as f32 / 2.0,
                        widget.height() as f32 / 2.0,
                    );
                    let center = widget.compute_point(&tab.root, &point)?;
                    Some((session.id, center.x(), center.y()))
                })
                .collect::<Vec<_>>();
            (current, candidates)
        };
        let Some((_, cx, cy)) = candidates.iter().find(|(id, _, _)| *id == current).copied() else {
            return;
        };
        let next = candidates
            .into_iter()
            .filter(|(id, x, y)| {
                if *id == current {
                    return false;
                }
                match edge {
                    TileEdge::Left => *x < cx,
                    TileEdge::Right => *x > cx,
                    TileEdge::Top => *y < cy,
                    TileEdge::Bottom => *y > cy,
                }
            })
            .min_by(|(_, ax, ay), (_, bx, by)| {
                let score = |x: f32, y: f32| match edge {
                    TileEdge::Left | TileEdge::Right => (x - cx).abs() + 2.0 * (y - cy).abs(),
                    TileEdge::Top | TileEdge::Bottom => (y - cy).abs() + 2.0 * (x - cx).abs(),
                };
                score(*ax, *ay).total_cmp(&score(*bx, *by))
            });
        if let Some((id, _, _)) = next {
            let group_id = self.state.borrow().active_group_id;
            self.select_session(group_id, id);
        }
    }

    pub fn ungroup_tab(&self, tab_id: TabId) {
        let (old_page, group_id, members, focused) = {
            let state = self.state.borrow();
            let Some(tab) = state.tabs.get(&tab_id) else {
                return;
            };
            let mut ids = Vec::new();
            tab.layout.leaves(&mut ids);
            if ids.len() < 2 {
                return;
            }
            (tab.page.clone(), tab.group_id, ids, tab.focused_session_id)
        };
        let panes = {
            let state = self.state.borrow();
            members
                .iter()
                .filter_map(|id| {
                    state
                        .sessions
                        .values()
                        .find(|s| s.persistent_id == *id)
                        .map(|s| s.pane.clone())
                })
                .collect::<Vec<_>>()
        };
        for pane in panes {
            detach_pane(&pane);
        }
        self.syncing.set(true);
        let new_tabs = {
            let mut state = self.state.borrow_mut();
            state.tabs.remove(&tab_id);
            let mut ids = Vec::new();
            for member in members {
                let new_id = Uuid::new_v4();
                let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
                root.set_hexpand(true);
                root.set_vexpand(true);
                let page = self.ui.tab_view.append(&root);
                let sid = state
                    .sessions
                    .values()
                    .find(|s| s.persistent_id == member)
                    .map(|s| s.id)
                    .unwrap();
                if let Some(session) = state.sessions.get_mut(&sid) {
                    session.tab_id = new_id;
                    session.tab_page = page.clone();
                    session.pinned = false;
                }
                state.tabs.insert(
                    new_id,
                    SessionTab {
                        id: new_id,
                        group_id,
                        name: None,
                        pinned: false,
                        focused_session_id: member,
                        layout: SplitNode::Leaf { session_id: member },
                        page,
                        root,
                        representative: sid,
                        grouped_row: None,
                    },
                );
                ids.push(new_id);
            }
            if let Some(group) = state.groups.iter_mut().find(|g| g.id == group_id)
                && let Some(index) = group.tab_ids.iter().position(|id| *id == tab_id)
            {
                group.tab_ids.splice(index..=index, ids.clone());
            }
            ids
        };
        self.ui.tab_view.close_page(&old_page);
        self.syncing.set(false);
        for id in new_tabs {
            self.render_tab(id);
        }
        self.refresh_tab_sidebar(group_id);
        if let Some(sid) = self.session_by_uuid(focused) {
            self.select_session(group_id, sid);
        }
        self.mark_dirty();
    }

    pub(super) fn detach_session_to_tab(&self, session_id: usize) {
        let (tab_id, group_id, persistent_id, pane) = {
            let state = self.state.borrow();
            let Some(session) = state.sessions.get(&session_id) else {
                return;
            };
            let Some(tab) = state.tabs.get(&session.tab_id) else {
                return;
            };
            if matches!(tab.layout, SplitNode::Leaf { .. }) {
                return;
            }
            (
                session.tab_id,
                session.group_id,
                session.persistent_id,
                session.pane.clone(),
            )
        };
        detach_pane(&pane);
        let new_tab_id = Uuid::new_v4();
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.set_hexpand(true);
        root.set_vexpand(true);
        self.syncing.set(true);
        let page = self.ui.tab_view.append(&root);
        {
            let mut state = self.state.borrow_mut();
            let remaining = state.tabs[&tab_id]
                .layout
                .clone()
                .remove(persistent_id)
                .unwrap();
            let mut members = Vec::new();
            remaining.leaves(&mut members);
            let representative = state
                .sessions
                .values()
                .find(|s| s.persistent_id == members[0])
                .map(|s| s.id)
                .unwrap();
            let old = state.tabs.get_mut(&tab_id).unwrap();
            old.layout = remaining;
            old.representative = representative;
            if !old.layout.contains(old.focused_session_id) {
                old.focused_session_id = members[0];
            }
            if matches!(old.layout, SplitNode::Leaf { .. }) {
                old.name = None;
            }
            let old_pinned = old.pinned;
            state.sessions.get_mut(&representative).unwrap().pinned = old_pinned;
            let entry = state.sessions.get_mut(&session_id).unwrap();
            entry.tab_id = new_tab_id;
            entry.tab_page = page.clone();
            entry.pinned = false;
            state.tabs.insert(
                new_tab_id,
                SessionTab {
                    id: new_tab_id,
                    group_id,
                    name: None,
                    pinned: false,
                    focused_session_id: persistent_id,
                    layout: SplitNode::Leaf {
                        session_id: persistent_id,
                    },
                    page,
                    root,
                    representative: session_id,
                    grouped_row: None,
                },
            );
            if let Some(group) = state.groups.iter_mut().find(|g| g.id == group_id)
                && let Some(index) = group.tab_ids.iter().position(|id| *id == tab_id)
            {
                group.tab_ids.insert(index + 1, new_tab_id);
            }
        }
        self.syncing.set(false);
        self.render_tab(tab_id);
        self.render_tab(new_tab_id);
        self.refresh_tab_sidebar(group_id);
        self.mark_dirty();
    }

    #[cfg(test)]
    pub fn rename_tab(&self, tab_id: TabId, name: String) {
        let group_id = if let Some(tab) = self.state.borrow_mut().tabs.get_mut(&tab_id) {
            tab.name = (!name.trim().is_empty()).then(|| name.trim().to_string());
            Some(tab.group_id)
        } else {
            None
        };
        if let Some(group_id) = group_id {
            self.refresh_tab_title(tab_id);
            self.refresh_tab_sidebar(group_id);
            self.mark_dirty();
        }
    }

    pub(super) fn set_tab_pinned(&self, tab_id: TabId, pinned: bool) {
        let group_id = {
            let mut state = self.state.borrow_mut();
            let Some(tab) = state.tabs.get_mut(&tab_id) else {
                return;
            };
            tab.pinned = pinned;
            let representative = tab.representative;
            let group_id = tab.group_id;
            if let Some(session) = state.sessions.get_mut(&representative) {
                session.pinned = pinned;
            }
            group_id
        };
        self.refresh_tab_sidebar(group_id);
        let active = {
            let state = self.state.borrow();
            state
                .groups
                .iter()
                .find(|g| g.id == group_id)
                .and_then(|g| g.active_session_id)
                .filter(|sid| state.sessions.get(sid).is_some_and(|s| s.tab_id == tab_id))
        };
        if let Some(sid) = active {
            self.select_session(group_id, sid);
        }
        self.mark_dirty();
    }

    pub fn move_tab_to_group(&self, tab_id: TabId, target: usize) {
        let (old_group_id, members, focused) = {
            let state = self.state.borrow();
            let Some(tab) = state.tabs.get(&tab_id) else {
                return;
            };
            if tab.group_id == target || !state.groups.iter().any(|g| g.id == target) {
                return;
            }
            let mut ids = Vec::new();
            tab.layout.leaves(&mut ids);
            (
                tab.group_id,
                ids.iter()
                    .filter_map(|id| {
                        state
                            .sessions
                            .values()
                            .find(|s| s.persistent_id == *id)
                            .map(|s| s.id)
                    })
                    .collect::<Vec<_>>(),
                tab.focused_session_id,
            )
        };
        if members.is_empty() {
            return;
        }
        {
            let mut state = self.state.borrow_mut();
            for sid in &members {
                let session = &state.sessions[sid];
                let pinned_tile = session.pinned_tile.clone();
                let compact_button = session.compact_button.clone();
                remove_from_box_parent(&compact_button);
                if let Some(old) = state.groups.iter_mut().find(|g| g.id == old_group_id) {
                    remove_pinned_session(&old.pinned_flow, &pinned_tile);
                    old.session_ids.retain(|id| id != sid);
                }
                if let Some(new) = state.groups.iter_mut().find(|g| g.id == target) {
                    insert_pinned_session(&new.pinned_flow, &pinned_tile);
                    new.compact_list.append(&compact_button);
                    new.session_ids.push(*sid);
                }
                state.sessions.get_mut(sid).unwrap().group_id = target;
            }
            if let Some(old) = state.groups.iter_mut().find(|g| g.id == old_group_id) {
                old.tab_ids.retain(|id| *id != tab_id);
                if old
                    .active_session_id
                    .is_some_and(|id| members.contains(&id))
                {
                    old.active_session_id = old.session_ids.first().copied();
                }
            }
            let focused_sid = members
                .iter()
                .find(|sid| state.sessions[sid].persistent_id == focused)
                .copied();
            if let Some(new) = state.groups.iter_mut().find(|g| g.id == target) {
                new.tab_ids.push(tab_id);
                new.active_session_id = focused_sid;
            }
            state.tabs.get_mut(&tab_id).unwrap().group_id = target;
        }
        self.refresh_tab_sidebar(old_group_id);
        self.refresh_tab_sidebar(target);
        if let Some(sid) = self.session_by_uuid(focused) {
            self.select_session(target, sid);
        }
        self.mark_dirty();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edge_zones_prefer_the_nearest_side() {
        assert_eq!(
            layout::edge_at(5.0, 50.0, 100.0, 100.0),
            Some(TileEdge::Left)
        );
        assert_eq!(
            layout::edge_at(95.0, 50.0, 100.0, 100.0),
            Some(TileEdge::Right)
        );
        assert_eq!(
            layout::edge_at(50.0, 5.0, 100.0, 100.0),
            Some(TileEdge::Top)
        );
        assert_eq!(
            layout::edge_at(50.0, 95.0, 100.0, 100.0),
            Some(TileEdge::Bottom)
        );
        assert_eq!(layout::edge_at(50.0, 50.0, 100.0, 100.0), None);
    }
}
