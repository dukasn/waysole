use super::*;

pub(super) fn edge_at(x: f64, y: f64, width: f64, height: f64) -> Option<TileEdge> {
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let distances = [
        (x / width, TileEdge::Left),
        ((width - x) / width, TileEdge::Right),
        (y / height, TileEdge::Top),
        ((height - y) / height, TileEdge::Bottom),
    ];
    distances
        .into_iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .and_then(|(distance, edge)| (distance <= 0.25).then_some(edge))
}

pub(super) fn detach_pane(pane: &TerminalSessionPane) {
    let widget = pane.widget();
    if let Some(parent) = widget.parent() {
        if let Ok(overlay) = parent.clone().downcast::<gtk::Overlay>() {
            overlay.set_child(None::<&gtk::Widget>);
        } else if let Ok(container) = parent.clone().downcast::<gtk::Box>() {
            container.remove(widget);
        } else if let Ok(paned) = parent.downcast::<gtk::Paned>() {
            if paned.start_child().as_ref() == Some(widget) {
                paned.set_start_child(None::<&gtk::Widget>);
            }
            if paned.end_child().as_ref() == Some(widget) {
                paned.set_end_child(None::<&gtk::Widget>);
            }
        }
    }
}

fn set_ratio_at(node: &mut SplitNode, path: &[bool], ratio: f64) {
    if let SplitNode::Split {
        ratio: stored,
        first,
        second,
        ..
    } = node
    {
        if path.is_empty() {
            *stored = ratio.clamp(0.1, 0.9);
        } else {
            set_ratio_at(if path[0] { second } else { first }, &path[1..], ratio);
        }
    }
}

fn ratio_at(node: &SplitNode, path: &[bool]) -> Option<f64> {
    match node {
        SplitNode::Split {
            ratio,
            first,
            second,
            ..
        } => {
            if path.is_empty() {
                Some(*ratio)
            } else {
                ratio_at(if path[0] { second } else { first }, &path[1..])
            }
        }
        SplitNode::Leaf { .. } => None,
    }
}

fn leaf_path(node: &SplitNode, target: SessionId, path: &mut Vec<bool>) -> bool {
    match node {
        SplitNode::Leaf { session_id } => *session_id == target,
        SplitNode::Split { first, second, .. } => {
            path.push(false);
            if leaf_path(first, target, path) {
                return true;
            }
            path.pop();
            path.push(true);
            if leaf_path(second, target, path) {
                return true;
            }
            path.pop();
            false
        }
    }
}

fn node_at<'a>(mut node: &'a SplitNode, path: &[bool]) -> Option<&'a SplitNode> {
    for second in path {
        node = match node {
            SplitNode::Split {
                first, second: end, ..
            } => {
                if *second {
                    end
                } else {
                    first
                }
            }
            SplitNode::Leaf { .. } => return None,
        };
    }
    Some(node)
}

fn minimum_layout_size(
    node: &SplitNode,
    panes: &HashMap<SessionId, Rc<TerminalSessionPane>>,
) -> (i32, i32) {
    match node {
        SplitNode::Leaf { session_id } => panes[session_id].minimum_tile_size(),
        SplitNode::Split {
            orientation,
            first,
            second,
            ..
        } => {
            let a = minimum_layout_size(first, panes);
            let b = minimum_layout_size(second, panes);
            match orientation {
                SplitOrientation::Horizontal => (a.0 + b.0 + 12, a.1.max(b.1)),
                SplitOrientation::Vertical => (a.0.max(b.0), a.1 + b.1 + 12),
            }
        }
    }
}

fn bounded_position(
    position: i32,
    span: i32,
    first_min: i32,
    second_min: i32,
    narrow: bool,
) -> i32 {
    let fractional = position.clamp((span as f64 * 0.1) as i32, (span as f64 * 0.9) as i32);
    if narrow || span < first_min + second_min + 12 {
        fractional
    } else {
        fractional.clamp(first_min, span - second_min - 12)
    }
}

