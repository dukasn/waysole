use super::*;

impl WorkspaceController {
    pub(super) fn build_session_menu(
        &self,
        session_id: usize,
        anchor: &gtk::Widget,
    ) -> gtk::PopoverMenu {
        let (title, icon, tab_id, is_pinned, is_grouped, current_group_id, other_groups) = {
            let state = self.state.borrow();
            let Some(session) = state.sessions.get(&session_id) else {
                return empty_context_menu();
            };
            let others: Vec<(usize, String)> = state
                .groups
                .iter()
                .filter(|group| group.id != session.group_id)
                .map(|group| (group.id, group.name.clone()))
                .collect();
            let (is_pinned, is_grouped) = state
                .tabs
                .get(&session.tab_id)
                .map(|tab| (tab.pinned, !matches!(tab.layout, SplitNode::Leaf { .. })))
                .unwrap_or((false, false));
            (
                session.title.clone(),
                session.icon.clone(),
                session.tab_id,
                is_pinned,
                is_grouped,
                session.group_id,
                others,
            )
        };

        let menu = gio::Menu::new();
        let actions = gio::SimpleActionGroup::new();

        let primary = gio::Menu::new();
        append_context_action(
            &primary,
            &actions,
            "toggle-pin",
            if is_pinned {
                "Unpin from Workspace"
            } else {
                "Pin to Workspace"
            },
            {
                let controller = self.clone();
                move || controller.toggle_pin_session(session_id)
            },
        );

        self.append_session_rename(&primary, &actions, session_id, &title);

        append_context_action(&primary, &actions, "change-icon", "Change Icon…", {
            let controller = self.clone();
            let icon = icon.clone();
            move || {
                let c = controller.clone();
                prompt_icon_picker(
                    &controller.ui.window_stack,
                    "Session Icon",
                    &icon,
                    move |new_icon| c.set_session_icon(session_id, new_icon),
                );
            }
        });
        menu.append_section(None, &primary);

        self.append_session_palette(&menu, &actions, session_id);
        let split = gio::Menu::new();
        for (action, label, edge) in [
            ("split-right", "Split Side by Side", TileEdge::Right),
            ("split-bottom", "Split Above/Below", TileEdge::Bottom),
        ] {
            append_context_action(&split, &actions, action, label, {
                let controller = self.clone();
                move || {
                    let group_id = controller
                        .state
                        .borrow()
                        .sessions
                        .get(&session_id)
                        .map(|s| s.group_id);
                    if let Some(group_id) = group_id {
                        controller.select_session(group_id, session_id);
                        controller.split_focused(edge);
                    }
                }
            });
        }
        menu.append_section(None, &split);

        if !other_groups.is_empty() {
            let move_to_workspace = gio::Menu::new();
            for (target_id, target_name) in &other_groups {
                let target_id = *target_id;
                if target_id == current_group_id {
                    continue;
                }
                append_context_action(
                    &move_to_workspace,
                    &actions,
                    &format!("move-workspace-{target_id}"),
                    target_name,
                    {
                        let controller = self.clone();
                        move || controller.move_session_to_group(session_id, target_id)
                    },
                );
            }
            if move_to_workspace.n_items() > 0 {
                let move_submenu = gio::MenuItem::new(Some("Move to Workspace"), None::<&str>);
                move_submenu.set_submenu(Some(&move_to_workspace));
                menu.append_item(&move_submenu);
            }
        }

        if is_grouped {
            let tab_group = gio::Menu::new();
            if !other_groups.is_empty() {
                let move_tab_to_workspace = gio::Menu::new();
                for (target_id, target_name) in &other_groups {
                    let target_id = *target_id;
                    append_context_action(
                        &move_tab_to_workspace,
                        &actions,
                        &format!("move-tab-workspace-{target_id}"),
                        target_name,
                        {
                            let controller = self.clone();
                            move || controller.move_tab_to_group(tab_id, target_id)
                        },
                    );
                }
                if move_tab_to_workspace.n_items() > 0 {
                    let move_submenu =
                        gio::MenuItem::new(Some("Move Tab Group to Workspace"), None::<&str>);
                    move_submenu.set_submenu(Some(&move_tab_to_workspace));
                    tab_group.append_item(&move_submenu);
                }
            }
            append_context_action(&tab_group, &actions, "ungroup-tab", "Ungroup Tab", {
                let controller = self.clone();
                move || controller.ungroup_tab(tab_id)
            });
            menu.append_section(None, &tab_group);
        }

        let destructive = gio::Menu::new();
        append_context_action(&destructive, &actions, "close-session", "Close Session", {
            let controller = self.clone();
            move || controller.close_session(session_id)
        });
        menu.append_section(None, &destructive);

        let popover = make_context_popover(anchor, &menu, &actions);
        let controller = self.clone();
        popover.connect_closed(move |_| controller.focus_active_session());
        popover
    }

