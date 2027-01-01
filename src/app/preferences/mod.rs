use workspace::build_workspace_page;
mod workspace;
use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn show_preferences_dialog(
    window: &adw::ApplicationWindow,
    split: &adw::OverlaySplitView,
    sidebar: &SidebarParts,
    sidebar_mode: &Rc<Cell<bool>>,
    compact_supported: &Rc<Cell<bool>>,
    viewport_tier: &Rc<Cell<ViewportTier>>,
    narrow_reveal_button: &gtk::Button,
    config_store: &ConfigStore,
    sync_header_bg: &Rc<Cell<bool>>,
    smooth_sidebar: &Rc<Cell<bool>>,
    overlay_titlebar: &Rc<Cell<bool>>,
    content_overlay: &gtk::Overlay,
    content_toolbar: &adw::ToolbarView,
    content_header: &adw::HeaderBar,
    content_title: &adw::WindowTitle,
    active_palette: &Rc<RefCell<String>>,
    terminal_theme: &Rc<RefCell<TerminalTheme>>,
    cwd_memory_mode: &Rc<Cell<crate::persistence::WorkingDirectoryMode>>,
    default_cwd: &Rc<RefCell<String>>,
    restore_scrollback: &Rc<Cell<bool>>,
    zoom_percent: &Rc<Cell<u32>>,
    zoom_labels: &[gtk::Label],
    zoom_provider: &gtk::CssProvider,
    workspace: &WorkspaceController,
) {
    let dialog = adw::PreferencesDialog::new();
    dialog.set_title("Preferences");
    {
        let workspace = workspace.clone();
        dialog.connect_closed(move |_| workspace.focus_active_session());
    }

    let appearance_page = adw::PreferencesPage::builder()
        .title("Appearance")
        .icon_name("preferences-system-symbolic")
        .build();

    let palette_group = adw::PreferencesGroup::builder()
        .title("Default Session Palette")
        .description("Used by sessions unless a session has its own palette")
        .build();
    palette_group.add(&make_palette_grid(
        active_palette,
        terminal_theme,
        config_store,
        workspace,
    ));
    appearance_page.add(&palette_group);

    let font_group = adw::PreferencesGroup::builder().title("Font").build();
    let use_sys_font = config_store.data.borrow().use_system_font;
    let custom_font_str = config_store.data.borrow().custom_font.clone();

    let use_system_font_row = adw::SwitchRow::builder()
        .title("Use System Font")
        .subtitle("Follow GNOME monospace font preference")
        .active(use_sys_font)
        .build();

    let custom_font_row = adw::ActionRow::builder()
        .title("Custom Font")
        .sensitive(!use_sys_font)
        .build();
    let font_dialog = gtk::FontDialog::new();
    let font_btn = gtk::FontDialogButton::new(Some(font_dialog));
    font_btn.set_valign(gtk::Align::Center);
    font_btn.set_font_desc(&gtk::pango::FontDescription::from_string(&custom_font_str));
    {
        let config_store = config_store.clone();
        let zoom_provider = zoom_provider.clone();
        let terminal_theme = terminal_theme.clone();
        let workspace = workspace.clone();
        font_btn.connect_font_desc_notify(move |btn| {
            if let Some(desc) = btn.font_desc() {
                let name = desc.to_string();
                config_store.update(|cfg| cfg.custom_font = name);
                let cfg = config_store.data.borrow();
                update_zoom_css(&zoom_provider, &cfg);
                *terminal_theme.borrow_mut() = build_terminal_theme(&cfg);
                workspace.refresh_terminal_views();
            }
        });
    }
    custom_font_row.add_suffix(&font_btn);

    {
        let custom_font_row = custom_font_row.clone();
        let config_store = config_store.clone();
        let zoom_provider = zoom_provider.clone();
        let terminal_theme = terminal_theme.clone();
        let workspace = workspace.clone();
        use_system_font_row.connect_active_notify(move |row| {
            let active = row.is_active();
            custom_font_row.set_sensitive(!active);
            config_store.update(|cfg| cfg.use_system_font = active);
            let cfg = config_store.data.borrow();
            update_zoom_css(&zoom_provider, &cfg);
            *terminal_theme.borrow_mut() = build_terminal_theme(&cfg);
            workspace.refresh_terminal_views();
        });
    }

    let line_spacing_row = adw::SpinRow::with_range(0.8, 2.0, 0.1);
    line_spacing_row.set_title("Line Spacing");
    line_spacing_row.set_digits(1);
    line_spacing_row.set_value(config_store.data.borrow().line_spacing);
    {
        let config_store = config_store.clone();
        let terminal_theme = terminal_theme.clone();
        let workspace = workspace.clone();
        line_spacing_row.connect_value_notify(move |row| {
            let val = (row.value() * 10.0).round() / 10.0;
            config_store.update(|cfg| cfg.line_spacing = val);
            *terminal_theme.borrow_mut() = build_terminal_theme(&config_store.data.borrow());
            workspace.refresh_terminal_views();
        });
    }

    let col_spacing_row = adw::SpinRow::with_range(0.8, 2.0, 0.1);
    col_spacing_row.set_title("Column Spacing");
    col_spacing_row.set_digits(1);
    col_spacing_row.set_value(config_store.data.borrow().column_spacing);
    {
        let config_store = config_store.clone();
        let terminal_theme = terminal_theme.clone();
        let workspace = workspace.clone();
        col_spacing_row.connect_value_notify(move |row| {
            let val = (row.value() * 10.0).round() / 10.0;
            config_store.update(|cfg| cfg.column_spacing = val);
            *terminal_theme.borrow_mut() = build_terminal_theme(&config_store.data.borrow());
            workspace.refresh_terminal_views();
        });
    }

    let blink_text_model = gtk::StringList::new(&["Always", "When Focused", "Never"]);
    let blink_text_idx = match config_store.data.borrow().blinking_text.as_str() {
        "focused" => 1,
        "never" => 2,
        _ => 0,
    };
    let blink_text_row = adw::ComboRow::builder()
        .title("Blinking Text")
        .model(&blink_text_model)
        .selected(blink_text_idx)
        .build();
    {
        let config_store = config_store.clone();
        blink_text_row.connect_selected_notify(move |row| {
            let key = match row.selected() {
                1 => "focused",
                2 => "never",
                _ => "always",
            };
            config_store.update(|cfg| cfg.blinking_text = key.to_string());
        });
    }

    font_group.add(&use_system_font_row);
    font_group.add(&custom_font_row);
    font_group.add(&line_spacing_row);
    font_group.add(&col_spacing_row);
    font_group.add(&blink_text_row);
    appearance_page.add(&font_group);

    let cursor_group = adw::PreferencesGroup::builder().title("Cursor").build();
    let cursor_shape_model = gtk::StringList::new(&["Block", "Beam", "Underline"]);
    let cursor_shape_idx = match config_store.data.borrow().cursor_shape.as_str() {
        "beam" => 1,
        "underline" => 2,
        _ => 0,
    };
    let cursor_shape_row = adw::ComboRow::builder()
        .title("Cursor Shape")
        .model(&cursor_shape_model)
        .selected(cursor_shape_idx)
        .build();
    {
        let config_store = config_store.clone();
        let terminal_theme = terminal_theme.clone();
        let workspace = workspace.clone();
        cursor_shape_row.connect_selected_notify(move |row| {
            let key = match row.selected() {
                1 => "beam",
                2 => "underline",
                _ => "block",
            };
            config_store.update(|cfg| cfg.cursor_shape = key.to_string());
            *terminal_theme.borrow_mut() = build_terminal_theme(&config_store.data.borrow());
            workspace.refresh_terminal_views();
        });
    }

    let cursor_blink_model = gtk::StringList::new(&["Follow System", "On", "Off"]);
    let cursor_blink_idx = match config_store.data.borrow().cursor_blinking.as_str() {
        "on" => 1,
        "off" => 2,
        _ => 0,
    };
    let cursor_blink_row = adw::ComboRow::builder()
        .title("Cursor Blinking")
        .model(&cursor_blink_model)
        .selected(cursor_blink_idx)
        .build();
    {
        let config_store = config_store.clone();
        let terminal_theme = terminal_theme.clone();
        let workspace = workspace.clone();
        cursor_blink_row.connect_selected_notify(move |row| {
            let key = match row.selected() {
                1 => "on",
                2 => "off",
                _ => "system",
            };
            config_store.update(|cfg| cfg.cursor_blinking = key.to_string());
            *terminal_theme.borrow_mut() = build_terminal_theme(&config_store.data.borrow());
            workspace.refresh_terminal_views();
        });
    }
    let cursor_thickness_row = adw::SpinRow::with_range(1.0, 6.0, 1.0);
    cursor_thickness_row.set_title("Cursor Thickness");
    cursor_thickness_row.set_subtitle("For beam and underline cursors, in pixels");
    cursor_thickness_row.set_value(config_store.data.borrow().cursor_thickness.clamp(1, 6) as f64);
    {
        let config_store = config_store.clone();
        let terminal_theme = terminal_theme.clone();
        let workspace = workspace.clone();
        cursor_thickness_row.connect_value_notify(move |row| {
            config_store.update(|cfg| cfg.cursor_thickness = row.value().round() as u32);
            *terminal_theme.borrow_mut() = build_terminal_theme(&config_store.data.borrow());
            workspace.refresh_terminal_views();
        });
    }

    let custom_cursor_color = config_store.data.borrow().cursor_color;
    let cursor_color_switch = adw::SwitchRow::builder()
        .title("Custom Cursor Color")
        .subtitle("Use a custom color instead of the session foreground")
        .active(custom_cursor_color.is_some())
        .build();
    let cursor_color_row = adw::ActionRow::builder()
        .title("Cursor Color")
        .sensitive(custom_cursor_color.is_some())
        .build();
    let color_dialog = gtk::ColorDialog::builder()
        .title("Cursor Color")
        .with_alpha(false)
        .build();
    let color_button = gtk::ColorDialogButton::new(Some(color_dialog));
    color_button.set_valign(gtk::Align::Center);
    let color = custom_cursor_color
        .map(crate::persistence::array_to_rgb)
        .unwrap_or(terminal_theme.borrow().fg);
    color_button.set_rgba(&gtk::gdk::RGBA::new(
        color.0 as f32 / 255.0,
        color.1 as f32 / 255.0,
        color.2 as f32 / 255.0,
        1.0,
    ));
    {
        let config_store = config_store.clone();
        let terminal_theme = terminal_theme.clone();
        let workspace = workspace.clone();
        color_button.connect_rgba_notify(move |button| {
            let color = button.rgba();
            let rgb = [
                (color.red() * 255.0).round() as u8,
                (color.green() * 255.0).round() as u8,
                (color.blue() * 255.0).round() as u8,
            ];
            config_store.update(|cfg| cfg.cursor_color = Some(rgb));
            *terminal_theme.borrow_mut() = build_terminal_theme(&config_store.data.borrow());
            workspace.refresh_terminal_views();
        });
    }
    {
        let config_store = config_store.clone();
        let terminal_theme = terminal_theme.clone();
        let workspace = workspace.clone();
        let color_button = color_button.clone();
        let cursor_color_row = cursor_color_row.clone();
        cursor_color_switch.connect_active_notify(move |row| {
            let active = row.is_active();
            cursor_color_row.set_sensitive(active);
            let color = color_button.rgba();
            let rgb = [
                (color.red() * 255.0).round() as u8,
                (color.green() * 255.0).round() as u8,
                (color.blue() * 255.0).round() as u8,
            ];
            config_store.update(|cfg| cfg.cursor_color = active.then_some(rgb));
            *terminal_theme.borrow_mut() = build_terminal_theme(&config_store.data.borrow());
            workspace.refresh_terminal_views();
        });
    }
    cursor_color_row.add_suffix(&color_button);
    cursor_group.add(&cursor_shape_row);
    cursor_group.add(&cursor_blink_row);
    cursor_group.add(&cursor_thickness_row);
    cursor_group.add(&cursor_color_switch);
    cursor_group.add(&cursor_color_row);
    appearance_page.add(&cursor_group);

    let theme_group = adw::PreferencesGroup::builder()
        .title("Theme &amp; Scale")
        .description("Color scheme and interface zoom")
        .build();

    let style_manager = adw::StyleManager::default();
    let scheme_model = gtk::StringList::new(&["Follow System", "Light", "Dark"]);
    let current_scheme_idx = match style_manager.color_scheme() {
        adw::ColorScheme::ForceLight => 1,
        adw::ColorScheme::ForceDark => 2,
        _ => 0,
    };
    let scheme_row = adw::ComboRow::builder()
        .title("Color Scheme")
        .subtitle("Matches system style or forces light/dark")
        .model(&scheme_model)
        .selected(current_scheme_idx)
        .build();
    {
        let config_store = config_store.clone();
        let style_manager = style_manager.clone();
        scheme_row.connect_selected_notify(move |row| {
            let (scheme, key) = match row.selected() {
                1 => (adw::ColorScheme::ForceLight, "light"),
                2 => (adw::ColorScheme::ForceDark, "dark"),
                _ => (adw::ColorScheme::Default, "system"),
            };
            style_manager.set_color_scheme(scheme);
            config_store.update(|cfg| cfg.color_scheme = key.to_string());
        });
    }

    let zoom_row = adw::SpinRow::with_range(50.0, 200.0, 10.0);
    zoom_row.set_title("Zoom Level");
    zoom_row.set_subtitle("Preview and terminal scale (%)");
    zoom_row.set_value(zoom_percent.get() as f64);
    {
        let zoom_percent = zoom_percent.clone();
        let zoom_labels = zoom_labels.to_vec();
        let zoom_provider = zoom_provider.clone();
        let terminal_theme = terminal_theme.clone();
        let workspace = workspace.clone();
        let config_store = config_store.clone();
        zoom_row.connect_value_notify(move |row| {
            let val = (row.value().round() as u32).clamp(50, 200);
            zoom_percent.set(val);
            for label in &zoom_labels {
                label.set_text(&format!("{val}%"));
            }
            config_store.update(|cfg| cfg.zoom_percent = val);
            let cfg = config_store.data.borrow();
            update_zoom_css(&zoom_provider, &cfg);
            *terminal_theme.borrow_mut() = build_terminal_theme(&cfg);
            workspace.refresh_terminal_views();
        });
    }
    theme_group.add(&scheme_row);
    theme_group.add(&zoom_row);
    appearance_page.add(&theme_group);

    let chrome_group = adw::PreferencesGroup::builder()
        .title("Chrome &amp; Layout")
        .description("Window appearance and sidebar behavior")
        .build();
    let expanded_sidebar_row = adw::SwitchRow::builder()
        .title("Expanded Sidebar")
        .subtitle(if compact_supported.get() {
            "Show workspace names and session titles in the rail"
        } else {
            "Compact mode unsupported while other GNOME window buttons are enabled"
        })
        .active(sidebar_mode.get() || !compact_supported.get())
        .sensitive(compact_supported.get())
        .build();
    {
        let split = split.clone();
        let sidebar = clone_sidebar_parts(sidebar);
        let sidebar_mode = sidebar_mode.clone();
        let compact_supported = compact_supported.clone();
        let viewport_tier = viewport_tier.clone();
        let smooth_sidebar = smooth_sidebar.clone();
        let config_store = config_store.clone();
        expanded_sidebar_row.connect_active_notify(move |row| {
            if !compact_supported.get() {
                return;
            }
            let active = row.is_active();
            if sidebar_mode.get() != active {
                sidebar_mode.set(active);
                if viewport_tier.get() == ViewportTier::Wide {
                    set_sidebar_mode(&split, &sidebar, active, smooth_sidebar.get());
                }
                config_store.update(|cfg| cfg.sidebar_expanded = active);
            }
        });
    }
    {
        let settings = gtk::Settings::default().expect("GTK settings unavailable");
        let row = expanded_sidebar_row.clone();
        let sidebar_mode = sidebar_mode.clone();
        let handler = settings.connect_gtk_decoration_layout_notify(move |settings| {
            let supported = compact_sidebar_supported(settings.gtk_decoration_layout().as_deref());
            row.set_sensitive(supported);
            row.set_subtitle(if supported {
                "Show workspace names and session titles in the rail"
            } else {
                "Compact mode unsupported while other GNOME window buttons are enabled"
            });
            row.set_active(sidebar_mode.get() || !supported);
        });
        let handler = RefCell::new(Some(handler));
        dialog.connect_closed(move |_| {
            if let Some(handler) = handler.borrow_mut().take() {
                settings.disconnect(handler);
            }
        });
    }

    let sync_bg = adw::SwitchRow::builder()
        .title("Sync Header with Session Background")
        .subtitle("Adapt the header and contrasted sidebar to the active session")
        .active(sync_header_bg.get())
        .build();
    {
        let sync_header_bg = sync_header_bg.clone();
        let config_store = config_store.clone();
        let workspace = workspace.clone();
        sync_bg.connect_active_notify(move |row| {
            let active = row.is_active();
            sync_header_bg.set(active);
            config_store.update(|cfg| cfg.sync_header_bg = active);
            workspace.refresh_active_chrome();
        });
    }

    let sidebar_contrast = adw::SwitchRow::builder()
        .title("Sidebar Contrast")
        .subtitle("Tint the sidebar to distinguish it from the terminal")
        .active(config_store.data.borrow().sidebar_contrast)
        .build();
    {
        let config_store = config_store.clone();
        let workspace = workspace.clone();
        sidebar_contrast.connect_active_notify(move |row| {
            let active = row.is_active();
            config_store.update(|cfg| cfg.sidebar_contrast = active);
            workspace.set_sidebar_contrast(active);
        });
    }

    let smooth_anim = adw::SwitchRow::builder()
        .title("Smooth Sidebar Transitions")
        .subtitle("Animate compact/expanded rail width changes")
        .active(smooth_sidebar.get())
        .build();
    {
        let smooth_sidebar = smooth_sidebar.clone();
        let config_store = config_store.clone();
        smooth_anim.connect_active_notify(move |row| {
            let active = row.is_active();
            smooth_sidebar.set(active);
            config_store.update(|cfg| cfg.smooth_sidebar = active);
        });
    }

    let wrap_resize_row = adw::SwitchRow::builder()
        .title("Wrap Lines on Resize")
        .subtitle("Reflow long lines when resizing, or scroll horizontally when off")
        .active(config_store.data.borrow().wrap_on_resize)
        .build();
    {
        let config_store = config_store.clone();
        let terminal_theme = terminal_theme.clone();
        let workspace = workspace.clone();
        wrap_resize_row.connect_active_notify(move |row| {
            let active = row.is_active();
            config_store.update(|cfg| cfg.wrap_on_resize = active);
            *terminal_theme.borrow_mut() = build_terminal_theme(&config_store.data.borrow());
            workspace.refresh_terminal_views();
        });
    }
    let overlay_row = adw::SwitchRow::builder()
        .title("Titlebar Overlay Mode")
        .subtitle("Let the terminal extend to the top edge of the content pane")
        .active(overlay_titlebar.get())
        .build();
    {
        let overlay_titlebar = overlay_titlebar.clone();
        let content_overlay = content_overlay.clone();
        let content_toolbar = content_toolbar.clone();
        let content_header = content_header.clone();
        let content_title = content_title.clone();
        let narrow_reveal_button = narrow_reveal_button.clone();
        let viewport_tier = viewport_tier.clone();
        let config_store = config_store.clone();
        overlay_row.connect_active_notify(move |row| {
            let active = row.is_active();
            if overlay_titlebar.get() != active {
                overlay_titlebar.set(active);
                apply_titlebar_overlay(
                    &content_overlay,
                    &content_toolbar,
                    &content_header,
                    &content_title,
                    &narrow_reveal_button,
                    active && viewport_tier.get() != ViewportTier::Narrow,
                );
                config_store.update(|cfg| cfg.overlay_titlebar = active);
            }
        });
    }

    chrome_group.add(&expanded_sidebar_row);
    chrome_group.add(&overlay_row);
    chrome_group.add(&sync_bg);
    chrome_group.add(&sidebar_contrast);
    chrome_group.add(&smooth_anim);
    chrome_group.add(&wrap_resize_row);
    appearance_page.add(&chrome_group);

    let workspace_page = build_workspace_page(
        window,
        &dialog,
        config_store,
        cwd_memory_mode,
        default_cwd,
        restore_scrollback,
        terminal_theme,
        workspace,
    );

    dialog.add(&appearance_page);
    dialog.add(&workspace_page);
    dialog.present(Some(window));
}
