use super::theme::map_terminal_event;
use super::*;

#[cfg(test)]
mod preview_tests {
    use super::*;

    #[test]
    #[ignore = "requires a graphical display"]
    fn terminal_context_menu_selects_text_and_routes_window_actions() {
        gtk::init().expect("GTK initialization failed");
        adw::init().expect("libadwaita initialization failed");
        let activated = Rc::new(Cell::new(false));
        let window_actions = gtk::gio::SimpleActionGroup::new();
        let new_session = gtk::gio::SimpleAction::new("new-session", None);
        {
            let activated = activated.clone();
            new_session.connect_activate(move |_, _| activated.set(true));
        }
        window_actions.add_action(&new_session);
        let pane = TerminalSessionPane::new(
            "/tmp",
            Rc::new(RefCell::new(theme())),
            |_| {},
            |menu, _| {
                let section = gtk::gio::Menu::new();
                section.append(Some("New Session"), Some("win.new-session"));
                menu.append_section(None, &section);
                let palettes = gtk::gio::Menu::new();
                for label in [
                    "Default", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight",
                    "Nine", "Ten", "Eleven",
                ] {
                    palettes.append(Some(label), Some("win.new-session"));
                }
                menu.append_submenu(Some("Long Submenu"), &palettes);
                let zoom = gtk::gio::Menu::new();
                for label in ["Zoom In", "Zoom Out", "Reset Zoom"] {
                    zoom.append(Some(label), Some("win.new-session"));
                }
                menu.append_submenu(Some("Zoom"), &zoom);
            },
        );
        {
            let mut grid = pane.grid.lock().unwrap();
            let mut parser = crate::terminal::VtParser::new();
            parser.feed("terminal 👍🏽".as_bytes(), &mut grid, &mut Vec::new());
        }
        let window = gtk::Window::new();
        window.set_default_size(800, 600);
        window.insert_action_group("win", Some(&window_actions));
        window.set_child(Some(pane.widget()));
        window.present();
        let context = glib::MainContext::default();
        let deadline = Instant::now() + Duration::from_secs(3);
        while pane.area.height() < 400 && Instant::now() < deadline {
            while context.pending() {
                context.iteration(false);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(pane.area.height() >= 400);

        fn item(widget: &gtk::Widget, label: &str) -> Option<gtk::Widget> {
            let mut child = widget.first_child();
            while let Some(current) = child {
                if current
                    .downcast_ref::<gtk::Label>()
                    .is_some_and(|text| text.text() == label)
                {
                    return current.parent();
                }
                if let Some(found) = item(&current, label) {
                    return Some(found);
                }
                child = current.next_sibling();
            }
            None
        }
        let controllers = pane.area.observe_controllers();
        let gesture = (0..controllers.n_items())
            .filter_map(|index| controllers.item(index))
            .filter_map(|controller| controller.downcast::<gtk::GestureClick>().ok())
            .find(|gesture| gesture.button() == 3)
            .expect("terminal context gesture missing");
        let open = |x: f64, y: f64| {
            gesture.emit_by_name::<()>("pressed", &[&1_i32, &x, &y]);
            let host = pane.area.parent().expect("terminal context menu host");
            let mut child = host.first_child();
            while let Some(current) = child {
                if let Some(popover) = current.downcast_ref::<gtk::PopoverMenu>() {
                    return popover.clone();
                }
                child = current.next_sibling();
            }
            panic!("terminal context menu did not open")
        };
        let wait_for_layout = || {
            let until = Instant::now() + Duration::from_millis(500);
            while Instant::now() < until {
                while context.pending() {
                    context.iteration(false);
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        let assert_fits = |popover: &gtk::PopoverMenu| {
            assert!(
                popover.height() >= popover.preferred_size().1.height(),
                "terminal menu is shorter than its content"
            );
        };
        let popover = open(100.0, 150.0);
        wait_for_layout();
        assert_fits(&popover);
        assert!(!item(popover.upcast_ref(), "Copy").unwrap().is_sensitive());
        assert!(item(popover.upcast_ref(), "Paste").unwrap().is_sensitive());
        assert!(item(popover.upcast_ref(), "Select All").unwrap().activate());
        while context.pending() {
            context.iteration(false);
        }
        assert!(
            pane.grid
                .lock()
                .unwrap()
                .selected_text()
                .unwrap()
                .starts_with("terminal 👍🏽")
        );
        let popover = open(100.0, 150.0);
        assert!(item(popover.upcast_ref(), "Copy").unwrap().is_sensitive());
        assert!(
            item(popover.upcast_ref(), "Long Submenu")
                .unwrap()
                .activate()
        );
        wait_for_layout();
        assert!(item(popover.upcast_ref(), "Eleven").unwrap().is_visible());
        assert_fits(&popover);
        popover.popdown();
        while context.pending() {
            context.iteration(false);
        }
        let popover = open(
            f64::from(pane.area.width() - 1),
            f64::from(pane.area.height() - 1),
        );
        wait_for_layout();
        assert_fits(&popover);
        assert!(item(popover.upcast_ref(), "Zoom").unwrap().activate());
        wait_for_layout();
        assert!(
            item(popover.upcast_ref(), "Reset Zoom")
                .unwrap()
                .is_visible()
        );
        assert_fits(&popover);
        popover.popdown();
        while context.pending() {
            context.iteration(false);
        }
        let popover = open(100.0, 150.0);
        assert!(
            item(popover.upcast_ref(), "New Session")
                .unwrap()
                .activate()
        );
        while context.pending() {
            context.iteration(false);
        }
        assert!(activated.get());
        window.close();
    }

    #[test]
    fn cursor_blink_respects_modes_and_system_settings() {
        assert!(cursor_should_blink("system", true, true, 10, true));
        assert!(!cursor_should_blink("system", false, true, 10, true));
        assert!(cursor_should_blink("on", false, true, 10, true));
        assert!(!cursor_should_blink("off", true, true, 10, true));
        assert!(!cursor_should_blink("on", true, false, 10, true));
        assert!(!cursor_should_blink("on", true, true, 0, true));
        assert!(!cursor_should_blink("on", true, true, 10, false));

        let half_cycle = Duration::from_millis(600);
        assert!(cursor_blink_visible(Duration::ZERO, half_cycle));
        assert!(cursor_blink_visible(Duration::from_millis(599), half_cycle));
        assert!(!cursor_blink_visible(
            Duration::from_millis(600),
            half_cycle
        ));
        assert!(cursor_blink_visible(
            Duration::from_millis(1200),
            half_cycle
        ));
    }

    #[test]
    fn cursor_shapes_apply_thickness_within_the_cell() {
        let block = cursor_rect("block", 3, 10.0, 20.0, 8.0, 16.0);
        assert_eq!(
            (block.x(), block.y(), block.width(), block.height()),
            (10.0, 20.0, 8.0, 16.0)
        );
        let beam = cursor_rect("beam", 3, 10.0, 20.0, 8.0, 16.0);
        assert_eq!(
            (beam.x(), beam.y(), beam.width(), beam.height()),
            (10.0, 20.0, 3.0, 16.0)
        );
        let underline = cursor_rect("underline", 3, 10.0, 20.0, 8.0, 16.0);
        assert_eq!(
            (
                underline.x(),
                underline.y(),
                underline.width(),
                underline.height()
            ),
            (10.0, 33.0, 8.0, 3.0)
        );
        assert_eq!(cursor_rect("beam", 50, 0.0, 0.0, 4.0, 10.0).width(), 4.0);
        assert_eq!(
            cursor_rect("underline", 0, 0.0, 0.0, 8.0, 10.0).height(),
            1.0
        );
    }

    #[test]
    fn cursor_preferences_are_backward_compatible_and_persisted() {
        let defaults: crate::persistence::AppConfig =
            toml::from_str("cursor_shape = 'beam'\n").expect("legacy config");
        assert_eq!(defaults.cursor_blinking, "system");
        assert_eq!(defaults.cursor_thickness, 2);
        assert_eq!(defaults.cursor_color, None);
        let mut config = defaults;
        config.cursor_blinking = "on".to_string();
        config.cursor_thickness = 4;
        config.cursor_color = Some([12, 34, 56]);
        let encoded = toml::to_string(&config).expect("serialize config");
        let restored: crate::persistence::AppConfig =
            toml::from_str(&encoded).expect("deserialize config");
        assert_eq!(restored.cursor_blinking, "on");
        assert_eq!(restored.cursor_thickness, 4);
        assert_eq!(restored.cursor_color, Some([12, 34, 56]));
    }

    #[test]
    #[ignore = "requires a graphical display"]
    fn cursor_blink_updates_and_stops_with_focus_and_preferences() {
        gtk::init().expect("GTK initialization failed");
        let settings = gtk::Settings::default().expect("GTK settings unavailable");
        let old_blink = settings.is_gtk_cursor_blink();
        let old_time = settings.gtk_cursor_blink_time();
        let old_timeout = settings.gtk_cursor_blink_timeout();
        let old_animations = settings.is_gtk_enable_animations();
        settings.set_gtk_cursor_blink(true);
        settings.set_gtk_cursor_blink_time(400);
        settings.set_gtk_cursor_blink_timeout(1);
        settings.set_gtk_enable_animations(true);

        let theme = Rc::new(RefCell::new(theme()));
        let pane = TerminalSessionPane::new("/tmp", theme.clone(), |_| {}, |_, _| {});
        let button = gtk::Button::with_label("Other focus");
        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        content.append(&pane.root);
        content.append(&button);
        let window = gtk::Window::new();
        window.set_child(Some(&content));
        window.present();
        let context = gtk::glib::MainContext::default();
        let wait = |duration| {
            let until = Instant::now() + duration;
            while Instant::now() < until {
                while context.pending() {
                    context.iteration(false);
                }
                std::thread::sleep(Duration::from_millis(2));
            }
        };
        wait(Duration::from_millis(250));
        pane.focus();
        wait(Duration::from_millis(50));
        assert!(window.is_active() && pane.area.has_focus());
        pane.area.reset_cursor_blink();
        assert!(pane.area.imp().cursor_blink_visible.get());
        wait(Duration::from_millis(250));
        assert!(!pane.area.imp().cursor_blink_visible.get());
        pane.area.reset_cursor_blink();
        assert!(pane.area.imp().cursor_blink_visible.get());
        wait(Duration::from_millis(1100));
        assert!(pane.area.imp().cursor_blink_visible.get());
        assert!(pane.area.imp().cursor_blink_source.borrow().is_none());
        theme.borrow_mut().cursor_blinking = "off".to_string();
        pane.area.reset_cursor_blink();
        assert!(pane.area.imp().cursor_blink_source.borrow().is_none());
        theme.borrow_mut().cursor_blinking = "on".to_string();
        pane.area.reset_cursor_blink();
        assert!(pane.area.imp().cursor_blink_source.borrow().is_some());
        button.grab_focus();
        wait(Duration::from_millis(50));
        assert!(pane.area.imp().cursor_blink_visible.get());
        assert!(pane.area.imp().cursor_blink_source.borrow().is_none());

        window.close();
        settings.set_gtk_cursor_blink(old_blink);
        settings.set_gtk_cursor_blink_time(old_time);
        settings.set_gtk_cursor_blink_timeout(old_timeout);
        settings.set_gtk_enable_animations(old_animations);
    }

    #[test]
    fn terminal_bell_rings_and_osc_terminator_does_not() {
        let mut grid = TerminalGrid::new(20, 4);
        let mut parser = crate::terminal::VtParser::new();
        let mut events = Vec::new();
        parser.feed(b"\x07\x1b]2;title\x07\x07", &mut grid, &mut events);

        let bells = Cell::new(0);
        let mapped: Vec<_> = events
            .into_iter()
            .map(|event| map_terminal_event(event, || bells.set(bells.get() + 1)))
            .collect();
        assert_eq!(bells.get(), 2);
        assert!(matches!(&mapped[..], [
            SessionEvent::Activity(first),
            SessionEvent::TitleChanged(title),
            SessionEvent::Activity(second),
        ] if first == "Bell" && title == "title" && second == "Bell"));
    }

    #[test]
    #[ignore = "requires a graphical display"]
    fn terminal_bell_uses_desktop_system_alert() {
        gtk::init().expect("GTK initialization failed");
        let window = gtk::Window::new();
        let area = TerminalCanvas::new();
        window.set_child(Some(&area));
        window.present();
        let context = gtk::glib::MainContext::default();
        let until = std::time::Instant::now() + Duration::from_millis(150);
        while std::time::Instant::now() < until {
            while context.pending() {
                context.iteration(false);
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(area.native().is_some());
        let mut parser = crate::terminal::VtParser::new();
        let mut grid = TerminalGrid::new(20, 4);
        let mut events = Vec::new();
        parser.feed(b"\x07", &mut grid, &mut events);
        assert_eq!(events.len(), 1);
        let event = map_terminal_event(events.remove(0), || area.error_bell());
        assert!(matches!(event, SessionEvent::Activity(activity) if activity == "Bell"));
        gtk::gdk::Display::default()
            .expect("display unavailable")
            .flush();
        window.close();
    }

    fn theme() -> TerminalTheme {
        TerminalTheme {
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
        }
    }

    #[test]
    fn preview_markup_preserves_terminal_styles_and_escapes_text() {
        let row = vec![
            TerminalCell {
                ch: '<',
                fg: TermColor::Indexed(1),
                bold: true,
                ..TerminalCell::default()
            },
            TerminalCell {
                ch: '&',
                fg: TermColor::TrueColor(Rgb(1, 2, 3)),
                bg: TermColor::TrueColor(Rgb(4, 5, 6)),
                inverse: true,
                italic: true,
                underline: true,
                ..TerminalCell::default()
            },
            TerminalCell {
                ch: '👍',
                suffix: "🏽".to_string(),
                kind: crate::terminal::CellKind::WideLead,
                ..TerminalCell::default()
            },
            TerminalCell {
                ch: '\0',
                kind: crate::terminal::CellKind::WideTrail,
                ..TerminalCell::default()
            },
        ];
        let markup = preview_markup(&[&row], &theme());
        assert!(markup.contains("foreground=\"#c01c28\""));
        assert!(markup.contains("weight=\"bold\""));
        assert!(markup.contains("foreground=\"#040506\" background=\"#010203\""));
        assert!(markup.contains("style=\"italic\" underline=\"single\""));
        assert!(markup.contains("&lt;"));
        assert!(markup.contains("&amp;"));
        assert!(markup.contains("👍🏽"));
        assert!(gtk::pango::parse_markup(&markup, '\0').is_ok());
    }

    #[test]
    fn preview_theme_uses_session_palette() {
        let theme = theme();
        let selected = theme.with_palette_override(Some("dracula"));
        assert_eq!(selected.bg, find_palette("dracula").bg);
        assert_eq!(selected.fg, find_palette("dracula").fg);
        assert_eq!(theme.with_palette_override(None).bg, theme.bg);
    }

    #[test]
    fn light_palettes_use_their_ansi_colors() {
        let base = theme();
        for (id, background, normal_red, bright_red, bright_white) in [
            (
                "catppuccin-latte",
                Rgb(239, 241, 245),
                Rgb(210, 15, 57),
                Rgb(222, 41, 62),
                Rgb(188, 192, 204),
            ),
            (
                "gruvbox-light",
                Rgb(251, 241, 199),
                Rgb(204, 36, 29),
                Rgb(157, 0, 6),
                Rgb(60, 56, 54),
            ),
            (
                "tokyo-night-day",
                Rgb(225, 226, 231),
                Rgb(245, 42, 101),
                Rgb(255, 71, 116),
                Rgb(55, 96, 191),
            ),
        ] {
            let selected = base.with_palette_override(Some(id));
            assert_eq!(selected.resolve_color(TermColor::DefaultBg), background);
            assert_eq!(selected.resolve_color(TermColor::Indexed(1)), normal_red);
            assert_eq!(selected.resolve_color(TermColor::Indexed(9)), bright_red);
            assert_eq!(selected.resolve_color(TermColor::Indexed(15)), bright_white);
            assert_eq!(
                selected.resolve_color(TermColor::Indexed(200)),
                base.resolve_color(TermColor::Indexed(200))
            );
            let restored = selected.with_palette_override(Some("gnome"));
            assert_eq!(
                restored.resolve_color(TermColor::Indexed(15)),
                Rgb(255, 255, 255)
            );
        }
    }

    #[test]
    #[ignore = "requires a graphical display"]
    fn terminal_palettes_do_not_follow_widget_appearance() {
        gtk::init().expect("GTK initialization failed");
        adw::init().expect("libadwaita initialization failed");
        let manager = adw::StyleManager::default();
        let previous = manager.color_scheme();
        let base = theme().with_palette_override(Some("solarized"));
        let pane = TerminalSessionPane::new("/tmp", Rc::new(RefCell::new(base)), |_| {}, |_, _| {});

        for (scheme, is_dark) in [
            (adw::ColorScheme::ForceLight, false),
            (adw::ColorScheme::ForceDark, true),
        ] {
            manager.set_color_scheme(scheme);
            assert_eq!(manager.is_dark(), is_dark);
            pane.set_palette_override(None);
            let solarized = pane.preview_theme();
            assert_eq!(solarized.bg, Rgb(0, 43, 54));
            assert_eq!(solarized.fg, Rgb(131, 148, 150));
            pane.set_palette_override(Some("solarized-light".to_string()));
            let solarized_light = pane.preview_theme();
            assert_eq!(solarized_light.bg, Rgb(253, 246, 227));
            assert_eq!(solarized_light.fg, Rgb(101, 123, 131));
            pane.set_palette_override(Some("dracula".to_string()));
            assert_eq!(pane.preview_theme().bg, Rgb(40, 42, 54));
        }
        manager.set_color_scheme(previous);
    }

    #[test]
    #[ignore = "requires a graphical display"]
    fn vertical_adjustment_tracks_the_grid_without_resetting_history_position() {
        gtk::init().expect("GTK initialization failed");
        adw::init().expect("libadwaita initialization failed");
        let mut terminal_theme = theme();
        terminal_theme.scroll_past_end = true;
        let pane = TerminalSessionPane::new(
            "/tmp",
            Rc::new(RefCell::new(terminal_theme)),
            |_| {},
            |_, _| {},
        );
        let window = gtk::Window::new();
        window.set_default_size(700, 500);
        window.set_child(Some(&pane.root));
        window.present();
        let context = gtk::glib::MainContext::default();
        while context.pending() {
            context.iteration(false);
        }

        let history_len = {
            let mut grid = pane.grid.lock().expect("terminal grid lock poisoned");
            grid.set_scroll_past_end(true);
            let mut parser = crate::terminal::VtParser::new();
            for index in 0..150 {
                parser.feed(
                    format!("line {index:04}\r\n").as_bytes(),
                    &mut grid,
                    &mut Vec::new(),
                );
            }
            sync_scrollbars(
                &grid,
                &pane.hadj,
                &pane.hscroll,
                &pane.vadj,
                &pane.vscroll,
                &pane.syncing_scroll,
            );
            grid.scrollback.len()
        };
        assert_eq!(pane.vadj.value(), history_len as f64);

        for value in [history_len - 50, history_len - 100, 0] {
            pane.vadj.set_value(value as f64);
            let grid = pane.grid.lock().expect("terminal grid lock poisoned");
            assert_eq!(grid.viewport_top(), value);
            sync_scrollbars(
                &grid,
                &pane.hadj,
                &pane.hscroll,
                &pane.vadj,
                &pane.vscroll,
                &pane.syncing_scroll,
            );
            assert_eq!(pane.vadj.value(), value as f64);
        }

        pane.vadj.set_value((history_len - 100) as f64);
        {
            let mut grid = pane.grid.lock().expect("terminal grid lock poisoned");
            crate::terminal::VtParser::new().feed(b"new output\r\n", &mut grid, &mut Vec::new());
            assert_eq!(grid.viewport_top(), history_len - 100);
            sync_scrollbars(
                &grid,
                &pane.hadj,
                &pane.hscroll,
                &pane.vadj,
                &pane.vscroll,
                &pane.syncing_scroll,
            );
        }
        assert_eq!(pane.vadj.value(), (history_len - 100) as f64);

        let history_len = pane
            .grid
            .lock()
            .expect("terminal grid lock poisoned")
            .scrollback
            .len();
        pane.vadj.set_value(history_len as f64);
        let controllers = pane.area.observe_controllers();
        let scroll = (0..controllers.n_items())
            .filter_map(|index| controllers.item(index))
            .find_map(|controller| controller.downcast::<gtk::EventControllerScroll>().ok())
            .expect("terminal canvas should have a scroll controller");
        let handled: bool = scroll.emit_by_name("scroll", &[&0.0_f64, &-100.0_f64]);
        assert!(handled);
        let grid = pane.grid.lock().expect("terminal grid lock poisoned");
        assert!(grid.viewport_top() < history_len);
        assert_eq!(pane.vadj.value(), grid.viewport_top() as f64);
        let scrolled_top = grid.viewport_top();
        drop(grid);
        pane.area.queue_draw();
        let until = std::time::Instant::now() + std::time::Duration::from_millis(100);
        while std::time::Instant::now() < until {
            while context.pending() {
                context.iteration(false);
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(
            pane.grid
                .lock()
                .expect("terminal grid lock poisoned")
                .viewport_top(),
            scrolled_top
        );

        pane.vadj.set_value(f64::MAX);
        let grid = pane.grid.lock().expect("terminal grid lock poisoned");
        assert_eq!(grid.viewport_top(), grid.max_viewport_top());
        drop(grid);
        {
            let mut grid = pane.grid.lock().expect("terminal grid lock poisoned");
            crate::terminal::VtParser::new().feed(
                b"\x1b[H\x1b[2J\x1b[3Jprompt",
                &mut grid,
                &mut Vec::new(),
            );
            sync_scrollbars(
                &grid,
                &pane.hadj,
                &pane.hscroll,
                &pane.vadj,
                &pane.vscroll,
                &pane.syncing_scroll,
            );
            assert_eq!(grid.viewport_top(), 0);
            assert_eq!(grid.row_slice(0)[0].ch, 'p');
        }
        assert_eq!(pane.vadj.value(), 0.0);
        window.close();
    }

    #[test]
    #[ignore = "requires a graphical display"]
    fn terminal_resize_allocates_scrollbars_before_snapshot() {
        gtk::init().expect("GTK initialization failed");
        adw::init().expect("libadwaita initialization failed");
        let mut terminal_theme = theme();
        terminal_theme.wrap_on_resize = false;
        let pane = TerminalSessionPane::new(
            "/tmp",
            Rc::new(RefCell::new(terminal_theme)),
            |_| {},
            |_, _| {},
        );
        let window = gtk::Window::new();
        window.set_default_size(700, 500);
        window.set_child(Some(&pane.root));
        window.present();
        let context = gtk::glib::MainContext::default();
        let drain_frames = || {
            let until = std::time::Instant::now() + std::time::Duration::from_millis(150);
            while std::time::Instant::now() < until {
                while context.pending() {
                    context.iteration(false);
                }
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        };
        drain_frames();
        assert!(pane.area.width() > 0);
        {
            let mut grid = pane.grid.lock().expect("terminal grid lock poisoned");
            let mut parser = crate::terminal::VtParser::new();
            for _ in 0..100 {
                parser.feed(b"long terminal line\r\n", &mut grid, &mut Vec::new());
            }
        }
        pane.queue_draw();
        drain_frames();
        assert!(!pane.vscroll.is_visible());
        let mut saw_horizontal = false;
        let mut saw_vertical = false;
        for width in [300, 650, 200, 700] {
            window.set_default_size(width, 300);
            drain_frames();
            let grid = pane.grid.lock().expect("terminal grid lock poisoned");
            saw_horizontal |= pane.hscroll.is_visible();
            saw_vertical |= pane.vscroll.is_visible();
            assert_eq!(pane.vscroll.is_visible(), !grid.scrollback.is_empty());
            assert_eq!(pane.hscroll.is_visible(), grid.max_h_scroll() > 0);
            assert_eq!(
                pane.vadj.upper(),
                (grid.scrollback.len() + grid.rows) as f64
            );
            assert_eq!(pane.vadj.page_size(), grid.rows as f64);
            assert_eq!(pane.hadj.page_size(), grid.viewport_cols as f64);
        }
        assert!(saw_horizontal && saw_vertical);
        window.close();
    }

    #[test]
    #[ignore = "requires a graphical display"]
    fn preview_label_updates_when_terminal_output_changes() {
        gtk::init().expect("GTK initialization failed");
        let shared_theme = Rc::new(RefCell::new(theme()));
        let pane = TerminalSessionPane::new("/tmp", shared_theme.clone(), |_| {}, |_, _| {});
        let label = gtk::Label::new(None);
        pane.set_preview_fallback("/tmp/<initial>");
        pane.bind_preview(&label);
        assert_eq!(label.text().as_str(), "/tmp/<initial>");
        pane.set_preview_fallback("/tmp/changed");
        assert_eq!(label.text().as_str(), "/tmp/changed");

        {
            let mut grid = pane.grid.lock().expect("terminal grid lock poisoned");
            let mut parser = crate::terminal::VtParser::new();
            parser.feed(
                b"\x1b[31m$ echo hello\x1b[0m\r\nhello",
                &mut grid,
                &mut Vec::new(),
            );
        }
        pane.queue_draw();
        assert_eq!(label.text().as_str(), "$ echo hello\nhello");
        assert!(label.label().contains("foreground=\"#c01c28\""));

        drop(label);
        pane.queue_draw();
        assert!(pane.preview.borrow().labels.is_empty());

        {
            let mut grid = pane.grid.lock().expect("terminal grid lock poisoned");
            let mut parser = crate::terminal::VtParser::new();
            parser.feed(b"\r\ncached", &mut grid, &mut Vec::new());
            refresh_preview(&pane.area, &grid, &pane.preview);
        }
        let label = gtk::Label::new(None);
        let grid_guard = pane.grid.lock().expect("terminal grid lock poisoned");
        pane.bind_preview(&label);
        assert_eq!(label.text().as_str(), "$ echo hello\nhello\ncached");
        drop(grid_guard);

        pane.set_palette_override(Some("dracula".to_string()));
        assert!(label.label().contains("foreground=\"#ff5555\""));

        pane.set_palette_override(None);
        shared_theme.borrow_mut().swatches[0] = Rgb(7, 8, 9);
        pane.queue_draw();
        assert!(label.label().contains("foreground=\"#070809\""));

        let mut saved = TerminalGrid::new(80, 24);
        let mut parser = crate::terminal::VtParser::new();
        parser.feed(b"restored\r\n", &mut saved, &mut Vec::new());
        pane.restore_snapshot_bytes(&saved.encode_snapshot());
        assert_eq!(label.text().as_str(), "restored");

        {
            let mut grid = pane.grid.lock().expect("terminal grid lock poisoned");
            parser.feed(b"123456789012345", &mut grid, &mut Vec::new());
            grid.resize(10, 24, true);
            let callback = pane.area.imp().on_resize.borrow();
            callback.as_ref().expect("resize callback missing")(&grid);
            let expected = preview_markup(&grid.preview_rows(7, 54), &pane.preview_theme());
            assert_eq!(label.label().as_str(), expected);
        }

        {
            let mut grid = pane.grid.lock().expect("terminal grid lock poisoned");
            parser.feed(b"\x1b[2J\x1b[H", &mut grid, &mut Vec::new());
            refresh_preview(&pane.area, &grid, &pane.preview);
        }
        assert_eq!(label.text().as_str(), "/tmp/changed");
    }

    #[test]
    #[ignore = "requires a graphical display"]
    fn cell_metrics_follow_theme_before_snapshot() {
        gtk::init().expect("GTK initialization failed");
        let shared_theme = Rc::new(RefCell::new(theme()));
        let pane = TerminalSessionPane::new("/tmp", shared_theme.clone(), |_| {}, |_, _| {});
        let (base_w, base_h) = pane.area.measure_cell_metrics();
        assert!(base_w >= 6.0 && base_h >= 10.0);

        shared_theme.borrow_mut().column_spacing = 1.5;
        let (spaced_w, spaced_h) = pane.area.measure_cell_metrics();
        assert!(spaced_w > base_w * 1.3);
        assert!((spaced_h - base_h).abs() < 0.01);

        shared_theme.borrow_mut().column_spacing = 1.0;
        shared_theme.borrow_mut().zoom_percent = 150;
        let (zoomed_w, zoomed_h) = pane.area.measure_cell_metrics();
        assert!(zoomed_w > base_w * 1.2);
        assert!(zoomed_h > base_h * 1.2);
    }

    #[test]
    fn key_encoding_supports_decckm_and_xterm_modifiers() {
        use gtk::gdk::Key;

        // Unmodified arrows & Home/End respect DECCKM
        assert_eq!(
            encode_key(Key::Up, false, false, false, false).as_deref(),
            Some(b"\x1b[A".as_slice())
        );
        assert_eq!(
            encode_key(Key::Up, false, false, false, true).as_deref(),
            Some(b"\x1bOA".as_slice())
        );
        assert_eq!(
            encode_key(Key::Home, false, false, false, true).as_deref(),
            Some(b"\x1bOH".as_slice())
        );

        // Modified arrows & tilde/function keys emit xterm CSI modifier params
        assert_eq!(
            encode_key(Key::Left, true, false, false, true).as_deref(),
            Some(b"\x1b[1;5D".as_slice())
        );
        assert_eq!(
            encode_key(Key::Right, false, false, true, false).as_deref(),
            Some(b"\x1b[1;3C".as_slice())
        );
        assert_eq!(
            encode_key(Key::Down, true, true, false, false).as_deref(),
            Some(b"\x1b[1;6B".as_slice())
        );
        assert_eq!(
            encode_key(Key::Delete, true, false, false, false).as_deref(),
            Some(b"\x1b[3;5~".as_slice())
        );
        assert_eq!(
            encode_key(Key::F1, false, true, false, false).as_deref(),
            Some(b"\x1b[1;2P".as_slice())
        );

        // Editing & control chords
        assert_eq!(
            encode_key(Key::BackSpace, false, false, true, false).as_deref(),
            Some(b"\x1b\x7f".as_slice())
        );
        assert_eq!(
            encode_key(Key::BackSpace, true, false, false, false).as_deref(),
            Some(b"\x08".as_slice())
        );
        assert_eq!(
            encode_key(Key::space, true, false, false, false).as_deref(),
            Some(b"\x00".as_slice())
        );
        assert_eq!(
            encode_key(Key::Return, false, false, true, false).as_deref(),
            Some(b"\x1b\r".as_slice())
        );
    }

    #[test]
    fn paste_encoding_normalizes_newlines_and_sanitizes_bracketed_paste() {
        assert_eq!(encode_paste("a\r\nb\nc", false), b"a\rb\rc");
        assert_eq!(
            encode_paste("line1\nline2", true),
            b"\x1b[200~line1\rline2\x1b[201~"
        );
        assert_eq!(
            encode_paste("safe\x1b[201~rm -rf /\x1b[200~", true),
            b"\x1b[200~saferm -rf /\x1b[201~"
        );
    }
}