    fn append_session_rename(
        &self,
        menu: &gio::Menu,
        actions: &gio::SimpleActionGroup,
        session_id: usize,
        title: &str,
    ) {
        append_context_action(menu, actions, "rename", "Rename Session…", {
            let controller = self.clone();
            let title = title.to_string();
            move || {
                let c = controller.clone();
                prompt_rename(
                    &controller.ui.window_stack,
                    "Rename Session",
                    &title,
                    move |new_name| c.rename_session(session_id, new_name),
                );
            }
        });
    }

    fn append_session_palette(
        &self,
        menu: &gio::Menu,
        actions: &gio::SimpleActionGroup,
        session_id: usize,
    ) {
        append_context_action(menu, actions, "session-palette", "Session Palette…", {
            let controller = self.clone();
            move || {
                if let Some(dialog) = controller.make_session_palette_dialog(session_id) {
                    present_context_dialog(&dialog, &controller.ui.window_stack);
                }
            }
        });
    }

    fn make_session_palette_dialog(&self, session_id: usize) -> Option<adw::PreferencesDialog> {
        let palette_override = {
            let state = self.state.borrow();
            let Some(session) = state.sessions.get(&session_id) else {
                eprintln!("cannot choose a palette for a missing session");
                return None;
            };
            session.palette_override.clone()
        };
        let dialog = adw::PreferencesDialog::new();
        dialog.set_title("Session Palette");
        dialog.set_search_enabled(false);
        dialog.set_content_width(620);
        dialog.set_content_height(650);

        let page = adw::PreferencesPage::new();
        let default_group = adw::PreferencesGroup::new();
        let default_row = adw::ActionRow::builder()
            .title("Use Default")
            .subtitle(find_palette(&self.ui.active_palette.borrow()).name)
            .activatable(true)
            .build();
        let check = gtk::Image::from_icon_name("object-select-symbolic");
        check.set_visible(palette_override.is_none());
        default_row.add_suffix(&check);
        {
            let controller = self.clone();
            let dialog = dialog.downgrade();
            default_row.connect_activated(move |_| {
                controller.set_session_palette(session_id, None);
                if let Some(dialog) = dialog.upgrade() {
                    dialog.close();
                }
            });
        }
        default_group.add(&default_row);
        page.add(&default_group);

        let palettes = adw::PreferencesGroup::builder()
            .title("Palettes")
            .description("Choose a palette for this session")
            .build();
        let controller = self.clone();
        let dialog_weak = dialog.downgrade();
        palettes.add(&crate::palette_picker::make_palette_grid(
            palette_override.as_deref(),
            move |palette_id| {
                controller.set_session_palette(session_id, Some(palette_id.to_string()));
                if let Some(dialog) = dialog_weak.upgrade() {
                    dialog.close();
                }
            },
        ));
        page.add(&palettes);
        dialog.add(&page);
        Some(dialog)
    }

    pub(super) fn append_terminal_session_menu(
        &self,
        menu: &gio::Menu,
        actions: &gio::SimpleActionGroup,
        session_id: usize,
    ) {
        let title = {
            let state = self.state.borrow();
            let Some(session) = state.sessions.get(&session_id) else {
                return;
            };
            session.title.clone()
        };
        let session = gio::Menu::new();
        session.append(Some("New Session"), Some("win.new-session"));
        self.append_session_rename(&session, actions, session_id, &title);
        menu.append_section(None, &session);
        self.append_session_palette(menu, actions, session_id);
        let split = gio::Menu::new();
        split.append(Some("Split Side by Side"), Some("win.split-right"));
        split.append(Some("Split Above/Below"), Some("win.split-bottom"));
        menu.append_section(None, &split);

        let zoom = gio::Menu::new();
        zoom.append(Some("Zoom In"), Some("win.zoom-in"));
        zoom.append(Some("Zoom Out"), Some("win.zoom-out"));
        zoom.append(Some("Reset Zoom"), Some("win.zoom-reset"));
        menu.append_submenu(Some("Zoom"), &zoom);
        let settings = gio::Menu::new();
        settings.append(Some("Preferences"), Some("win.preferences"));
        menu.append_section(None, &settings);
    }

