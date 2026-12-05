use super::*;

#[cfg(test)]
mod context_menu_tests {
    use super::*;
    use gtk::glib;

    #[test]
    fn flat_sidebar_uses_session_palette_independently_of_header_sync() {
        let palette = Rgb(20, 30, 40);
        let override_bg = Rgb(220, 210, 200);
        assert_eq!(
            chrome_backgrounds(palette, Some(override_bg), true, true),
            (override_bg, override_bg)
        );
        assert_eq!(
            chrome_backgrounds(palette, Some(override_bg), true, false),
            (override_bg, palette)
        );
        assert_eq!(
            chrome_backgrounds(palette, Some(override_bg), false, false),
            (palette, palette)
        );
        assert_eq!(
            chrome_backgrounds(palette, None, true, false),
            (palette, palette)
        );
    }

    fn test_controller() -> WorkspaceController {
        let ui = WorkspaceUi {
            tab_view: adw::TabView::new(),
            content_view_stack: gtk::Stack::new(),
            window_stack: gtk::Stack::new(),
            overview_sections: gtk::Box::new(gtk::Orientation::Vertical, 0),
            toast_overlay: adw::ToastOverlay::new(),
            content_title: adw::WindowTitle::new("", ""),
            expanded_groups_stack: gtk::Stack::new(),
            compact_groups_stack: gtk::Stack::new(),
            switcher_strip: gtk::Box::new(gtk::Orientation::Horizontal, 0),
            compact_switcher_strip: gtk::Box::new(gtk::Orientation::Horizontal, 0),
            css_provider: gtk::CssProvider::new(),
            update_css: |_, _, _, _| {},
            sync_header_bg: Rc::new(Cell::new(false)),
            sidebar_contrast: Cell::new(true),
            active_palette: Rc::new(RefCell::new("gnome".to_string())),
            terminal_theme: Rc::new(RefCell::new(TerminalTheme {
                fg: Rgb(208, 207, 204),
                bg: Rgb(30, 30, 30),
                swatches: find_palette("gnome").swatches,
                ansi_colors: find_palette("gnome").ansi_colors,
                font_desc: "Monospace 11".to_string(),
                zoom_percent: 100,
                line_spacing: 1.0,
                column_spacing: 1.0,
                cursor_shape: "block".to_string(),
                cursor_blinking: "system".to_string(),
                cursor_color: None,
                cursor_thickness: 2,
                wrap_on_resize: true,
                max_scrollback: 1000,
                scroll_past_end: false,
            })),
            default_cwd: Rc::new(RefCell::new("/tmp".to_string())),
            restore_on_startup: false,
            restore_scrollback: Rc::new(Cell::new(false)),
            on_session_activated: Rc::new(|| {}),
        };
        WorkspaceController {
            state: Rc::new(RefCell::new(WorkspaceState {
                next_group_id: 1,
                next_session_id: 1,
                active_group_id: 0,
                groups: Vec::new(),
                sessions: HashMap::new(),
            })),
            ui: Rc::new(ui),
            overview_css: gtk::CssProvider::new(),
            syncing: Rc::new(Cell::new(false)),
            save_scheduled: Rc::new(Cell::new(true)),
        }
    }

