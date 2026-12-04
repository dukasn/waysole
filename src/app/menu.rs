use super::*;

pub(super) fn make_primary_menu_button(
    zoom_label: &gtk::Label,
    config_store: &ConfigStore,
) -> gtk::MenuButton {
    let menu = gio::Menu::new();

    let theme_section = gio::Menu::new();
    let theme_item = gio::MenuItem::new(None, None);
    theme_item.set_attribute_value("custom", Some(&"theme".to_variant()));
    theme_section.append_item(&theme_item);
    menu.append_section(None, &theme_section);

    let zoom_section = gio::Menu::new();
    let zoom_item = gio::MenuItem::new(None, None);
    zoom_item.set_attribute_value("custom", Some(&"zoom".to_variant()));
    zoom_section.append_item(&zoom_item);
    menu.append_section(None, &zoom_section);

    let create_section = gio::Menu::new();
    create_section.append(Some("New Session"), Some("win.new-session"));
    create_section.append(Some("New Workspace"), Some("win.new-workspace"));
    menu.append_section(None, &create_section);

    let view_section = gio::Menu::new();
    view_section.append(Some("Workspace Overview"), Some("win.tab-overview"));
    view_section.append(Some("Toggle Sidebar"), Some("win.toggle-sidebar"));
    view_section.append(
        Some("Titlebar Overlay"),
        Some("win.toggle-titlebar-overlay"),
    );
    menu.append_section(None, &view_section);

    let window_section = gio::Menu::new();
    window_section.append(Some("Fullscreen"), Some("win.fullscreen"));
    menu.append_section(None, &window_section);

    let app_section = gio::Menu::new();
    app_section.append(Some("Preferences"), Some("win.preferences"));
    app_section.append(Some("Keyboard Shortcuts"), Some("win.shortcuts"));
    app_section.append(Some("About Waysole"), Some("win.about"));
    menu.append_section(None, &app_section);

    let popover = gtk::PopoverMenu::from_model(Some(&menu));
    popover.add_child(&make_theme_switcher(config_store), "theme");
    popover.add_child(&make_zoom_bar(zoom_label), "zoom");

    let button = gtk::MenuButton::new();
    button.set_icon_name("open-menu-symbolic");
    button.set_popover(Some(&popover));
    button.set_tooltip_text(Some("Main Menu"));
    button
}

fn make_theme_switcher(config_store: &ConfigStore) -> gtk::Box {
    let style_manager = adw::StyleManager::default();
    let current = style_manager.color_scheme();

    let row = gtk::Box::new(gtk::Orientation::Horizontal, 22);
    row.set_halign(gtk::Align::Center);
    row.set_margin_top(8);
    row.set_margin_bottom(8);
    row.set_margin_start(14);
    row.set_margin_end(14);

    let specs = [
        ("system", "Follow System Style", adw::ColorScheme::Default),
        ("light", "Light Style", adw::ColorScheme::ForceLight),
        ("dark", "Dark Style", adw::ColorScheme::ForceDark),
    ];

    let entries: std::rc::Rc<
        std::cell::RefCell<Vec<(adw::ColorScheme, gtk::ToggleButton, gtk::Image)>>,
    > = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let syncing = std::rc::Rc::new(std::cell::Cell::new(false));

    for (css_class, tooltip, scheme) in specs {
        let is_active = match scheme {
            adw::ColorScheme::Default => current == adw::ColorScheme::Default,
            adw::ColorScheme::ForceLight => current == adw::ColorScheme::ForceLight,
            adw::ColorScheme::ForceDark => current == adw::ColorScheme::ForceDark,
            _ => false,
        };

        let swatch = gtk::ToggleButton::new();
        swatch.add_css_class("theme-swatch");
        swatch.set_tooltip_text(Some(tooltip));
        swatch.set_active(is_active);
        swatch.set_child(Some(&make_swatch_canvas(css_class)));

        let check = gtk::Image::from_icon_name("object-select-symbolic");
        check.add_css_class("theme-check");
        check.set_halign(gtk::Align::End);
        check.set_valign(gtk::Align::End);
        check.set_visible(is_active);

        let overlay = gtk::Overlay::new();
        overlay.set_child(Some(&swatch));
        overlay.add_overlay(&check);
        row.append(&overlay);

        entries
            .borrow_mut()
            .push((scheme, swatch.clone(), check.clone()));

        let entries = entries.clone();
        let syncing = syncing.clone();
        let style_manager = style_manager.clone();
        let config_store = config_store.clone();
        swatch.connect_clicked(move |_| {
            if syncing.get() {
                return;
            }
            syncing.set(true);
            style_manager.set_color_scheme(scheme);
            config_store.update(|cfg| cfg.color_scheme = css_class.to_string());
            for (item_scheme, btn, badge) in entries.borrow().iter() {
                let active = *item_scheme == scheme;
                btn.set_active(active);
                badge.set_visible(active);
            }
            syncing.set(false);
        });
    }

    {
        let entries = entries.clone();
        let syncing = syncing.clone();
        style_manager.connect_color_scheme_notify(move |mgr| {
            if syncing.get() {
                return;
            }
            syncing.set(true);
            let scheme = mgr.color_scheme();
            for (item_scheme, btn, badge) in entries.borrow().iter() {
                let active = *item_scheme == scheme;
                btn.set_active(active);
                badge.set_visible(active);
            }
            syncing.set(false);
        });
    }

    row
}