    pub(super) fn build_group_menu(
        &self,
        group_id: usize,
        anchor: &gtk::Widget,
    ) -> gtk::PopoverMenu {
        let (name, icon, can_close) = {
            let state = self.state.borrow();
            let Some(group) = state.groups.iter().find(|group| group.id == group_id) else {
                return empty_context_menu();
            };
            (
                group.name.clone(),
                group.icon.clone(),
                state.groups.len() > 1,
            )
        };

        let menu = gio::Menu::new();
        let actions = gio::SimpleActionGroup::new();
        let primary = gio::Menu::new();

        append_context_action(&primary, &actions, "new-session", "New Session", {
            let controller = self.clone();
            move || {
                let session_id = controller.create_session(group_id, true);
                controller.select_created_session(group_id, session_id);
            }
        });

        append_context_action(&primary, &actions, "rename", "Rename Workspace…", {
            let controller = self.clone();
            let name = name.clone();
            move || {
                let c = controller.clone();
                prompt_rename(
                    &controller.ui.window_stack,
                    "Rename Workspace",
                    &name,
                    move |new_name| c.rename_group(group_id, new_name),
                );
            }
        });

        append_context_action(&primary, &actions, "change-icon", "Change Icon…", {
            let controller = self.clone();
            let icon = icon.clone();
            move || {
                let c = controller.clone();
                prompt_icon_picker(
                    &controller.ui.window_stack,
                    "Workspace Icon",
                    &icon,
                    move |new_icon| c.set_group_icon(group_id, new_icon),
                );
            }
        });
        menu.append_section(None, &primary);

        if can_close {
            let destructive = gio::Menu::new();
            append_context_action(
                &destructive,
                &actions,
                "close-workspace",
                "Close Workspace",
                {
                    let controller = self.clone();
                    move || controller.close_group(group_id)
                },
            );
            menu.append_section(None, &destructive);
        }

        let popover = make_context_popover(anchor, &menu, &actions);
        let controller = self.clone();
        popover.connect_closed(move |_| controller.focus_active_session());
        popover
    }
}

pub(super) fn prompt_rename(
    parent: &impl IsA<gtk::Widget>,
    heading: &str,
    current_name: &str,
    on_save: impl Fn(String) + 'static,
) {
    let dialog = adw::AlertDialog::new(Some(heading), None);
    let entry = gtk::Entry::new();
    entry.set_text(current_name);
    entry.set_activates_default(true);
    entry.select_region(0, -1);
    dialog.set_extra_child(Some(&entry));

    dialog.add_response("cancel", "Cancel");
    dialog.add_response("save", "Save");
    dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("save"));
    dialog.set_close_response("cancel");

    dialog.connect_response(None, move |_, response| {
        if response == "save" {
            let trimmed = entry.text().trim().to_string();
            if !trimmed.is_empty() {
                on_save(trimmed);
            }
        }
    });
    present_context_dialog(&dialog, parent);
}

fn prompt_icon_picker(
    parent: &impl IsA<gtk::Widget>,
    heading: &str,
    current_icon: &str,
    on_pick: impl Fn(&'static str) + 'static,
) {
    let dialog = adw::AlertDialog::new(Some(heading), Some("Choose an icon"));
    let initial = ICON_CHOICES
        .iter()
        .find(|(name, _)| *name == current_icon)
        .map(|(name, _)| *name)
        .unwrap_or(ICON_CHOICES[0].0);
    let selected = Rc::new(Cell::new(initial));
    let grid = gtk::Grid::new();
    grid.set_row_spacing(6);
    grid.set_column_spacing(6);
    grid.set_halign(gtk::Align::Center);

    let buttons: Rc<RefCell<Vec<(&'static str, gtk::ToggleButton)>>> =
        Rc::new(RefCell::new(Vec::new()));
    let syncing = Rc::new(Cell::new(false));

    for (idx, (icon_name, label)) in ICON_CHOICES.iter().enumerate() {
        let button = gtk::ToggleButton::new();
        button.set_icon_name(icon_name);
        button.set_tooltip_text(Some(label));
        button.add_css_class("flat");
        button.set_active(*icon_name == current_icon);
        buttons.borrow_mut().push((*icon_name, button.clone()));

        let col = (idx % 5) as i32;
        let row = (idx / 5) as i32;
        grid.attach(&button, col, row, 1, 1);

        let selected = selected.clone();
        let buttons = buttons.clone();
        let syncing = syncing.clone();
        button.connect_clicked(move |_| {
            if syncing.get() {
                return;
            }
            syncing.set(true);
            selected.set(*icon_name);
            for (name, btn) in buttons.borrow().iter() {
                btn.set_active(name == icon_name);
            }
            syncing.set(false);
        });
    }

    dialog.set_extra_child(Some(&grid));
    dialog.add_response("cancel", "Cancel");
    dialog.add_response("save", "Apply");
    dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("save"));
    dialog.set_close_response("cancel");

    dialog.connect_response(None, move |_, response| {
        if response == "save" {
            on_pick(selected.get());
        }
    });
    present_context_dialog(&dialog, parent);
}

fn present_context_dialog(dialog: &impl IsA<adw::Dialog>, parent: &impl IsA<gtk::Widget>) {
    // AdwDialog needs a rooted widget to attach its transient surface to. Use
    // the actual root window instead of the content Stack supplied by callers.
    if let Some(root) = parent.root() {
        dialog.present(Some(&root));
    } else {
        eprintln!("cannot present context dialog without a root window");
    }
}
