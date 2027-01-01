use super::*;

impl WorkspaceController {
    pub fn create_group(&self, custom_name: Option<String>, announce: bool) -> usize {
        let (name, icon, default_bg) = {
            let state = self.state.borrow();
            let id = state.next_group_id;
            let (icon, default_bg) = WORKSPACE_PRESETS[(id - 1) % WORKSPACE_PRESETS.len()];
            let name = custom_name.unwrap_or_else(|| format!("Workspace {id}"));
            (name, icon.to_string(), default_bg)
        };
        let group_id = self.create_group_raw(name.clone(), icon, default_bg);
        let initial_session_id = self.create_session(group_id, false);
        self.select_created_session(group_id, initial_session_id);

        if announce {
            self.ui
                .toast_overlay
                .add_toast(adw::Toast::new(&format!("Workspace · {name}")));
        }
        self.refresh_overview_if_open();
        self.mark_dirty();

        group_id
    }

    pub(super) fn create_empty_group(&self, custom_name: Option<String>, announce: bool) -> usize {
        let (name, icon, default_bg) = {
            let state = self.state.borrow();
            let id = state.next_group_id;
            let (icon, default_bg) = WORKSPACE_PRESETS[(id - 1) % WORKSPACE_PRESETS.len()];
            let name = custom_name.unwrap_or_else(|| format!("Workspace {id}"));
            (name, icon.to_string(), default_bg)
        };
        let group_id = self.create_group_raw(name.clone(), icon, default_bg);

        if announce {
            self.ui
                .toast_overlay
                .add_toast(adw::Toast::new(&format!("Workspace · {name}")));
        }
        self.refresh_overview_if_open();
        self.mark_dirty();
        group_id
    }