    #[test]
    #[ignore = "requires a graphical display"]
    fn terminal_session_menu_routes_palette_to_its_session() {
        gtk::init().expect("GTK initialization failed");
        adw::init().expect("libadwaita initialization failed");
        let controller = test_controller();
        let group =
            controller.create_group_raw("Workspace".into(), "folder-symbolic".into(), Rgb(0, 0, 0));
        let session = controller.create_session(group, false);
        let other = controller.create_session(group, false);
        let menu = gio::Menu::new();
        let actions = gio::SimpleActionGroup::new();
        controller.append_terminal_session_menu(&menu, &actions, session);

        fn labels(model: &gio::MenuModel, result: &mut Vec<String>) {
            for index in 0..model.n_items() {
                if let Some(value) = model.item_attribute_value(index, "label", None)
                    && let Some(label) = value.str()
                {
                    result.push(label.to_string());
                }
                for link in ["section", "submenu"] {
                    if let Some(child) = model.item_link(index, link) {
                        labels(&child, result);
                    }
                }
            }
        }
        let mut entries = Vec::new();
        labels(menu.upcast_ref(), &mut entries);
        for label in [
            "New Session",
            "Rename Session…",
            "Session Palette…",
            "Zoom",
            "Zoom In",
            "Zoom Out",
            "Reset Zoom",
            "Preferences",
        ] {
            assert!(
                entries.iter().any(|entry| entry == label),
                "missing {label}"
            );
        }
        assert!(actions.has_action("rename"));
        assert!(actions.has_action("session-palette"));

        let window = adw::Window::new();
        window.set_default_size(900, 750);
        window.set_content(Some(&controller.ui.window_stack));
        window.present();
        let context = glib::MainContext::default();
        while context.pending() {
            context.iteration(false);
        }

        fn find_widget(
            widget: &gtk::Widget,
            matches: &impl Fn(&gtk::Widget) -> bool,
        ) -> Option<gtk::Widget> {
            if matches(widget) {
                return Some(widget.clone());
            }
            let mut child = widget.first_child();
            while let Some(current) = child {
                if let Some(found) = find_widget(&current, matches) {
                    return Some(found);
                }
                child = current.next_sibling();
            }
            None
        }
        let open_picker = |popover: gtk::PopoverMenu| {
            popover.popup();
            let item = find_menu_item(popover.upcast_ref(), "Session Palette…")
                .expect("palette menu item missing");
            assert!(item.activate());
            while context.pending() {
                context.iteration(false);
            }
            window
                .visible_dialog()
                .expect("palette picker did not open")
        };
        let terminal_menu =
            || make_context_popover(controller.ui.window_stack.upcast_ref(), &menu, &actions);
        let dialog = open_picker(terminal_menu());
        let deadline = std::time::Instant::now() + Duration::from_millis(400);
        while std::time::Instant::now() < deadline {
            while context.pending() {
                context.iteration(false);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let cards: Vec<_> = PALETTES
            .iter()
            .map(|palette| {
                find_widget(dialog.upcast_ref(), &|widget| {
                    widget.has_css_class(&format!("palette-card-{}", palette.id))
                })
                .expect("palette card missing")
                .downcast::<gtk::ToggleButton>()
                .unwrap()
            })
            .collect();
        assert!(cards.iter().all(|card| !card.is_active()));
        assert!(cards.iter().all(|card| card.is_mapped()));
        let positions: Vec<_> = cards
            .iter()
            .map(|card| card.parent().unwrap().allocation())
            .collect();
        assert!(positions[0].x() < positions[1].x());
        assert!(positions[1].x() < positions[2].x());
        assert!(positions[3].y() > positions[0].y());

        assert!(dialog.close());
        while context.pending() {
            context.iteration(false);
        }
        assert_eq!(
            controller.state.borrow().sessions[&session].palette_override,
            None
        );
        let dialog = open_picker(terminal_menu());
        let latte = find_widget(dialog.upcast_ref(), &|widget| {
            widget.has_css_class("palette-card-catppuccin-latte")
        })
        .expect("Catppuccin Latte card missing")
        .downcast::<gtk::ToggleButton>()
        .unwrap();
        assert!(!latte.is_active());
        latte.emit_clicked();
        assert_eq!(
            controller.state.borrow().sessions[&session]
                .palette_override
                .as_deref(),
            Some("catppuccin-latte")
        );
        assert_eq!(
            controller.state.borrow().sessions[&other].palette_override,
            None
        );
        assert_eq!(&*controller.ui.active_palette.borrow(), "gnome");

        while context.pending() {
            context.iteration(false);
        }
        let session_menu =
            controller.build_session_menu(session, controller.ui.window_stack.upcast_ref());
        let dialog = open_picker(session_menu);
        let latte = find_widget(dialog.upcast_ref(), &|widget| {
            widget.has_css_class("palette-card-catppuccin-latte")
        })
        .unwrap()
        .downcast::<gtk::ToggleButton>()
        .unwrap();
        assert!(latte.is_active());
        let default = find_widget(dialog.upcast_ref(), &|widget| {
            widget
                .downcast_ref::<adw::ActionRow>()
                .is_some_and(|row| row.title() == "Use Default")
        })
        .expect("default palette row missing")
        .downcast::<adw::ActionRow>()
        .unwrap();
        assert_eq!(default.subtitle().as_deref(), Some("GNOME"));
        default.emit_by_name::<()>("activated", &[]);
        assert_eq!(
            controller.state.borrow().sessions[&session].palette_override,
            None
        );
        assert_eq!(&*controller.ui.active_palette.borrow(), "gnome");
        window.close();

        let anchor = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let session_menu = controller.build_session_menu(session, anchor.upcast_ref());
        let mut entries = Vec::new();
        labels(&session_menu.menu_model().unwrap(), &mut entries);
        for label in [
            "Pin to Workspace",
            "Rename Session…",
            "Change Icon…",
            "Session Palette…",
            "Close Session",
        ] {
            assert!(
                entries.iter().any(|entry| entry == label),
                "missing {label}"
            );
        }
        session_menu.unparent();
    }

    #[test]
    #[ignore = "requires a graphical display"]
    fn sidebar_drag_pins_session_in_its_workspace() {
        gtk::init().expect("GTK initialization failed");
        adw::init().expect("libadwaita initialization failed");
        let controller = test_controller();
        let first =
            controller.create_group_raw("First".into(), "folder-symbolic".into(), Rgb(0, 0, 0));
        let second =
            controller.create_group_raw("Second".into(), "folder-symbolic".into(), Rgb(0, 0, 0));
        let session_id = controller.create_session(first, false);
        let other_session_id = controller.create_session(first, false);
        let (compact_list, separator, first_button, other_button) = {
            let state = controller.state.borrow();
            let group = state.groups.iter().find(|group| group.id == first).unwrap();
            (
                group.compact_list.clone(),
                group.compact_pinned_separator.clone(),
                state.sessions[&session_id].compact_button.clone(),
                state.sessions[&other_session_id].compact_button.clone(),
            )
        };
        assert!(!separator.get_visible());
        let (row, tile, list, area, empty, flow, other_area) = {
            let mut state = controller.state.borrow_mut();
            state.active_group_id = first;
            let group = state
                .groups
                .iter_mut()
                .find(|group| group.id == first)
                .unwrap();
            group.active_session_id = Some(session_id);
            let list = group.expanded_list.clone();
            let empty = group.pinned_empty.clone();
            let flow = group.pinned_flow.clone();
            let area = empty.parent().unwrap();
            let other_area = state
                .groups
                .iter()
                .find(|group| group.id == second)
                .unwrap()
                .pinned_empty
                .parent()
                .unwrap();
            let session = state.sessions.get(&session_id).unwrap();
            (
                session.expanded_row.clone(),
                session.pinned_tile.clone(),
                list,
                area,
                empty,
                flow,
                other_area,
            )
        };
        assert!(empty.get_visible());
        assert!(!flow.get_visible());
        controller.syncing.set(true);
        list.select_row(Some(&row));
        controller.syncing.set(false);

        let controllers = row.observe_controllers();
        let drag = (0..controllers.n_items())
            .filter_map(|index| controllers.item(index))
            .find_map(|controller| controller.downcast::<gtk::DragSource>().ok())
            .expect("session drag source missing");
        let content = drag
            .emit_by_name::<Option<gtk::gdk::ContentProvider>>("prepare", &[&0.0_f64, &0.0_f64])
            .expect("drag content missing");
        let value = content
            .value(u64::static_type())
            .expect("session id missing");
        assert_eq!(value.get::<u64>().unwrap(), session_id as u64);

        let controllers = area.observe_controllers();
        let drop = (0..controllers.n_items())
            .filter_map(|index| controllers.item(index))
            .find_map(|controller| controller.downcast::<gtk::DropTarget>().ok())
            .expect("pin drop target missing");
        let drop_value = glib::value::BoxedValue(value);
        let other_drop = (0..other_area.observe_controllers().n_items())
            .filter_map(|index| other_area.observe_controllers().item(index))
            .find_map(|controller| controller.downcast::<gtk::DropTarget>().ok())
            .expect("other workspace drop target missing");
        assert!(!other_drop.emit_by_name::<bool>("drop", &[&drop_value, &0.0_f64, &0.0_f64]));
        let invalid = glib::value::BoxedValue(u64::MAX.to_value());
        assert!(!drop.emit_by_name::<bool>("drop", &[&invalid, &0.0_f64, &0.0_f64]));
        assert!(!controller.state.borrow().sessions[&session_id].pinned);
        assert!(drop.emit_by_name::<bool>("drop", &[&drop_value, &0.0_f64, &0.0_f64]));
        assert!(controller.state.borrow().sessions[&session_id].pinned);
        assert!(tile.get_visible() && tile.is_active());
        assert!(separator.get_visible());
        assert_eq!(
            compact_list.first_child().as_ref(),
            Some(first_button.upcast_ref())
        );
        assert_eq!(
            first_button.next_sibling().as_ref(),
            Some(separator.upcast_ref())
        );
        assert_eq!(
            separator.next_sibling().as_ref(),
            Some(other_button.upcast_ref())
        );
        assert!(!row.get_visible());
        assert!(!empty.get_visible() && flow.get_visible());
        assert!(list.selected_row().is_none());
        assert!(drop.emit_by_name::<bool>("drop", &[&drop_value, &0.0_f64, &0.0_f64]));
        assert!(controller.state.borrow().sessions[&session_id].pinned);
        controller.toggle_pin_session(other_session_id);
        assert_eq!(
            first_button.next_sibling().as_ref(),
            Some(other_button.upcast_ref())
        );
        assert_eq!(
            other_button.next_sibling().as_ref(),
            Some(separator.upcast_ref())
        );
        controller.toggle_pin_session(other_session_id);
        controller.toggle_pin_session(session_id);
        assert!(row.get_visible() && !tile.get_visible());
        assert!(!separator.get_visible());
        assert_eq!(
            separator.next_sibling().as_ref(),
            Some(first_button.upcast_ref())
        );
        assert_eq!(
            first_button.next_sibling().as_ref(),
            Some(other_button.upcast_ref())
        );
        assert_eq!(list.selected_row().as_ref(), Some(row.upcast_ref()));
        assert!(empty.get_visible() && !flow.get_visible());

        for group_id in [first, second] {
            let list = controller
                .state
                .borrow()
                .groups
                .iter()
                .find(|group| group.id == group_id)
                .unwrap()
                .expanded_list
                .clone();
            let container = list.parent().expect("session list container");
            let button = list
                .next_sibling()
                .expect("new session button follows list")
                .downcast::<gtk::Button>()
                .expect("new session button");
            assert!(button.next_sibling().is_none());
            assert_eq!(button.action_name().as_deref(), Some("win.new-session"));
            let content = button.child().unwrap().downcast::<gtk::Box>().unwrap();
            let icon = content
                .first_child()
                .unwrap()
                .downcast::<gtk::Image>()
                .unwrap();
            let label = icon
                .next_sibling()
                .unwrap()
                .downcast::<gtk::Label>()
                .unwrap();
            assert_eq!(icon.icon_name().as_deref(), Some("tab-new-symbolic"));
            assert_eq!(label.text().as_str(), "New Session");
            let actions = gio::SimpleActionGroup::new();
            let action = gio::SimpleAction::new("new-session", None);
            let activated = Rc::new(Cell::new(false));
            let flag = activated.clone();
            action.connect_activate(move |_, _| flag.set(true));
            actions.add_action(&action);
            container.insert_action_group("win", Some(&actions));
            button.emit_clicked();
            assert!(activated.get());
        }
    }

    #[test]
    #[ignore = "requires a graphical display"]
    fn pinned_session_buttons_are_large_and_wrap() {
        gtk::init().expect("GTK initialization failed");
        adw::init().expect("libadwaita initialization failed");
        let provider = crate::app::install_session_css();
        let flow = pinned_session_flow();
        flow.set_visible(true);
        let mut buttons = Vec::new();
        for index in 0..8 {
            let (button, icon) =
                pinned_session_button(&format!("Session {index}"), "/tmp", "folder-symbolic");
            assert_eq!(button.child().as_ref(), Some(icon.upcast_ref()));
            assert_eq!(icon.icon_name().as_deref(), Some("folder-symbolic"));
            assert_eq!(icon.pixel_size(), SIDEBAR_PINNED_ICON_SIZE);
            insert_pinned_session(&flow, &button);
            buttons.push(button);
        }
        buttons[1].set_visible(false);
        set_pinned_session_description(&buttons[0], "Renamed", "/new");
        assert_eq!(buttons[0].tooltip_text().as_deref(), Some("Renamed — /new"));
        buttons[0].set_active(true);
        assert!(buttons[0].is_active());

        let container = gtk::Box::new(gtk::Orientation::Vertical, 0);
        container.append(&flow);
        let window = gtk::Window::new();
        window.set_default_size(220, 400);
        window.set_child(Some(&container));
        window.present();
        let context = glib::MainContext::default();
        let until = std::time::Instant::now() + std::time::Duration::from_millis(150);
        while std::time::Instant::now() < until {
            while context.pending() {
                context.iteration(false);
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let first = buttons[0].parent().unwrap();
        let next = buttons[2].parent().unwrap();
        let last = buttons[7].parent().unwrap();
        assert_eq!(buttons[0].allocation().width(), SIDEBAR_PINNED_TILE_SIZE);
        assert_eq!(buttons[0].allocation().height(), SIDEBAR_PINNED_TILE_SIZE);
        let icon = buttons[0].child().and_downcast::<gtk::Image>().unwrap();
        assert_eq!(icon.allocation().width(), SIDEBAR_PINNED_ICON_SIZE);
        assert_eq!(icon.allocation().height(), SIDEBAR_PINNED_ICON_SIZE);
        icon.set_icon_name(Some("utilities-terminal-symbolic"));
        assert_eq!(icon.pixel_size(), SIDEBAR_PINNED_ICON_SIZE);
        assert_eq!(next.allocation().y(), first.allocation().y());
        assert_eq!(
            next.allocation().x() - first.allocation().x(),
            first.allocation().width() + SIDEBAR_PINNED_TILE_GAP as i32
        );
        assert!(last.allocation().y() > first.allocation().y());
        let destination = pinned_session_flow();
        flow.remove(&buttons[1]);
        insert_pinned_session(&destination, &buttons[1]);
        assert!(!buttons[1].parent().unwrap().get_visible());
        buttons[1].set_visible(true);
        assert!(buttons[1].parent().unwrap().get_visible());
        buttons[1].set_visible(false);
        assert!(!buttons[1].parent().unwrap().get_visible());
        window.close();
        gtk::style_context_remove_provider_for_display(
            &gtk::gdk::Display::default().expect("GTK display unavailable"),
            &provider,
        );
    }

    #[test]
    #[ignore = "requires a graphical display"]
    fn overview_tiles_have_consistent_widths_and_wrap() {
        gtk::init().expect("GTK initialization failed");
        adw::init().expect("libadwaita initialization failed");

        let mut previous_width = None;
        for (window_width, expected_columns) in [(360, 1), (600, 2), (800, 3), (1000, 4)] {
            let sections = gtk::Box::new(gtk::Orientation::Vertical, 0);
            let mut flows = Vec::new();
            for count in [2, 7] {
                let tiles = overview_session_tiles();
                for index in 0..count {
                    if index == count - 1 {
                        let new_tile = gtk::Button::with_label("New Session");
                        size_overview_tile(&new_tile);
                        insert_overview_tile(&tiles, &new_tile);
                        continue;
                    }
                    let tile = gtk::Box::new(gtk::Orientation::Vertical, 0);
                    tile.add_css_class("card");
                    size_overview_tile(&tile);
                    let title = if index == 0 {
                        "A very long session title that should not change preview sizes"
                    } else {
                        "Terminal"
                    };
                    let row = adw::ActionRow::builder().title(title).build();
                    row.set_title_lines(1);
                    row.add_prefix(&gtk::Image::from_icon_name("utilities-terminal-symbolic"));
                    row.add_suffix(&gtk::MenuButton::new());
                    row.add_suffix(&gtk::Button::from_icon_name("window-close-symbolic"));
                    tile.append(&row);
                    let preview_text = if count == 2 {
                        "A short preview"
                    } else {
                        "A very long terminal line that should not change preview sizes\nline 2\nline 3\nline 4\nline 5\nline 6\nline 7"
                    };
                    let label = gtk::Label::new(Some(preview_text));
                    label.add_css_class("monospace");
                    label.add_css_class("workspace-session-preview");
                    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
                    label.set_max_width_chars(24);
                    label.set_lines(7);
                    label.set_margin_start(WORKSPACE_OVERVIEW_PREVIEW_MARGIN_HORIZONTAL);
                    label.set_margin_end(WORKSPACE_OVERVIEW_PREVIEW_MARGIN_HORIZONTAL);
                    label.set_margin_top(WORKSPACE_OVERVIEW_PREVIEW_MARGIN_TOP);
                    label.set_margin_bottom(WORKSPACE_OVERVIEW_PREVIEW_MARGIN_BOTTOM);
                    tile.append(&overview_preview_button(&label, title, true, || {}));
                    insert_overview_tile(&tiles, &tile);
                }
                sections.append(&tiles);
                flows.push(tiles);
            }
            let window = gtk::Window::new();
            window.set_default_size(window_width, 1000);
            window.set_child(Some(&sections));
            window.present();
            while glib::MainContext::default().pending() {
                glib::MainContext::default().iteration(false);
            }

            let first = flows[0].child_at_index(0).expect("first tile missing");
            let other = flows[1].child_at_index(0).expect("other tile missing");
            assert_eq!(first.width(), other.width(), "width {window_width}");
            assert_eq!(first.height(), other.height(), "width {window_width}");
            let card = first
                .child()
                .and_downcast::<adw::Clamp>()
                .unwrap()
                .child()
                .unwrap();
            let new_card = flows[0]
                .child_at_index(1)
                .unwrap()
                .child()
                .and_downcast::<adw::Clamp>()
                .unwrap()
                .child()
                .unwrap();
            assert_eq!(
                card.allocation().width(),
                WORKSPACE_OVERVIEW_SESSION_CARD_WIDTH
            );
            assert_eq!(card.allocation().width(), new_card.allocation().width());
            assert_eq!(card.allocation().height(), new_card.allocation().height());
            let long_card = other
                .child()
                .and_downcast::<adw::Clamp>()
                .unwrap()
                .child()
                .unwrap();
            let preview = long_card
                .last_child()
                .and_downcast::<gtk::Button>()
                .unwrap()
                .child()
                .and_downcast::<gtk::ScrolledWindow>()
                .unwrap();
            let adjustment = preview.vadjustment();
            assert!(adjustment.upper() > adjustment.page_size());
            assert_eq!(
                adjustment.value(),
                adjustment.upper() - adjustment.page_size()
            );
            if let Some(width) = previous_width {
                assert_eq!(first.width(), width, "width {window_width}");
            }
            previous_width = Some(first.width());
            let first_row_y = other.allocation().y();
            let columns = (0..7)
                .take_while(|&index| {
                    flows[1].child_at_index(index).unwrap().allocation().y() == first_row_y
                })
                .count();
            assert_eq!(columns, expected_columns, "width {window_width}");
            window.close();
        }
    }

    #[test]
    #[ignore = "requires a graphical display"]
    fn overview_preview_opens_started_and_unstarted_sessions() {
        gtk::init().expect("GTK initialization failed");
        let opened = Rc::new(Cell::new(0));
        for started in [false, true] {
            let label = gtk::Label::new(Some("/tmp"));
            let button = overview_preview_button(&label, "My session", started, {
                let opened = opened.clone();
                move || opened.set(opened.get() + 1)
            });
            assert!(button.is_focusable());
            assert!(button.hexpands());
            assert!(button.vexpands());
            let preview = button
                .child()
                .and_downcast::<gtk::ScrolledWindow>()
                .expect("preview viewport missing");
            assert!(!preview.can_target());
            let expected = if started {
                "Open session: My session"
            } else {
                "Start and open session: My session"
            };
            assert_eq!(button.tooltip_text().as_deref(), Some(expected));
            let window = gtk::Window::new();
            window.set_default_size(360, 160);
            window.set_child(Some(&button));
            window.present();
            while glib::MainContext::default().pending() {
                glib::MainContext::default().iteration(false);
            }
            assert!(button.width() > 200 && button.height() > 100);
            let picked = button
                .pick(
                    (button.width() - 10) as f64,
                    (button.height() - 10) as f64,
                    gtk::PickFlags::DEFAULT,
                )
                .expect("blank preview area is not interactive");
            assert!(
                picked == button.clone().upcast::<gtk::Widget>() || picked.is_ancestor(&button)
            );
            button.emit_clicked();
            window.close();
        }
        assert_eq!(opened.get(), 2);
    }

    #[test]
    #[ignore = "requires a graphical display"]
    fn drag_preview_shows_session_icon_and_title() {
        gtk::init().expect("GTK initialization failed");
        let preview = session_drag_preview("Build server", "network-server-symbolic");
        assert!(preview.has_css_class("workspace-session-drag-preview"));
        let image = preview
            .first_child()
            .and_downcast::<gtk::Image>()
            .expect("drag icon missing");
        assert_eq!(
            image.icon_name().as_deref(),
            Some("network-server-symbolic")
        );
        let label = image
            .next_sibling()
            .and_downcast::<gtk::Label>()
            .expect("drag title missing");
        assert_eq!(label.text().as_str(), "Build server");
        assert_eq!(label.max_width_chars(), 24);
        assert_eq!(label.ellipsize(), gtk::pango::EllipsizeMode::End);
    }

    fn find_menu_item(widget: &gtk::Widget, label: &str) -> Option<gtk::Widget> {
        let mut child = widget.first_child();
        while let Some(current) = child {
            if let Some(text) = current.downcast_ref::<gtk::Label>()
                && text.text() == label
            {
                return current.parent();
            }
            if let Some(found) = find_menu_item(&current, label) {
                return Some(found);
            }
            child = current.next_sibling();
        }
        None
    }

    #[test]
    #[ignore = "requires a graphical display"]
    fn context_menu_activates_actions_and_submenus() {
        gtk::init().expect("GTK initialization failed");
        let window = gtk::Window::new();
        let anchor = gtk::Button::new();
        window.set_child(Some(&anchor));
        window.present();
        while glib::MainContext::default().pending() {
            glib::MainContext::default().iteration(false);
        }

        let menu = gio::Menu::new();
        let actions = gio::SimpleActionGroup::new();
        let activated = Rc::new(RefCell::new(Vec::new()));
        append_context_action(&menu, &actions, "test", "Test Action", {
            let activated = activated.clone();
            move || activated.borrow_mut().push("test")
        });
        let submenu = gio::Menu::new();
        append_context_action(&submenu, &actions, "nested", "Nested Action", {
            let activated = activated.clone();
            move || activated.borrow_mut().push("nested")
        });
        menu.append_submenu(Some("Submenu"), &submenu);
        append_context_action(&menu, &actions, "remove", "Remove Anchor", {
            let window = window.clone();
            let activated = activated.clone();
            move || {
                activated.borrow_mut().push("remove");
                window.set_child(None::<&gtk::Widget>);
            }
        });

        let popover = make_context_popover(anchor.upcast_ref(), &menu, &actions);
        popover.popup();
        let item = find_menu_item(popover.upcast_ref(), "Test Action")
            .expect("context menu item not found");
        assert!(item.is_sensitive(), "menu item is disabled");
        assert!(item.activate(), "menu item could not be activated");
        while glib::MainContext::default().pending() {
            glib::MainContext::default().iteration(false);
        }
        assert_eq!(&*activated.borrow(), &["test"]);
        assert!(popover.parent().is_none(), "closed popover was not removed");

        let popover = make_context_popover(anchor.upcast_ref(), &menu, &actions);
        popover.popup();
        let submenu_item =
            find_menu_item(popover.upcast_ref(), "Submenu").expect("submenu entry not found");
        assert!(submenu_item.activate(), "submenu could not be opened");
        let nested =
            find_menu_item(popover.upcast_ref(), "Nested Action").expect("nested action not found");
        assert!(nested.is_sensitive(), "nested action is disabled");
        assert!(nested.activate(), "nested action could not be activated");
        while glib::MainContext::default().pending() {
            glib::MainContext::default().iteration(false);
        }
        assert_eq!(&*activated.borrow(), &["test", "nested"]);
        assert!(popover.parent().is_none(), "closed popover was not removed");

        let popover = make_context_popover(anchor.upcast_ref(), &menu, &actions);
        popover.popup();
        let remove =
            find_menu_item(popover.upcast_ref(), "Remove Anchor").expect("remove action not found");
        assert!(remove.activate(), "remove action could not be activated");
        while glib::MainContext::default().pending() {
            glib::MainContext::default().iteration(false);
        }
        assert_eq!(&*activated.borrow(), &["test", "nested", "remove"]);
        assert!(popover.parent().is_none(), "closed popover was not removed");
        window.close();
    }
}
