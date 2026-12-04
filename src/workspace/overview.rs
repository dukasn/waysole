use super::*;

type OverviewSession = (usize, String, String, Rc<TerminalSessionPane>);
type OverviewCard = (
    usize,
    String,
    String,
    bool,
    Option<usize>,
    Vec<OverviewSession>,
);

impl WorkspaceController {
    pub fn set_overview_open(&self, open: bool) {
        if open {
            self.rebuild_overview();
            self.ui.window_stack.set_visible_child_name("overview");
        } else {
            self.ui.window_stack.set_visible_child_name("main");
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
    }

    pub(super) fn open_overview_session(&self, group_id: usize, session_id: usize) {
        self.ui.window_stack.set_visible_child_name("main");
        self.select_session(group_id, session_id);
    }

    pub(super) fn select_created_session(&self, group_id: usize, session_id: usize) {
        if self.ui.window_stack.visible_child_name().as_deref() == Some("overview") {
            self.open_overview_session(group_id, session_id);
        } else {
            self.select_session(group_id, session_id);
        }
    }

    pub(super) fn refresh_overview_if_open(&self) {
        if self.ui.window_stack.visible_child_name().as_deref() == Some("overview") {
            self.rebuild_overview();
        }
    }

    pub(super) fn rebuild_overview(&self) {
        while let Some(child) = self.ui.overview_sections.first_child() {
            self.ui.overview_sections.remove(&child);
        }

        let mut overview_css = String::new();
        let snapshot = {
            let state = self.state.borrow();
            let active_group_id = state.active_group_id;
            let all_groups: Vec<(usize, String)> = state
                .groups
                .iter()
                .map(|group| (group.id, group.name.clone()))
                .collect();

            let cards: Vec<OverviewCard> = state
                .groups
                .iter()
                .map(|group| {
                    let sessions = group
                        .session_ids
                        .iter()
                        .filter_map(|sid| {
                            state
                                .sessions
                                .get(sid)
                                .map(|s| (s.id, s.title.clone(), s.icon.clone(), s.pane.clone()))
                        })
                        .collect();
                    (
                        group.id,
                        group.name.clone(),
                        group.icon.clone(),
                        group.id == active_group_id,
                        group.active_session_id,
                        sessions,
                    )
                })
                .collect();

            (all_groups, cards)
        };

        let (all_groups, cards) = snapshot;
        for (group_id, group_name, group_icon, is_active_group, active_session_id, sessions) in
            cards
        {
            let section = gtk::Box::new(gtk::Orientation::Vertical, 12);
            section.add_css_class("workspace-overview-section");
            if is_active_group {
                section.add_css_class("active-workspace");
            }
            section.set_vexpand(false);

            let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            header.set_margin_start(4);
            header.set_margin_end(4);
            header.set_margin_top(2);
            let icon_img = gtk::Image::from_icon_name(&group_icon);
            icon_img.add_css_class("dim-label");
            header.append(&icon_img);

            let title_box = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            title_box.set_hexpand(true);
            let name_label = gtk::Label::new(Some(&group_name));
            name_label.add_css_class("heading");
            name_label.set_halign(gtk::Align::Start);
            name_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            let count_text = if sessions.len() == 1 {
                "1 session".to_string()
            } else {
                format!("{} sessions", sessions.len())
            };
            let count_label = gtk::Label::new(Some(&count_text));
            count_label.add_css_class("dim-label");
            count_label.set_halign(gtk::Align::Start);
            title_box.append(&name_label);
            title_box.append(&count_label);
            header.append(&title_box);

            let add_btn = gtk::Button::with_label("New Session");
            add_btn.set_icon_name("list-add-symbolic");
            add_btn.add_css_class("flat");
            add_btn.set_valign(gtk::Align::Center);
            add_btn.set_tooltip_text(Some("New session in workspace"));
            {
                let controller = self.clone();
                add_btn.connect_clicked(move |_| {
                    let sid = controller.create_session(group_id, true);
                    controller.select_created_session(group_id, sid);
                });
            }
            header.append(&add_btn);
            attach_context_menu(&header, {
                let controller = self.clone();
                move |anchor| controller.build_group_menu(group_id, anchor)
            });
            section.append(&header);

            let tiles = overview_session_tiles();

            for (session_id, title, icon, pane) in sessions {
                let tile = gtk::Box::new(gtk::Orientation::Vertical, 0);
                tile.add_css_class("card");
                tile.add_css_class("workspace-session-card");
                tile.add_css_class(&format!("workspace-session-{session_id}"));
                let theme = pane.preview_theme();
                overview_css.push_str(&format!(
                    ".workspace-session-card.workspace-session-{session_id} {{ background-color: {}; color: {}; }}\n",
                    theme.bg.css(),
                    theme.fg.css()
                ));
                if Some(session_id) == active_session_id && is_active_group {
                    tile.add_css_class("active-session");
                }
                size_overview_tile(&tile);

                let row = adw::ActionRow::builder().title(&title).build();
                row.set_title_lines(1);
                row.add_css_class("workspace-session-heading");
                row.add_prefix(&gtk::Image::from_icon_name(&icon));
                row.set_activatable(true);
                if Some(session_id) == active_session_id && is_active_group {
                    let active_dot = gtk::Image::from_icon_name("object-select-symbolic");
                    active_dot.add_css_class("dim-label");
                    row.add_suffix(&active_dot);
                }

                if all_groups.len() > 1 {
                    let move_btn = gtk::MenuButton::new();
                    move_btn.set_icon_name("send-to-symbolic");
                    move_btn.add_css_class("flat");
                    move_btn.add_css_class("circular");
                    move_btn.set_valign(gtk::Align::Center);
                    move_btn.set_tooltip_text(Some("Move to workspace"));

                    let move_menu = gio::Menu::new();
                    let move_actions = gio::SimpleActionGroup::new();
                    for (target_id, target_name) in &all_groups {
                        if *target_id == group_id {
                            continue;
                        }
                        let target_id = *target_id;
                        append_context_action(
                            &move_menu,
                            &move_actions,
                            &format!("move-workspace-{target_id}"),
                            target_name,
                            {
                                let controller = self.clone();
                                move || controller.move_session_to_group(session_id, target_id)
                            },
                        );
                    }
                    let pop = gtk::PopoverMenu::from_model(None::<&gio::Menu>);
                    pop.set_has_arrow(false);
                    pop.insert_action_group("context", Some(&move_actions));
                    move_btn.set_popover(Some(&pop));
                    pop.set_menu_model(Some(&move_menu));
                    row.add_suffix(&move_btn);
                }

                let close_btn = gtk::Button::from_icon_name("window-close-symbolic");
                close_btn.add_css_class("flat");
                close_btn.add_css_class("circular");
                close_btn.set_valign(gtk::Align::Center);
                close_btn.set_tooltip_text(Some("Close session"));
                {
                    let controller = self.clone();
                    close_btn.connect_clicked(move |_| {
                        controller.close_session(session_id);
                    });
                }
                row.add_suffix(&close_btn);

                {
                    let controller = self.clone();
                    row.connect_activated(move |_| {
                        controller.open_overview_session(group_id, session_id);
                    });
                }
                tile.append(&row);

                let preview_label = gtk::Label::new(None);
                preview_label.add_css_class("monospace");
                preview_label.add_css_class("workspace-session-preview");
                preview_label.set_halign(gtk::Align::Fill);
                preview_label.set_valign(gtk::Align::Start);
                preview_label.set_xalign(0.0);
                preview_label.set_yalign(0.0);
                preview_label.set_wrap(false);
                preview_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
                preview_label.set_max_width_chars(24);
                preview_label.set_lines(7);
                preview_label.set_hexpand(true);
                preview_label.set_vexpand(true);
                preview_label.set_margin_start(WORKSPACE_OVERVIEW_PREVIEW_MARGIN_HORIZONTAL);
                preview_label.set_margin_end(WORKSPACE_OVERVIEW_PREVIEW_MARGIN_HORIZONTAL);
                preview_label.set_margin_top(WORKSPACE_OVERVIEW_PREVIEW_MARGIN_TOP);
                preview_label.set_margin_bottom(WORKSPACE_OVERVIEW_PREVIEW_MARGIN_BOTTOM);
                pane.bind_preview(&preview_label);
                let controller = self.clone();
                let preview_button = overview_preview_button(
                    &preview_label,
                    &title,
                    pane.has_started(),
                    move || controller.open_overview_session(group_id, session_id),
                );
                tile.append(&preview_button);

                let drag = gtk::DragSource::new();
                drag.set_actions(gtk::gdk::DragAction::MOVE);
                drag.connect_prepare(move |_, _, _| {
                    Some(gtk::gdk::ContentProvider::for_value(
                        &(session_id as u64).to_value(),
                    ))
                });
                let drag_title = title.clone();
                let drag_icon = icon.clone();
                drag.connect_drag_begin(move |_, drag| {
                    let icon = gtk::DragIcon::for_drag(drag);
                    icon.set_child(Some(&session_drag_preview(&drag_title, &drag_icon)));
                    drag.set_hotspot(-12, -12);
                });
                tile.add_controller(drag);

                attach_context_menu(&tile, {
                    let controller = self.clone();
                    move |anchor| controller.build_session_menu(session_id, anchor)
                });

                insert_overview_tile(&tiles, &tile);
            }

            let new_tile = gtk::Button::new();
            new_tile.add_css_class("card");
            new_tile.add_css_class("workspace-new-session-tile");
            size_overview_tile(&new_tile);
            let new_tile_content = gtk::Box::new(gtk::Orientation::Vertical, 8);
            new_tile_content.set_halign(gtk::Align::Center);
            new_tile_content.set_valign(gtk::Align::Center);
            let plus = gtk::Image::from_icon_name("list-add-symbolic");
            plus.add_css_class("dim-label");
            let new_label = gtk::Label::new(Some("New Session"));
            new_label.add_css_class("dim-label");
            new_tile_content.append(&plus);
            new_tile_content.append(&new_label);
            new_tile.set_child(Some(&new_tile_content));
            {
                let controller = self.clone();
                new_tile.connect_clicked(move |_| {
                    let sid = controller.create_session(group_id, true);
                    controller.select_created_session(group_id, sid);
                });
            }
            insert_overview_tile(&tiles, &new_tile);
            section.append(&tiles);

            let drop = gtk::DropTarget::new(u64::static_type(), gtk::gdk::DragAction::MOVE);
            {
                let section_ref = section.clone();
                drop.connect_enter(move |_, _, _| {
                    section_ref.add_css_class("drop-target");
                    gtk::gdk::DragAction::MOVE
                });
            }
            {
                let section_ref = section.clone();
                drop.connect_leave(move |_| {
                    section_ref.remove_css_class("drop-target");
                });
            }
            {
                let section_ref = section.clone();
                let controller = self.clone();
                drop.connect_drop(move |_, value, _, _| {
                    section_ref.remove_css_class("drop-target");
                    if let Ok(sid) = value.get::<u64>() {
                        controller.move_session_to_group(sid as usize, group_id);
                        return true;
                    }
                    false
                });
            }
            section.add_controller(drop);

            self.ui.overview_sections.append(&section);
        }
        self.overview_css.load_from_data(&overview_css);

        let create_workspace = gtk::Button::new();
        create_workspace.add_css_class("card");
        create_workspace.add_css_class("workspace-create-section");
        let create_content = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        create_content.set_halign(gtk::Align::Center);
        create_content.set_valign(gtk::Align::Center);
        let create_icon = gtk::Image::from_icon_name("list-add-symbolic");
        let create_label = gtk::Label::new(Some("Drop a session here or create a new workspace"));
        create_label.add_css_class("dim-label");
        create_content.append(&create_icon);
        create_content.append(&create_label);
        create_workspace.set_child(Some(&create_content));
        create_workspace.set_size_request(-1, 58);
        create_workspace.set_tooltip_text(Some("Create a workspace (Ctrl+Shift+G)"));
        {
            let controller = self.clone();
            create_workspace.connect_clicked(move |_| {
                controller.create_group(None, true);
            });
        }
        let drop = gtk::DropTarget::new(u64::static_type(), gtk::gdk::DragAction::MOVE);
        create_workspace.add_css_class("workspace-create-drop-target");
        create_workspace.add_controller(drop.clone());
        {
            let target = create_workspace.clone();
            drop.connect_enter(move |_, _, _| {
                target.add_css_class("drop-target");
                gtk::gdk::DragAction::MOVE
            });
        }
        {
            let target = create_workspace.clone();
            drop.connect_leave(move |_| target.remove_css_class("drop-target"));
        }
        drop.connect_drop({
            let controller = self.clone();
            let target = create_workspace.clone();
            move |_, value, _, _| {
                target.remove_css_class("drop-target");
                if let Ok(session_id) = value.get::<u64>() {
                    let group_id = controller.create_empty_group(None, true);
                    controller.move_session_to_group(session_id as usize, group_id);
                    return true;
                }
                false
            }
        });
        self.ui.overview_sections.append(&create_workspace);
    }
}