    pub(super) fn create_group_raw(
        &self,
        group_name: String,
        icon: String,
        default_bg: Rgb,
    ) -> usize {
        let group_id = {
            let mut state = self.state.borrow_mut();
            let id = state.next_group_id;
            state.next_group_id += 1;
            id
        };

        let expanded_list = gtk::ListBox::new();
        expanded_list.add_css_class("navigation-sidebar");
        expanded_list.set_selection_mode(gtk::SelectionMode::Single);
        {
            let controller = self.clone();
            expanded_list.connect_row_selected(move |_, row| {
                if controller.syncing.get() {
                    return;
                }
                let Some(row) = row else {
                    return;
                };
                let session_id = {
                    let state = controller.state.borrow();
                    state
                        .sessions
                        .values()
                        .find(|session| {
                            session.group_id == group_id
                                && session.expanded_row.upcast_ref::<gtk::ListBoxRow>() == row
                        })
                        .map(|session| session.id)
                };
                if let Some(session_id) = session_id {
                    controller.select_session(group_id, session_id);
                }
            });
        }

        let pinned_flow = pinned_session_flow();
        let pinned_empty = gtk::Label::new(Some("Drag a session here to pin"));
        pinned_empty.add_css_class("dim-label");
        pinned_empty.add_css_class("pinned-session-empty");
        pinned_empty.set_wrap(true);
        let pinned_area = gtk::Box::new(gtk::Orientation::Vertical, 0);
        pinned_area.add_css_class("pinned-session-area");
        pinned_area.append(&pinned_empty);
        pinned_area.append(&pinned_flow);
        let pin_drop = gtk::DropTarget::new(String::static_type(), gtk::gdk::DragAction::MOVE);
        {
            let area = pinned_area.downgrade();
            pin_drop.connect_enter(move |_, _, _| {
                if let Some(area) = area.upgrade() {
                    area.add_css_class("drop-target");
                }
                gtk::gdk::DragAction::MOVE
            });
        }
        {
            let area = pinned_area.downgrade();
            pin_drop.connect_leave(move |_| {
                if let Some(area) = area.upgrade() {
                    area.remove_css_class("drop-target");
                }
            });
        }
        {
            let controller = self.clone();
            let area = pinned_area.downgrade();
            pin_drop.connect_drop(move |_, value, _, _| {
                if let Some(area) = area.upgrade() {
                    area.remove_css_class("drop-target");
                }
                controller
                    .session_id_from_drag(value)
                    .is_some_and(|id| controller.pin_dropped_session(group_id, id))
            });
        }
        pinned_area.add_controller(pin_drop);

        let pinned_separator = gtk::Separator::new(gtk::Orientation::Horizontal);
        pinned_separator.set_margin_start(SIDEBAR_CONTENT_INSET);
        pinned_separator.set_margin_end(SIDEBAR_CONTENT_INSET);
        pinned_separator.set_margin_bottom(SIDEBAR_CONTROL_GAP);
        pinned_separator.set_visible(false);

        let new_session_button = gtk::Button::new();
        new_session_button.add_css_class("flat");
        new_session_button.add_css_class("new-session-button");
        new_session_button.set_action_name(Some("win.new-session"));
        new_session_button.set_tooltip_text(Some("New session (Ctrl+Shift+T)"));
        let button_content = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        button_content.append(&gtk::Image::from_icon_name("tab-new-symbolic"));
        button_content.append(&gtk::Label::new(Some("New Session")));
        new_session_button.set_child(Some(&button_content));

        let session_list = gtk::Box::new(gtk::Orientation::Vertical, 0);
        session_list.append(&expanded_list);
        session_list.append(&new_session_button);
        let scrolled = gtk::ScrolledWindow::new();
        scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scrolled.set_child(Some(&session_list));
        scrolled.set_vexpand(true);

        let expanded_page = gtk::Box::new(gtk::Orientation::Vertical, 0);
        expanded_page.set_vexpand(true);
        expanded_page.append(&pinned_area);
        expanded_page.append(&pinned_separator);
        expanded_page.append(&scrolled);

        let compact_list = gtk::Box::new(gtk::Orientation::Vertical, SIDEBAR_CONTROL_GAP);
        compact_list.set_halign(gtk::Align::Center);
        compact_list.set_width_request(SIDEBAR_COMPACT_WIDTH);
        let compact_pinned_separator = gtk::Separator::new(gtk::Orientation::Horizontal);
        compact_pinned_separator.set_margin_start(SIDEBAR_CONTENT_INSET);
        compact_pinned_separator.set_margin_end(SIDEBAR_CONTENT_INSET);
        compact_pinned_separator.set_visible(false);
        compact_list.append(&compact_pinned_separator);

        let switcher_button = self.make_switcher_button(group_id, &icon, &group_name);
        let compact_switcher_button = self.make_switcher_button(group_id, &icon, &group_name);
        compact_switcher_button.set_halign(gtk::Align::Center);
        compact_switcher_button.set_valign(gtk::Align::Center);
        compact_switcher_button.set_size_request(SIDEBAR_CONTROL_SIZE, SIDEBAR_CONTROL_SIZE);

        let page_name = format!("group-{group_id}");
        self.ui
            .expanded_groups_stack
            .add_named(&expanded_page, Some(&page_name));
        self.ui
            .compact_groups_stack
            .add_named(&compact_list, Some(&page_name));
        self.ui.switcher_strip.append(&switcher_button);
        self.ui
            .compact_switcher_strip
            .append(&compact_switcher_button);

        {
            let mut state = self.state.borrow_mut();
            state.groups.push(WorkspaceGroup {
                id: group_id,
                name: group_name,
                icon,
                default_bg,
                active_session_id: None,
                last_cwd: None,
                session_ids: Vec::new(),
                tab_ids: Vec::new(),
                expanded_page,
                pinned_flow,
                pinned_empty,
                pinned_separator,
                expanded_list,
                compact_list,
                compact_pinned_separator,
                switcher_button,
                compact_switcher_button,
            });
        }

        group_id
    }