fn make_swatch_canvas(kind: &'static str) -> gtk::DrawingArea {
    let canvas = gtk::DrawingArea::new();
    canvas.set_content_width(44);
    canvas.set_content_height(44);
    canvas.set_draw_func(move |_, cr, width, height| {
        let w = width as f64;
        let h = height as f64;
        let radius = w.min(h) * 0.5;
        cr.arc(w * 0.5, h * 0.5, radius, 0.0, std::f64::consts::TAU);
        cr.clip();

        match kind {
            "light" => {
                cr.set_source_rgb(1.0, 1.0, 1.0);
                let _ = cr.paint();
            }
            "dark" => {
                cr.set_source_rgb(0.118, 0.122, 0.141);
                let _ = cr.paint();
            }
            _ => {
                cr.set_source_rgb(0.118, 0.122, 0.141);
                let _ = cr.paint();
                cr.move_to(0.0, 0.0);
                cr.line_to(w, 0.0);
                cr.line_to(0.0, h);
                cr.close_path();
                cr.set_source_rgb(1.0, 1.0, 1.0);
                let _ = cr.fill();
            }
        }
    });
    canvas
}

fn make_zoom_bar(zoom_label: &gtk::Label) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    row.set_homogeneous(true);
    row.set_margin_top(2);
    row.set_margin_bottom(2);
    row.set_margin_start(6);
    row.set_margin_end(6);

    let zoom_out = gtk::Button::from_icon_name("zoom-out-symbolic");
    zoom_out.add_css_class("flat");
    zoom_out.set_action_name(Some("win.zoom-out"));
    zoom_out.set_tooltip_text(Some("Zoom Out (Ctrl+-)"));

    let zoom_reset = gtk::Button::new();
    zoom_reset.add_css_class("flat");
    zoom_reset.set_action_name(Some("win.zoom-reset"));
    zoom_reset.set_tooltip_text(Some("Reset Zoom (Ctrl+0)"));
    zoom_label.add_css_class("numeric");
    zoom_label.add_css_class("zoom-percent-label");
    zoom_reset.set_child(Some(zoom_label));

    let zoom_in = gtk::Button::from_icon_name("zoom-in-symbolic");
    zoom_in.add_css_class("flat");
    zoom_in.set_action_name(Some("win.zoom-in"));
    zoom_in.set_tooltip_text(Some("Zoom In (Ctrl++)"));

    row.append(&zoom_out);
    row.append(&zoom_reset);
    row.append(&zoom_in);
    row
}
