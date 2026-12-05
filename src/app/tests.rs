use super::*;

#[test]
fn sidebar_follows_configured_window_control_side() {
    assert_eq!(
        window_button_side(Some("close,minimize,maximize:")),
        gtk::PackType::Start
    );
    assert_eq!(
        window_button_side(Some(":minimize,maximize,close")),
        gtk::PackType::End
    );
    assert_eq!(window_button_side(Some("menu:close")), gtk::PackType::End);
    assert_eq!(window_button_side(Some("minimize:")), gtk::PackType::Start);
    assert_eq!(window_button_side(None), gtk::PackType::End);
}

#[test]
fn compact_sidebar_only_supports_close_only_window_controls() {
    assert!(compact_sidebar_supported(Some(":close")));
    assert!(compact_sidebar_supported(Some("close:")));
    assert!(compact_sidebar_supported(Some("appmenu:close")));
    assert!(!compact_sidebar_supported(Some(":minimize,close")));
    assert!(!compact_sidebar_supported(Some("close,maximize:")));
    assert!(!compact_sidebar_supported(Some("menu:close")));
}

#[test]
#[ignore = "requires a graphical display and isolated Waysole config directories"]
fn preferences_dialog_opens_without_markup_warnings() {
    gtk::init().expect("GTK initialization failed");
    adw::init().expect("libadwaita initialization failed");
    let app = adw::Application::builder()
        .application_id("io.github.waysole.Waysole.Test")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("application registration failed");
    build_window(&app);
    let window = app.active_window().expect("Waysole window did not open");
    window
        .activate_action("win.preferences", None)
        .expect("Preferences action failed");

    let context = gtk::glib::MainContext::default();
    let deadline = std::time::Instant::now() + Duration::from_millis(200);
    while std::time::Instant::now() < deadline {
        while context.pending() {
            context.iteration(false);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    window.close();
}

#[test]
#[ignore = "requires a graphical display"]
fn extra_window_controls_force_expanded_sidebar_until_supported() {
    gtk::init().expect("GTK initialization failed");
    adw::init().expect("libadwaita initialization failed");
    let split = adw::OverlaySplitView::new();
    let sidebar = make_sidebar();
    split.set_sidebar(Some(&sidebar.toolbar));
    let reveal = gtk::Button::new();

    sync_responsive_sidebar(
        &split,
        &sidebar,
        false,
        false,
        ViewportTier::Wide,
        &reveal,
        false,
    );
    assert_eq!(
        sidebar.top_stack.visible_child_name().as_deref(),
        Some("expanded")
    );

    sync_responsive_sidebar(
        &split,
        &sidebar,
        false,
        true,
        ViewportTier::Wide,
        &reveal,
        false,
    );
    assert_eq!(
        sidebar.top_stack.visible_child_name().as_deref(),
        Some("compact")
    );
}

#[test]
#[ignore = "requires a graphical display"]
fn compact_sidebar_keeps_native_close_control_inside_rail() {
    gtk::init().expect("GTK initialization failed");
    adw::init().expect("libadwaita initialization failed");

    let window = gtk::Window::new();
    window.set_default_size(800, 500);
    let split = adw::OverlaySplitView::new();
    let sidebar = make_sidebar();
    split.set_sidebar(Some(&sidebar.toolbar));
    split.set_content(Some(&gtk::Box::new(gtk::Orientation::Vertical, 0)));
    set_sidebar_mode(&split, &sidebar, false, false);
    window.set_child(Some(&split));
    window.present();

    let context = gtk::glib::MainContext::default();
    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    while sidebar.toolbar.width() == 0 && std::time::Instant::now() < deadline {
        while context.pending() {
            context.iteration(false);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let bounds = sidebar
        .compact_window_controls
        .compute_bounds(&sidebar.toolbar)
        .expect("native close control is outside the sidebar");
    assert!(bounds.x() >= 0.0);
    assert!(bounds.x() + bounds.width() <= sidebar.toolbar.width() as f32);
    let toggle = sidebar
        .compact_window_controls
        .next_sibling()
        .expect("compact sidebar toggle is missing");
    let toggle_bounds = toggle
        .compute_bounds(&sidebar.toolbar)
        .expect("compact sidebar toggle is outside the sidebar");
    assert!(
        toggle_bounds.y() - (bounds.y() + bounds.height())
            >= SIDEBAR_RAIL_WINDOW_CONTROL_GAP as f32
    );
    window.close();
}

#[cfg(test)]
mod desktop_entry_tests {
    use super::*;

    #[test]
    fn desktop_entry_matches_application() {
        let desktop = include_str!("../../data/io.github.waysole.Waysole.desktop");
        assert!(desktop.lines().any(|line| line == format!("Icon={APP_ID}")));
        assert!(desktop.lines().any(|line| line == "Exec=waysole"));
        assert!(desktop.lines().any(|line| line == "Terminal=false"));
    }

    #[test]
    #[ignore = "requires a graphical display"]
    fn about_dialog_uses_embedded_artwork_without_installed_icons() {
        gtk::init().expect("GTK initialization failed");
        adw::init().expect("libadwaita initialization failed");
        register_app_icon();
        let dialog = dialogs::make_about_dialog();
        assert_eq!(dialog.application_icon(), APP_ID);
        assert!(
            gtk::IconTheme::for_display(&gtk::gdk::Display::default().unwrap()).has_icon(APP_ID)
        );

        let theme = gtk::IconTheme::new();
        theme.set_search_path(&[]);
        theme.set_resource_path(&[ICON_RESOURCE_PATH]);
        assert!(theme.has_icon(APP_ID));
        let icon = theme.lookup_icon(
            APP_ID,
            &[],
            128,
            1,
            gtk::TextDirection::None,
            gtk::IconLookupFlags::empty(),
        );
        assert!(!icon.is_symbolic());
        let file = icon.file().expect("embedded icon has no file");
        assert_eq!(
            file.uri(),
            "resource:///io/github/waysole/Waysole/icons/scalable/apps/io.github.waysole.Waysole.svg"
        );
        let data = gio::resources_lookup_data(
            "/io/github/waysole/Waysole/icons/scalable/apps/io.github.waysole.Waysole.svg",
            gio::ResourceLookupFlags::NONE,
        )
        .expect("embedded artwork missing");
        assert_eq!(
            data.as_ref(),
            include_bytes!("../../artwork/waysole-osc11.svg")
        );
    }
}

#[cfg(test)]
mod overview_hover_tests {
    use super::*;

    #[test]
    #[ignore = "requires a graphical display"]
    fn palette_grid_size_depends_on_width_not_selected_card() {
        gtk::init().expect("GTK initialization failed");
        adw::init().expect("libadwaita initialization failed");
        let provider = install_palette_css();
        let context = gtk::glib::MainContext::default();
        for (width, expected_columns) in [(526, 3), (350, 2)] {
            let grid = crate::palette_picker::make_palette_grid(Some("high-contrast"), |_| {});
            grid.set_valign(gtk::Align::Start);
            let scroll = gtk::ScrolledWindow::new();
            scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
            scroll.set_child(Some(&grid));
            let window = gtk::Window::new();
            window.set_default_size(width, 720);
            window.set_child(Some(&scroll));
            window.present();

            let layout = || {
                let until = std::time::Instant::now() + Duration::from_millis(150);
                while std::time::Instant::now() < until {
                    while context.pending() {
                        context.iteration(false);
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
                (0..PALETTES.len())
                    .map(|index| grid.child_at_index(index as i32).unwrap().allocation())
                    .collect::<Vec<_>>()
            };
            let initial = layout();
            assert_eq!(grid.width(), width);
            assert_eq!(
                initial
                    .iter()
                    .take_while(|rect| rect.y() == initial[0].y())
                    .count(),
                expected_columns
            );
            for (index, palette) in PALETTES.iter().enumerate() {
                let card = grid
                    .child_at_index(index as i32)
                    .unwrap()
                    .child()
                    .unwrap()
                    .downcast::<gtk::ToggleButton>()
                    .unwrap();
                card.emit_clicked();
                assert_eq!(layout(), initial, "layout changed for {}", palette.name);
                let top = card.child().unwrap().first_child().unwrap();
                let title = top.first_child().unwrap().downcast::<gtk::Label>().unwrap();
                assert!(
                    title.layout().pixel_size().1 <= title.height(),
                    "palette name clipped: {}",
                    palette.name
                );
                assert_eq!(top.last_child().unwrap().opacity(), 1.0);
                let other = grid
                    .child_at_index(((index + 1) % PALETTES.len()) as i32)
                    .unwrap()
                    .child()
                    .unwrap()
                    .first_child()
                    .unwrap()
                    .first_child()
                    .unwrap();
                assert_eq!(other.last_child().unwrap().opacity(), 0.0);
            }
            window.close();
            while context.pending() {
                context.iteration(false);
            }
        }
        gtk::style_context_remove_provider_for_display(
            &gtk::gdk::Display::default().expect("GTK display unavailable"),
            &provider,
        );
    }

    #[test]
    #[ignore = "requires a graphical display"]
    fn sidebar_background_context_menu_routes_window_actions() {
        gtk::init().expect("GTK initialization failed");
        adw::init().expect("libadwaita initialization failed");
        let activated = Rc::new(RefCell::new(Vec::new()));
        let actions = gio::SimpleActionGroup::new();
        for name in [
            "new-session",
            "new-workspace",
            "tab-overview",
            "toggle-sidebar",
            "preferences",
        ] {
            let action = gio::SimpleAction::new(name, None);
            let activated = activated.clone();
            action.connect_activate(move |_, _| activated.borrow_mut().push(name));
            actions.add_action(&action);
        }
        let sidebar = make_sidebar();
        let window = gtk::Window::new();
        window.set_default_size(1100, 720);
        window.insert_action_group("win", Some(&actions));
        let split = adw::OverlaySplitView::new();
        split.set_show_sidebar(true);
        split.set_sidebar(Some(&sidebar.toolbar));
        split.set_content(Some(&gtk::Box::new(gtk::Orientation::Vertical, 0)));
        window.set_child(Some(&split));
        window.present();
        let context = gtk::glib::MainContext::default();
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        while window.height() < 600 && std::time::Instant::now() < deadline {
            while context.pending() {
                context.iteration(false);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(window.height() >= 600);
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
        let controllers = sidebar.toolbar.observe_controllers();
        let gesture = (0..controllers.n_items())
            .filter_map(|index| controllers.item(index))
            .filter_map(|controller| controller.downcast::<gtk::GestureClick>().ok())
            .find(|gesture| gesture.button() == 3)
            .expect("sidebar context gesture missing");
        assert_eq!(gesture.propagation_phase(), gtk::PropagationPhase::Bubble);
        for (label, action) in [
            ("New Session", "new-session"),
            ("New Workspace", "new-workspace"),
            ("Workspace Overview", "tab-overview"),
            ("Toggle Sidebar", "toggle-sidebar"),
            ("Preferences", "preferences"),
        ] {
            gesture.emit_by_name::<()>("pressed", &[&1_i32, &10.0_f64, &100.0_f64]);
            let host = sidebar.toolbar.parent().expect("sidebar context menu host");
            let mut child = host.first_child();
            let popover = loop {
                let current = child.expect("sidebar context menu did not open");
                if let Some(popover) = current.downcast_ref::<gtk::PopoverMenu>() {
                    break popover.clone();
                }
                child = current.next_sibling();
            };
            let menu_item = item(popover.upcast_ref(), label).expect("menu item missing");
            if label == "New Session" {
                let until = std::time::Instant::now() + Duration::from_millis(250);
                while std::time::Instant::now() < until {
                    while context.pending() {
                        context.iteration(false);
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
                assert!(
                    popover.height() >= popover.preferred_size().1.height(),
                    "sidebar menu is shorter than its content"
                );
            }
            let deadline = std::time::Instant::now() + Duration::from_secs(1);
            while !menu_item.is_sensitive() && std::time::Instant::now() < deadline {
                while context.pending() {
                    context.iteration(false);
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(menu_item.is_sensitive(), "{label} is disabled");
            assert!(menu_item.activate(), "{label} could not be activated");
            while context.pending() {
                context.iteration(false);
            }
            assert_eq!(activated.borrow().last().copied(), Some(action));
        }
        window.close();
    }

    #[test]
    fn sidebar_contrast_defaults_on_and_persists() {
        let mut config: AppConfig = toml::from_str("palette = 'gnome'").unwrap();
        assert!(config.sidebar_contrast);
        config.sidebar_contrast = false;
        let saved = toml::to_string(&config).unwrap();
        let restored: AppConfig = toml::from_str(&saved).unwrap();
        assert!(!restored.sidebar_contrast);
    }

    #[test]
    #[ignore = "requires a graphical display"]
    fn flat_sidebar_matches_terminal_palette_and_removes_separator() {
        gtk::init().expect("GTK initialization failed");
        adw::init().expect("libadwaita initialization failed");
        let settings = gtk::Settings::default().expect("GTK settings unavailable");
        let animations = settings.is_gtk_enable_animations();
        settings.set_gtk_enable_animations(false);
        let provider = install_session_css();
        let sidebar = make_sidebar();
        let window = gtk::Window::new();
        window.set_child(Some(&sidebar.toolbar));
        window.present();
        let context = gtk::glib::MainContext::default();
        fn find_header(widget: &gtk::Widget) -> Option<gtk::Widget> {
            if widget.has_css_class("sidebar-rail-header") {
                return Some(widget.clone());
            }
            let mut child = widget.first_child();
            while let Some(current) = child {
                if let Some(header) = find_header(&current) {
                    return Some(header);
                }
                child = current.next_sibling();
            }
            None
        }
        let header = find_header(sidebar.toolbar.upcast_ref()).expect("sidebar header");

        for (palette_bg, chrome_bg) in [
            (Rgb(12, 34, 56), Rgb(230, 220, 210)),
            (Rgb(230, 220, 210), Rgb(12, 34, 56)),
        ] {
            update_session_css(&provider, chrome_bg, palette_bg, false);
            while context.pending() {
                context.iteration(false);
            }
            #[allow(deprecated)]
            let style = sidebar.toolbar.style_context();
            #[allow(deprecated)]
            let foreground = style.color();
            assert_eq!(
                foreground,
                gtk::gdk::RGBA::parse(palette_bg.foreground()).unwrap()
            );
            #[allow(deprecated)]
            let header_style = header.style_context();
            #[allow(deprecated)]
            let header_fg = header_style.color();
            assert_eq!(header_fg, foreground);
            let mut surface =
                gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 16, 16).unwrap();
            let cr = gtk::cairo::Context::new(&surface).unwrap();
            #[allow(deprecated)]
            gtk::render_background(&style, &cr, 0.0, 0.0, 16.0, 16.0);
            #[allow(deprecated)]
            gtk::render_frame(&style, &cr, 0.0, 0.0, 16.0, 16.0);
            drop(cr);
            let data = surface.data().unwrap();
            let pixel = |x: usize| {
                let offset = (8 * 16 + x) * 4;
                u32::from_ne_bytes(data[offset..offset + 4].try_into().unwrap())
            };
            let expected = 0xff000000
                | (u32::from(palette_bg.0) << 16)
                | (u32::from(palette_bg.1) << 8)
                | u32::from(palette_bg.2);
            assert_eq!(pixel(8), expected);
            assert_eq!(pixel(15), expected);
            drop(data);

            let cr = gtk::cairo::Context::new(&surface).unwrap();
            #[allow(deprecated)]
            gtk::render_background(&header_style, &cr, 0.0, 0.0, 16.0, 16.0);
            drop(cr);
            let data = surface.data().unwrap();
            let offset = (8 * 16 + 8) * 4;
            let pixel = u32::from_ne_bytes(data[offset..offset + 4].try_into().unwrap());
            assert_eq!(pixel, expected);
        }

        let bg = Rgb(12, 34, 56);
        update_session_css(&provider, bg, bg, true);
        while context.pending() {
            context.iteration(false);
        }
        #[allow(deprecated)]
        let style = sidebar.toolbar.style_context();
        let mut surface =
            gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 16, 16).unwrap();
        let cr = gtk::cairo::Context::new(&surface).unwrap();
        #[allow(deprecated)]
        gtk::render_background(&style, &cr, 0.0, 0.0, 16.0, 16.0);
        drop(cr);
        let data = surface.data().unwrap();
        let offset = (8 * 16 + 8) * 4;
        let pixel = u32::from_ne_bytes(data[offset..offset + 4].try_into().unwrap());
        assert_ne!(pixel, 0xff0c2238);
        drop(data);

        window.close();
        settings.set_gtk_enable_animations(animations);
        gtk::style_context_remove_provider_for_display(
            &gtk::gdk::Display::default().expect("GTK display unavailable"),
            &provider,
        );
    }

    #[test]
    #[ignore = "requires a graphical display"]
    fn overview_surface_follows_style_manager_not_terminal_colors() {
        gtk::init().expect("GTK initialization failed");
        adw::init().expect("libadwaita initialization failed");
        let manager = adw::StyleManager::default();
        let previous_scheme = manager.color_scheme();
        let provider = install_session_css();
        let toolbar = make_overview_toolbar();
        let header = adw::HeaderBar::new();
        header.add_css_class("flat");
        toolbar.add_top_bar(&header);
        let window = gtk::Window::new();
        window.set_child(Some(&toolbar));
        window.present();

        let context = gtk::glib::MainContext::default();
        let mut backgrounds = Vec::new();
        for (scheme, terminal_bg) in [
            (adw::ColorScheme::ForceLight, Rgb(0, 40, 50)),
            (adw::ColorScheme::ForceDark, Rgb(230, 220, 210)),
        ] {
            manager.set_color_scheme(scheme);
            update_session_css(&provider, terminal_bg, terminal_bg, true);
            while context.pending() {
                context.iteration(false);
            }

            #[allow(deprecated)]
            let style = toolbar.style_context();
            #[allow(deprecated)]
            let expected_bg = style.lookup_color("window_bg_color").unwrap();
            #[allow(deprecated)]
            let expected_fg = style.lookup_color("window_fg_color").unwrap();
            #[allow(deprecated)]
            let actual_fg = style.color();
            assert_eq!(actual_fg, expected_fg);
            #[allow(deprecated)]
            let header_fg = header.style_context().color();
            assert_eq!(header_fg, expected_fg);

            for widget in [
                toolbar.clone().upcast::<gtk::Widget>(),
                header.clone().upcast::<gtk::Widget>(),
            ] {
                #[allow(deprecated)]
                let style = widget.style_context();
                let mut surface =
                    gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 1, 1).unwrap();
                let cr = gtk::cairo::Context::new(&surface).unwrap();
                #[allow(deprecated)]
                gtk::render_background(&style, &cr, 0.0, 0.0, 1.0, 1.0);
                drop(cr);
                let data = surface.data().unwrap();
                let pixel = u32::from_ne_bytes(data[..4].try_into().unwrap());
                let expected = [
                    (expected_bg.red() * 255.0).round() as u32,
                    (expected_bg.green() * 255.0).round() as u32,
                    (expected_bg.blue() * 255.0).round() as u32,
                ];
                for (actual, expected) in [
                    ((pixel >> 16) & 0xff, expected[0]),
                    ((pixel >> 8) & 0xff, expected[1]),
                    (pixel & 0xff, expected[2]),
                ] {
                    assert!(actual.abs_diff(expected) <= 1);
                }
                assert_eq!(pixel >> 24, 255);
            }
            backgrounds.push(expected_bg);
        }
        assert_ne!(backgrounds[0], backgrounds[1]);

        window.close();
        manager.set_color_scheme(previous_scheme);
        gtk::style_context_remove_provider_for_display(
            &gtk::gdk::Display::default().expect("GTK display unavailable"),
            &provider,
        );
    }

    #[test]
    #[ignore = "requires a graphical display"]
    fn palette_previews_keep_their_colors_in_both_widget_appearances() {
        gtk::init().expect("GTK initialization failed");
        adw::init().expect("libadwaita initialization failed");
        let manager = adw::StyleManager::default();
        let previous = manager.color_scheme();
        let provider = install_palette_css();
        let card = gtk::Box::new(gtk::Orientation::Vertical, 0);
        card.add_css_class("palette-card-solarized");
        let window = gtk::Window::new();
        window.set_child(Some(&card));
        window.present();

        for scheme in [adw::ColorScheme::ForceLight, adw::ColorScheme::ForceDark] {
            manager.set_color_scheme(scheme);
            while gtk::glib::MainContext::default().pending() {
                gtk::glib::MainContext::default().iteration(false);
            }
            #[allow(deprecated)]
            let style = card.style_context();
            #[allow(deprecated)]
            let fg = style.color();
            assert!((fg.red() * 255.0 - 131.0).abs() < 1.0);
            assert!((fg.green() * 255.0 - 148.0).abs() < 1.0);
            assert!((fg.blue() * 255.0 - 150.0).abs() < 1.0);

            let mut surface =
                gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 1, 1).unwrap();
            let cr = gtk::cairo::Context::new(&surface).unwrap();
            #[allow(deprecated)]
            gtk::render_background(&style, &cr, 0.0, 0.0, 1.0, 1.0);
            drop(cr);
            let data = surface.data().unwrap();
            let pixel = u32::from_ne_bytes(data[..4].try_into().unwrap());
            assert_eq!(pixel, 0xff002b36);
        }
        window.close();
        manager.set_color_scheme(previous);
        gtk::style_context_remove_provider_for_display(
            &gtk::gdk::Display::default().expect("GTK display unavailable"),
            &provider,
        );
    }

    #[test]
    #[ignore = "requires a graphical display"]
    fn compact_sidebar_actions_follow_sessions_and_surround_workspaces() {
        gtk::init().expect("GTK initialization failed");
        adw::init().expect("libadwaita initialization failed");
        let sidebar = make_sidebar();
        let compact = sidebar
            .content_stack
            .child_by_name("compact")
            .expect("compact sidebar")
            .downcast::<gtk::Box>()
            .expect("compact sidebar box");
        let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
        page.append(&gtk::ToggleButton::new());
        page.append(&gtk::ToggleButton::new());
        sidebar.compact_groups_stack.add_named(&page, Some("group"));
        sidebar.compact_groups_stack.set_visible_child(&page);
        sidebar
            .compact_switcher_strip
            .append(&gtk::ToggleButton::new());
        sidebar
            .compact_switcher_strip
            .append(&gtk::ToggleButton::new());

        let mut children = Vec::new();
        let mut child = compact.first_child();
        while let Some(widget) = child {
            child = widget.next_sibling();
            children.push(widget);
        }
        assert_eq!(children.len(), 7);
        assert_eq!(
            children[0],
            sidebar.compact_groups_stack.clone().upcast::<gtk::Widget>()
        );
        let action = |index: usize| {
            children[index]
                .downcast_ref::<gtk::Button>()
                .and_then(|button| button.action_name())
                .map(|name| name.to_string())
        };
        assert_eq!(action(1).as_deref(), Some("win.new-session"));
        assert_eq!(action(4).as_deref(), Some("win.new-workspace"));
        assert_eq!(
            children[5],
            sidebar
                .compact_switcher_strip
                .clone()
                .upcast::<gtk::Widget>()
        );
        assert_eq!(action(6).as_deref(), Some("win.tab-overview"));
        assert_eq!(
            children[6]
                .downcast_ref::<gtk::Button>()
                .unwrap()
                .icon_name()
                .as_deref(),
            Some("view-grid-symbolic")
        );
        assert!(children[2].vexpands());
        assert!(children[3].is::<gtk::Separator>());
    }

    #[test]
    #[ignore = "requires a graphical display"]
    fn expanded_workspace_footer_orders_actions_and_right_aligns_workspaces() {
        gtk::init().expect("GTK initialization failed");
        adw::init().expect("libadwaita initialization failed");
        let sidebar = make_sidebar();
        let scrolled = sidebar.switcher_strip.parent().expect("switcher viewport");
        let scrolled = if scrolled.is::<gtk::Viewport>() {
            scrolled.parent().expect("workspace scroller")
        } else {
            scrolled
        };
        let divider = scrolled.prev_sibling().expect("workspace divider");
        let overview = divider.prev_sibling().expect("overview button");
        let new_workspace = scrolled.next_sibling().expect("new workspace button");
        assert!(divider.is::<gtk::Separator>());
        assert_eq!(
            overview
                .downcast_ref::<gtk::Button>()
                .unwrap()
                .action_name()
                .as_deref(),
            Some("win.tab-overview")
        );
        assert_eq!(
            overview
                .downcast_ref::<gtk::Button>()
                .unwrap()
                .icon_name()
                .as_deref(),
            Some("view-grid-symbolic")
        );
        assert_eq!(
            new_workspace
                .downcast_ref::<gtk::Button>()
                .unwrap()
                .action_name()
                .as_deref(),
            Some("win.new-workspace")
        );
        assert!(overview.prev_sibling().is_none());
        assert!(new_workspace.next_sibling().is_none());
        assert_eq!(sidebar.switcher_strip.halign(), gtk::Align::End);
    }

    #[test]
    fn terminal_theme_applies_cursor_preferences() {
        let config = AppConfig {
            cursor_shape: "underline".to_string(),
            cursor_blinking: "on".to_string(),
            cursor_color: Some([10, 20, 30]),
            cursor_thickness: 4,
            ..AppConfig::default()
        };
        let theme = build_terminal_theme(&config);
        assert_eq!(theme.cursor_shape, "underline");
        assert_eq!(theme.cursor_blinking, "on");
        assert_eq!(theme.cursor_color, Some(Rgb(10, 20, 30)));
        assert_eq!(theme.cursor_thickness, 4);
    }

    #[test]
    fn light_default_palettes_survive_config_reload() {
        for id in ["catppuccin-latte", "gruvbox-light", "tokyo-night-day"] {
            let config = AppConfig {
                palette: id.to_string(),
                ..AppConfig::default()
            };
            let restored: AppConfig = toml::from_str(&toml::to_string(&config).unwrap()).unwrap();
            let theme = build_terminal_theme(&restored);
            assert_eq!(theme.bg, find_palette(id).bg);
            assert!(theme.ansi_colors.is_some());
        }
    }

    #[test]
    #[ignore = "requires a graphical display"]
    fn titlebar_overlay_keeps_terminal_top_edge_targetable() {
        gtk::init().expect("GTK initialization failed");
        adw::init().expect("libadwaita initialization failed");

        let window = gtk::Window::new();
        window.set_default_size(800, 400);
        let toolbar = adw::ToolbarView::new();
        let overlay = gtk::Overlay::new();
        overlay.set_child(Some(&toolbar));
        let header = adw::HeaderBar::new();
        let title = adw::WindowTitle::new("Waysole", "");
        header.set_title_widget(Some(&title));
        let action = gtk::Button::with_label("Menu");
        header.pack_end(&action);
        let narrow_btn = gtk::Button::new();
        narrow_btn.set_visible(false);
        toolbar.add_top_bar(&header);
        let terminal = gtk::DrawingArea::new();
        terminal.set_vexpand(true);
        toolbar.set_content(Some(&terminal));
        window.set_child(Some(&overlay));

        apply_titlebar_overlay(&overlay, &toolbar, &header, &title, &narrow_btn, true);
        window.present();
        let context = gtk::glib::MainContext::default();
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        while terminal.width() < 400 && std::time::Instant::now() < deadline {
            while context.pending() {
                context.iteration(false);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(terminal.width() >= 400, "window was not allocated");
        assert!(
            header.width() < terminal.width() / 2,
            "overlay header covers too much of the terminal"
        );

        let target = overlay
            .pick(20.0, 10.0, gtk::PickFlags::DEFAULT)
            .expect("top edge has no target");
        assert_eq!(target, terminal.clone().upcast::<gtk::Widget>());
        let bounds = action
            .compute_bounds(&overlay)
            .expect("action is not in the toolbar");
        let target = overlay
            .pick(
                f64::from(bounds.x() + bounds.width() / 2.0),
                f64::from(bounds.y() + bounds.height() / 2.0),
                gtk::PickFlags::DEFAULT,
            )
            .expect("window action has no target");
        assert!(
            target == action.clone().upcast::<gtk::Widget>() || target.is_ancestor(&action),
            "window action is not targetable"
        );

        apply_titlebar_overlay(&overlay, &toolbar, &header, &title, &narrow_btn, false);
        assert_eq!(header.halign(), gtk::Align::Fill);
        assert!(title.is_visible());
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        while terminal
            .compute_bounds(&overlay)
            .is_none_or(|bounds| bounds.y() <= 0.0)
            && std::time::Instant::now() < deadline
        {
            while context.pending() {
                context.iteration(false);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(
            terminal
                .compute_bounds(&overlay)
                .is_some_and(|bounds| bounds.y() > 0.0),
            "normal titlebar did not restore space above the terminal"
        );
        let target = overlay
            .pick(20.0, 10.0, gtk::PickFlags::DEFAULT)
            .expect("normal titlebar has no target");
        assert_ne!(target, terminal.clone().upcast::<gtk::Widget>());
        apply_titlebar_overlay(&overlay, &toolbar, &header, &title, &narrow_btn, true);
        assert_eq!(header.parent().as_ref(), Some(overlay.upcast_ref()));
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        while terminal
            .compute_bounds(&overlay)
            .is_none_or(|bounds| bounds.y() > 0.0)
            && std::time::Instant::now() < deadline
        {
            while context.pending() {
                context.iteration(false);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(
            overlay.pick(20.0, 10.0, gtk::PickFlags::DEFAULT),
            Some(terminal.upcast::<gtk::Widget>()),
            "terminal top edge was not restored after toggling overlay mode"
        );
        window.close();
    }

    #[test]
    #[ignore = "requires a graphical display"]
    fn workspace_header_icons_keep_the_same_color_when_active() {
        gtk::init().expect("GTK initialization failed");
        adw::init().expect("libadwaita initialization failed");
        let provider = install_session_css();
        let section = gtk::Box::new(gtk::Orientation::Vertical, 0);
        section.add_css_class("workspace-overview-section");
        let header = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        let icon = gtk::Image::from_icon_name("folder-symbolic");
        icon.add_css_class("dim-label");
        header.append(&icon);
        let add = gtk::Button::from_icon_name("list-add-symbolic");
        add.add_css_class("flat");
        header.append(&add);
        section.append(&header);
        let add_icon = add.first_child().expect("add button icon missing");
        #[allow(deprecated)]
        let icon_color = icon.style_context().color();
        #[allow(deprecated)]
        let add_color = add_icon.style_context().color();
        section.add_css_class("active-workspace");
        #[allow(deprecated)]
        let active_icon_color = icon.style_context().color();
        #[allow(deprecated)]
        let active_add_color = add_icon.style_context().color();
        assert_eq!(icon_color, active_icon_color);
        assert_eq!(add_color, active_add_color);
        gtk::style_context_remove_provider_for_display(
            &gtk::gdk::Display::default().expect("GTK display unavailable"),
            &provider,
        );
    }

    #[test]
    #[ignore = "requires a graphical display"]
    fn flowbox_wrapper_has_no_hover_background() {
        gtk::init().expect("GTK initialization failed");
        adw::init().expect("libadwaita initialization failed");
        let provider = install_session_css();
        let tiles = gtk::FlowBox::new();
        tiles.add_css_class("workspace-session-tiles");
        tiles.set_selection_mode(gtk::SelectionMode::None);
        let tile = gtk::Box::new(gtk::Orientation::Vertical, 0);
        tile.add_css_class("card");
        tile.add_css_class("workspace-session-card");
        tiles.insert(&tile, -1);
        let wrapper = tiles.child_at_index(0).expect("flowbox wrapper missing");
        wrapper.set_state_flags(gtk::StateFlags::PRELIGHT, false);
        #[allow(deprecated)]
        let context = wrapper.style_context();
        let mut surface = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 80, 80)
            .expect("could not create test surface");
        let cr = gtk::cairo::Context::new(&surface).expect("could not create drawing context");
        #[allow(deprecated)]
        gtk::render_background(&context, &cr, 0.0, 0.0, 80.0, 80.0);
        drop(cr);
        let pixels = surface.data().expect("could not inspect test surface");
        assert!(
            pixels.iter().all(|&pixel| pixel == 0),
            "flowbox wrapper paints its own hover background"
        );
        drop(pixels);
        gtk::style_context_remove_provider_for_display(
            &gtk::gdk::Display::default().expect("GTK display unavailable"),
            &provider,
        );
    }

    #[test]
    #[ignore = "requires a graphical display"]
    fn overview_section_has_consistent_drop_target_padding() {
        gtk::init().expect("GTK initialization failed");
        adw::init().expect("libadwaita initialization failed");
        let provider = install_session_css();
        let section = gtk::Box::new(gtk::Orientation::Vertical, 0);
        section.add_css_class("workspace-overview-section");
        #[allow(deprecated)]
        let context = section.style_context();
        #[allow(deprecated)]
        let padding = context.padding();
        assert_eq!(padding.left(), WORKSPACE_OVERVIEW_SECTION_PADDING as i16);
        assert_eq!(padding.right(), WORKSPACE_OVERVIEW_SECTION_PADDING as i16);
        assert_eq!(padding.top(), WORKSPACE_OVERVIEW_SECTION_PADDING as i16);
        assert_eq!(padding.bottom(), WORKSPACE_OVERVIEW_SECTION_PADDING as i16);
        section.add_css_class("drop-target");
        #[allow(deprecated)]
        let drop_padding = context.padding();
        assert_eq!(drop_padding, padding);
        gtk::style_context_remove_provider_for_display(
            &gtk::gdk::Display::default().expect("GTK display unavailable"),
            &provider,
        );
    }
}