impl WorkspaceController {
    pub(in crate::workspace) fn attach_singleton_drag(
        &self,
        widget: &impl IsA<gtk::Widget>,
        session_id: usize,
        persistent_id: SessionId,
    ) {
        let drag = gtk::DragSource::new();
        drag.set_actions(gtk::gdk::DragAction::MOVE);
        let controller = self.clone();
        drag.connect_prepare(move |_, _, _| {
            let state = controller.state.borrow();
            let session = state.sessions.get(&session_id)?;
            let tab = state.tabs.get(&session.tab_id)?;
            if !matches!(tab.layout, SplitNode::Leaf { .. }) {
                return None;
            }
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
        widget.add_controller(drag);
    }
    pub fn set_narrow_tiling(&self, narrow: bool) {
        self.ui.narrow_tiling.set(narrow);
        // GTK must allow shrinking at all widths, otherwise a large nested layout
        // can prevent the window from ever reaching its narrow breakpoint.
        // Divider motion is constrained to the terminal minimums while space permits.
    }
    pub(in crate::workspace) fn session_by_uuid(&self, id: SessionId) -> Option<usize> {
        self.state
            .borrow()
            .sessions
            .values()
            .find(|session| session.persistent_id == id)
            .map(|session| session.id)
    }

    pub(in crate::workspace) fn session_id_from_drag(
        &self,
        value: &gtk::glib::Value,
    ) -> Option<usize> {
        let id = Uuid::parse_str(&value.get::<String>().ok()?).ok()?;
        self.session_by_uuid(id)
    }

    pub(in crate::workspace) fn render_tab(&self, tab_id: TabId) {
        let (layout, root, panes) = {
            let state = self.state.borrow();
            let Some(tab) = state.tabs.get(&tab_id) else {
                return;
            };
            let mut ids = Vec::new();
            tab.layout.leaves(&mut ids);
            let panes: HashMap<SessionId, Rc<TerminalSessionPane>> = ids
                .iter()
                .filter_map(|id| {
                    state
                        .sessions
                        .values()
                        .find(|session| session.persistent_id == *id)
                        .map(|session| (*id, session.pane.clone()))
                })
                .collect();
            (tab.layout.clone(), tab.root.clone(), panes)
        };
        for pane in panes.values() {
            detach_pane(pane);
        }
        while let Some(child) = root.first_child() {
            root.remove(&child);
        }
        let widget = self.build_node(tab_id, &layout, &[], &panes);
        root.append(&widget);
        self.refresh_tab_title(tab_id);
    }

    pub(super) fn render_new_split(
        &self,
        tab_id: TabId,
        target_id: SessionId,
        source_id: SessionId,
        target_pane: &Rc<TerminalSessionPane>,
        source_pane: &Rc<TerminalSessionPane>,
    ) -> bool {
        let layout = {
            let state = self.state.borrow();
            let Some(tab) = state.tabs.get(&tab_id) else {
                return false;
            };
            tab.layout.clone()
        };
        let mut path = Vec::new();
        if !leaf_path(&layout, target_id, &mut path) || path.is_empty() {
            return false;
        }
        path.pop();
        let Some(node) = node_at(&layout, &path) else {
            return false;
        };
        let Some(old_leaf) = target_pane
            .widget()
            .parent()
            .and_then(|w| w.downcast::<gtk::Overlay>().ok())
        else {
            return false;
        };
        let Some(parent) = old_leaf.parent() else {
            return false;
        };
        let was_start = parent
            .clone()
            .downcast::<gtk::Paned>()
            .ok()
            .is_some_and(|p| p.start_child().as_ref() == Some(old_leaf.upcast_ref()));
        detach_pane(target_pane);
        detach_pane(source_pane);
        let panes = HashMap::from([
            (target_id, target_pane.clone()),
            (source_id, source_pane.clone()),
        ]);
        let widget = self.build_node(tab_id, node, &path, &panes);
        if let Ok(box_parent) = parent.clone().downcast::<gtk::Box>() {
            box_parent.remove(&old_leaf);
            box_parent.append(&widget);
        } else if let Ok(paned) = parent.downcast::<gtk::Paned>() {
            if was_start {
                paned.set_start_child(None::<&gtk::Widget>);
                paned.set_start_child(Some(&widget));
            } else {
                paned.set_end_child(None::<&gtk::Widget>);
                paned.set_end_child(Some(&widget));
            }
        } else {
            return false;
        }
        self.refresh_tab_title(tab_id);
        true
    }

    pub(in crate::workspace) fn restore_group_tabs(
        &self,
        group_id: usize,
        saved_tabs: &[SavedTab],
    ) {
        let mut pages_to_close = Vec::new();
        let mut tab_ids = Vec::new();
        {
            let mut state = self.state.borrow_mut();
            for saved in saved_tabs {
                let mut members = Vec::new();
                saved.layout.leaves(&mut members);
                let Some(representative) = state
                    .sessions
                    .values()
                    .find(|s| s.persistent_id == members[0])
                    .map(|s| s.id)
                else {
                    continue;
                };
                let old_id = state.sessions[&representative].tab_id;
                let Some(mut tab) = state.tabs.remove(&old_id) else {
                    continue;
                };
                tab.id = saved.id;
                tab.layout = saved.layout.clone();
                tab.name = saved.name.clone();
                tab.pinned = saved.pinned;
                tab.focused_session_id = saved.focused_session_id;
                tab.representative = representative;
                for member in &members {
                    if let Some(sid) = state
                        .sessions
                        .values()
                        .find(|s| s.persistent_id == *member)
                        .map(|s| s.id)
                    {
                        if sid != representative {
                            let previous = state.sessions[&sid].tab_id;
                            if let Some(old_tab) = state.tabs.remove(&previous) {
                                pages_to_close.push(old_tab.page);
                            }
                        }
                        if let Some(entry) = state.sessions.get_mut(&sid) {
                            entry.tab_id = saved.id;
                            entry.tab_page = tab.page.clone();
                            entry.pinned = saved.pinned && sid == representative;
                        }
                    }
                }
                state.tabs.insert(saved.id, tab);
                tab_ids.push(saved.id);
            }
            if let Some(group) = state.groups.iter_mut().find(|g| g.id == group_id) {
                group.tab_ids = tab_ids.clone();
            }
        }
        for tab_id in tab_ids {
            self.render_tab(tab_id);
        }
        self.syncing.set(true);
        for page in pages_to_close {
            self.ui.tab_view.close_page(&page);
        }
        self.syncing.set(false);
        self.refresh_tab_sidebar(group_id);
    }

    fn build_node(
        &self,
        tab_id: TabId,
        node: &SplitNode,
        path: &[bool],
        panes: &HashMap<SessionId, Rc<TerminalSessionPane>>,
    ) -> gtk::Widget {
        match node {
            SplitNode::Leaf { session_id } => {
                let pane = panes
                    .get(session_id)
                    .expect("layout references a missing pane");
                let overlay = gtk::Overlay::new();
                overlay.add_css_class("tile-leaf");
                overlay.set_hexpand(true);
                overlay.set_vexpand(true);
                overlay.set_child(Some(pane.widget()));
                let preview = gtk::Box::new(gtk::Orientation::Vertical, 0);
                preview.add_css_class("tile-drop-preview");
                preview.set_can_target(false);
                preview.set_visible(false);
                overlay.add_overlay(&preview);
                let drop = gtk::DropTarget::new(String::static_type(), gtk::gdk::DragAction::MOVE);
                {
                    let overlay = overlay.clone();
                    let preview = preview.clone();
                    drop.connect_motion(move |_, x, y| {
                        let edge = edge_at(x, y, overlay.width() as f64, overlay.height() as f64);
                        if let Some(edge) = edge {
                            preview.set_visible(true);
                            match edge {
                                TileEdge::Left | TileEdge::Right => {
                                    preview.set_halign(if edge == TileEdge::Left {
                                        gtk::Align::Start
                                    } else {
                                        gtk::Align::End
                                    });
                                    preview.set_valign(gtk::Align::Fill);
                                    preview.set_size_request(overlay.width() / 2, -1);
                                }
                                TileEdge::Top | TileEdge::Bottom => {
                                    preview.set_halign(gtk::Align::Fill);
                                    preview.set_valign(if edge == TileEdge::Top {
                                        gtk::Align::Start
                                    } else {
                                        gtk::Align::End
                                    });
                                    preview.set_size_request(-1, overlay.height() / 2);
                                }
                            }
                            gtk::gdk::DragAction::MOVE
                        } else {
                            preview.set_visible(false);
                            gtk::gdk::DragAction::empty()
                        }
                    });
                }
                {
                    let preview = preview.clone();
                    drop.connect_leave(move |_| preview.set_visible(false));
                }
                {
                    let controller = self.clone();
                    let overlay = overlay.clone();
                    let preview = preview.clone();
                    let target = *session_id;
                    drop.connect_drop(move |_, value, x, y| {
                        preview.set_visible(false);
                        let Some(source) = controller.session_id_from_drag(value) else {
                            return false;
                        };
                        let Some(target) = controller.session_by_uuid(target) else {
                            return false;
                        };
                        let Some(edge) =
                            edge_at(x, y, overlay.width() as f64, overlay.height() as f64)
                        else {
                            return false;
                        };
                        controller.tile_session(source, target, edge)
                    });
                }
                overlay.add_controller(drop);
                overlay.upcast()
            }
            SplitNode::Split {
                orientation,
                first,
                second,
                ..
            } => {
                let gtk_orientation = match orientation {
                    SplitOrientation::Horizontal => gtk::Orientation::Horizontal,
                    SplitOrientation::Vertical => gtk::Orientation::Vertical,
                };
                let paned = gtk::Paned::new(gtk_orientation);
                paned.set_hexpand(true);
                paned.set_vexpand(true);
                paned.set_wide_handle(true);
                paned.set_shrink_start_child(true);
                paned.set_shrink_end_child(true);
                paned.set_resize_start_child(true);
                paned.set_resize_end_child(true);
                let mut first_path = path.to_vec();
                first_path.push(false);
                let mut second_path = path.to_vec();
                second_path.push(true);
                paned.set_start_child(Some(&self.build_node(tab_id, first, &first_path, panes)));
                paned.set_end_child(Some(&self.build_node(tab_id, second, &second_path, panes)));
                let first_min = minimum_layout_size(first, panes);
                let second_min = minimum_layout_size(second, panes);
                let first_min = if *orientation == SplitOrientation::Horizontal {
                    first_min.0
                } else {
                    first_min.1
                };
                let second_min = if *orientation == SplitOrientation::Horizontal {
                    second_min.0
                } else {
                    second_min.1
                };
                let last_span = Rc::new(Cell::new(0i32));
                let setting = Rc::new(Cell::new(false));
                let controller = self.clone();
                let node_path = path.to_vec();
                let last_span_for_notify = last_span.clone();
                let setting_for_notify = setting.clone();
                paned.connect_position_notify(move |paned| {
                    if setting_for_notify.get() {
                        return;
                    }
                    let span = if paned.orientation() == gtk::Orientation::Horizontal {
                        paned.width()
                    } else {
                        paned.height()
                    };
                    if span <= 0 {
                        return;
                    }
                    let previous = last_span_for_notify.replace(span);
                    if previous != span {
                        let weak = paned.downgrade();
                        let controller = controller.clone();
                        let path = node_path.clone();
                        let setting = setting_for_notify.clone();
                        gtk::glib::idle_add_local_once(move || {
                            if let Some(paned) = weak.upgrade() {
                                let span = if paned.orientation() == gtk::Orientation::Horizontal {
                                    paned.width()
                                } else {
                                    paned.height()
                                };
                                let ratio = controller
                                    .state
                                    .borrow()
                                    .tabs
                                    .get(&tab_id)
                                    .and_then(|tab| ratio_at(&tab.layout, &path));
                                if let Some(ratio) = ratio.filter(|_| span > 0) {
                                    setting.set(true);
                                    let position = bounded_position(
                                        (span as f64 * ratio).round() as i32,
                                        span,
                                        first_min,
                                        second_min,
                                        controller.ui.narrow_tiling.get(),
                                    );
                                    paned.set_position(position);
                                    setting.set(false);
                                }
                            }
                        });
                        return;
                    }
                    let position = bounded_position(
                        paned.position(),
                        span,
                        first_min,
                        second_min,
                        controller.ui.narrow_tiling.get(),
                    );
                    if position != paned.position() {
                        setting_for_notify.set(true);
                        paned.set_position(position);
                        setting_for_notify.set(false);
                    }
                    let ratio = (position as f64 / span as f64).clamp(0.1, 0.9);
                    if let Some(tab) = controller.state.borrow_mut().tabs.get_mut(&tab_id) {
                        set_ratio_at(&mut tab.layout, &node_path, ratio);
                    }
                    controller.mark_dirty();
                });
                let controller = self.clone();
                let path = path.to_vec();
                paned.connect_map(move |paned| {
                    let weak = paned.downgrade();
                    let controller = controller.clone();
                    let path = path.clone();
                    let setting = setting.clone();
                    let last_span = last_span.clone();
                    gtk::glib::idle_add_local_once(move || {
                        if let Some(paned) = weak.upgrade() {
                            let span = if paned.orientation() == gtk::Orientation::Horizontal {
                                paned.width()
                            } else {
                                paned.height()
                            };
                            let ratio = controller
                                .state
                                .borrow()
                                .tabs
                                .get(&tab_id)
                                .and_then(|tab| ratio_at(&tab.layout, &path));
                            if let Some(ratio) = ratio.filter(|_| span > 0) {
                                setting.set(true);
                                let position = bounded_position(
                                    (span as f64 * ratio).round() as i32,
                                    span,
                                    first_min,
                                    second_min,
                                    controller.ui.narrow_tiling.get(),
                                );
                                paned.set_position(position);
                                last_span.set(span);
                                setting.set(false);
                            }
                        }
                    });
                });
                paned.upcast()
            }
        }
    }

    pub(in crate::workspace) fn refresh_tab_title(&self, tab_id: TabId) {
        let state = self.state.borrow();
        let Some(tab) = state.tabs.get(&tab_id) else {
            return;
        };
        let mut members = Vec::new();
        tab.layout.leaves(&mut members);
        let focused = state
            .sessions
            .values()
            .find(|session| session.persistent_id == tab.focused_session_id);
        let title = tab.name.clone().unwrap_or_else(|| {
            if members.len() == 1 {
                focused.map(|s| s.title.clone()).unwrap_or_default()
            } else {
                format!("{} panes", members.len())
            }
        });
        tab.page.set_title(&title);
        let icon = if members.len() > 1 {
            "view-grid-symbolic"
        } else {
            focused
                .map(|s| s.icon.as_str())
                .unwrap_or("utilities-terminal-symbolic")
        };
        tab.page.set_icon(Some(&gio::ThemedIcon::new(icon)));
    }
}