    pub(super) fn make_switcher_button(
        &self,
        group_id: usize,
        icon: &str,
        group_name: &str,
    ) -> gtk::ToggleButton {
        let button = gtk::ToggleButton::new();
        button.set_icon_name(icon);
        button.add_css_class("flat");
        button.add_css_class("workspace-pill");
        button.set_tooltip_text(Some(group_name));
        let controller = self.clone();
        button.connect_clicked(move |btn| {
            if controller.syncing.get() {
                return;
            }
            if !btn.is_active() {
                controller.syncing.set(true);
                btn.set_active(true);
                controller.syncing.set(false);
                return;
            }
            controller.switch_group(group_id);
        });
        attach_context_menu(&button, {
            let controller = self.clone();
            move |anchor| controller.build_group_menu(group_id, anchor)
        });
        button
    }

    pub fn rename_group(&self, group_id: usize, new_name: String) {
        let active_info = {
            let mut state = self.state.borrow_mut();
            let active_group_id = state.active_group_id;
            let Some(group) = state.groups.iter_mut().find(|group| group.id == group_id) else {
                return;
            };
            group.name = new_name.clone();
            group.switcher_button.set_tooltip_text(Some(&new_name));
            group
                .compact_switcher_button
                .set_tooltip_text(Some(&new_name));

            if group_id == active_group_id {
                let sub = group
                    .active_session_id
                    .and_then(|sid| state.sessions.get(&sid))
                    .map(|s| format!("{new_name} · {}", s.cwd))
                    .unwrap_or_else(|| "No open sessions".to_string());
                Some(sub)
            } else {
                None
            }
        };

        if let Some(subtitle) = active_info {
            if subtitle == "No open sessions" {
                self.ui.content_title.set_title(&new_name);
            }
            self.ui.content_title.set_subtitle(&subtitle);
        }
        self.refresh_overview_if_open();
        self.mark_dirty();
    }

    pub fn set_group_icon(&self, group_id: usize, new_icon: &'static str) {
        {
            let mut state = self.state.borrow_mut();
            let Some(group) = state.groups.iter_mut().find(|group| group.id == group_id) else {
                return;
            };
            group.icon = new_icon.to_string();
            group.switcher_button.set_icon_name(new_icon);
            group.compact_switcher_button.set_icon_name(new_icon);
        }
        self.refresh_overview_if_open();
        self.mark_dirty();
    }

    pub fn close_group(&self, group_id: usize) {
        let removal = {
            let mut state = self.state.borrow_mut();
            if state.groups.len() <= 1 {
                return;
            }
            let Some(pos) = state.groups.iter().position(|group| group.id == group_id) else {
                return;
            };
            let group = state.groups.remove(pos);
            let pages: Vec<adw::TabPage> = group
                .tab_ids
                .iter()
                .filter_map(|id| state.tabs.remove(id).map(|tab| tab.page))
                .collect();
            for sid in &group.session_ids {
                state.sessions.remove(sid);
            }

            let next_group_id = if state.active_group_id == group_id {
                let next_idx = pos.min(state.groups.len() - 1);
                Some(state.groups[next_idx].id)
            } else {
                None
            };
            (group, pages, next_group_id)
        };

        let (group, pages, next_group_id) = removal;
        if let Some(next_id) = next_group_id {
            self.switch_group(next_id);
        }

        self.syncing.set(true);
        for page in pages {
            self.ui.tab_view.close_page(&page);
        }
        self.syncing.set(false);

        self.ui.expanded_groups_stack.remove(&group.expanded_page);
        self.ui.compact_groups_stack.remove(&group.compact_list);
        self.ui.switcher_strip.remove(&group.switcher_button);
        self.ui
            .compact_switcher_strip
            .remove(&group.compact_switcher_button);
        self.refresh_overview_if_open();
        self.mark_dirty();
    }
}
