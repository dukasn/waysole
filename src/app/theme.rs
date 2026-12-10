use super::*;

pub(super) fn build_terminal_theme(config: &AppConfig) -> TerminalTheme {
    let palette = find_palette(&config.palette);
    TerminalTheme {
        fg: palette.fg,
        bg: palette.bg,
        swatches: palette.swatches,
        ansi_colors: palette.ansi_colors,
        font_desc: if config.use_system_font {
            "Monospace 11".to_string()
        } else {
            config.custom_font.clone()
        },
        zoom_percent: config.zoom_percent.clamp(50, 200),
        line_spacing: config.line_spacing,
        column_spacing: config.column_spacing,
        cursor_shape: config.cursor_shape.clone(),
        cursor_blinking: config.cursor_blinking.clone(),
        cursor_color: config.cursor_color.map(crate::persistence::array_to_rgb),
        cursor_thickness: config.cursor_thickness.clamp(1, 6),
        wrap_on_resize: config.wrap_on_resize,
        max_scrollback: config.scrollback_lines,
        scroll_past_end: config.scroll_past_end,
    }
}

pub(super) fn make_palette_grid(
    active_palette: &Rc<RefCell<String>>,
    terminal_theme: &Rc<RefCell<TerminalTheme>>,
    config_store: &ConfigStore,
    workspace: &WorkspaceController,
) -> gtk::FlowBox {
    let current_id = active_palette.borrow().clone();
    let active_palette = active_palette.clone();
    let terminal_theme = terminal_theme.clone();
    let config_store = config_store.clone();
    let workspace = workspace.clone();
    crate::palette_picker::make_palette_grid(Some(&current_id), move |palette_id| {
        *active_palette.borrow_mut() = palette_id.to_string();
        config_store.update(|cfg| cfg.palette = palette_id.to_string());
        *terminal_theme.borrow_mut() = build_terminal_theme(&config_store.data.borrow());
        workspace.clear_active_bg_override();
        workspace.refresh_active_chrome();
    })
}

pub(super) fn install_zoom_css(config: &AppConfig) -> gtk::CssProvider {
    let provider = gtk::CssProvider::new();
    update_zoom_css(&provider, config);
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
    provider
}

pub(super) fn update_zoom_css(provider: &gtk::CssProvider, config: &AppConfig) {
    let scale = config.zoom_percent.clamp(50, 200) as f64 / 100.0;
    let pt = 10.5 * scale;
    let title_pt = 22.0 * scale;
    let font_rule = if config.use_system_font {
        String::new()
    } else {
        let family = gtk::pango::FontDescription::from_string(&config.custom_font)
            .family()
            .map(|f| f.to_string())
            .unwrap_or_else(|| "monospace".to_string());
        format!("font-family: \"{}\", monospace;", family.replace('"', ""))
    };
    let css = format!(
        r#"
        .terminal-session {{
            font-size: {pt:.1}pt;
            {font_rule}
        }}

        .terminal-session .title-1 {{
            font-size: {title_pt:.1}pt;
        }}
        "#
    );
    provider.load_from_data(&css);
}

pub(super) fn install_palette_css() -> gtk::CssProvider {
    let provider = gtk::CssProvider::new();
    update_palette_css(&provider);
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
    provider
}

fn update_palette_css(provider: &gtk::CssProvider) {
    let mut css = String::from(
        r#"
        .palette-card {
            padding: 10px;
            border-radius: 12px;
            border: 2px solid color-mix(in srgb, @window_fg_color 12%, transparent);
            transition: border-color 140ms ease;
        }
        .palette-card:checked {
            border-color: @accent_bg_color;
        }
        .palette-check {
            min-width: 18px;
            min-height: 18px;
            border-radius: 99px;
            background-color: @accent_bg_color;
            color: @accent_fg_color;
            padding: 2px;
        }
        .palette-sample {
            font-size: 11px;
            opacity: 0.92;
        }
        .palette-pill {
            min-height: 10px;
            border-radius: 4px;
        }
        "#,
    );
    for palette in &PALETTES {
        let bg = palette.bg.css();
        let fg = palette.fg.css();
        css.push_str(&format!(
            ".palette-card-{} {{ background-color: {bg}; color: {fg}; }}\n",
            palette.id
        ));
        for (idx, swatch) in palette.swatches.iter().enumerate() {
            css.push_str(&format!(
                ".palette-swatch-{}-{idx} {{ background-color: {}; }}\n",
                palette.id,
                swatch.css()
            ));
        }
    }
    provider.load_from_data(&css);
}

pub(crate) fn install_session_css() -> gtk::CssProvider {
    let provider = gtk::CssProvider::new();
    update_session_css(&provider, Rgb(25, 26, 31), Rgb(25, 26, 31), true);
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
    provider
}

pub(super) fn update_session_css(
    provider: &gtk::CssProvider,
    background: Rgb,
    sidebar_background: Rgb,
    sidebar_contrast: bool,
) {
    let foreground = background.foreground();
    let background = background.css();
    let sidebar_foreground = sidebar_background.foreground();
    let sidebar_background = sidebar_background.css();
    let sidebar_fill = if sidebar_contrast {
        format!("color-mix(in srgb, {sidebar_foreground} 5%, {sidebar_background})")
    } else {
        sidebar_background.clone()
    };
    let sidebar_border = if sidebar_contrast {
        format!("color-mix(in srgb, {sidebar_foreground} 9%, {sidebar_background})")
    } else {
        "transparent".to_string()
    };
    let css = format!(
        r#"
        .terminal-content-pane,
        .terminal-content-pane headerbar.flat,
        .terminal-session {{
            background-color: {background};
            color: {foreground};
            box-shadow: none;
            transition: background-color 180ms ease, color 180ms ease;
        }}

        .terminal-content-overlay headerbar.overlay-header {{
            background-color: transparent;
            background-image: none;
            color: {foreground};
            box-shadow: none;
        }}

        .terminal-content-overlay headerbar.overlay-header menubutton,
        .terminal-content-overlay headerbar.overlay-header windowcontrols button,
        .terminal-content-overlay button.overlay-sidebar-button {{
            background-color: color-mix(in srgb, {background} 72%, transparent);
            border-radius: 99px;
        }}

        .terminal-content-overlay:backdrop headerbar.overlay-header,
        .terminal-content-overlay:backdrop button.overlay-sidebar-button {{
            color: color-mix(in srgb, {foreground} 55%, transparent);
        }}

        .terminal-sidebar-pane {{
            background-color: {sidebar_fill};
            color: {sidebar_foreground};
            border-right: 1px solid {sidebar_border};
            transition: background-color {SIDEBAR_TRANSITION_DURATION_MS}ms ease, color {SIDEBAR_TRANSITION_DURATION_MS}ms ease;
        }}

        .terminal-sidebar-pane.sidebar-at-end {{
            border-right: 0;
            border-left: 1px solid {sidebar_border};
        }}

        .terminal-sidebar-pane:backdrop {{
            color: color-mix(in srgb, {sidebar_foreground} 55%, transparent);
        }}

        headerbar.sidebar-rail-header {{
            padding-left: 0;
            padding-right: 0;
        }}

        .sidebar-rail-control,
        headerbar button.image-button.sidebar-rail-control,
        .compact-session-rail button {{
            min-width: {SIDEBAR_CONTROL_SIZE}px;
            min-height: {SIDEBAR_CONTROL_SIZE}px;
            padding: 0;
            border-radius: {SIDEBAR_CONTROL_RADIUS}px;
        }}

        .compact-session-rail button:checked,
        .workspace-pill:checked {{
            background-color: color-mix(in srgb, {sidebar_foreground} 15%, transparent);
        }}

        .workspace-pill {{
            min-width: {SIDEBAR_CONTROL_SIZE}px;
            min-height: {SIDEBAR_CONTROL_SIZE}px;
            padding: 0;
            border-radius: {SIDEBAR_CONTROL_RADIUS}px;
        }}

        .session-close-button {{
            min-width: {SIDEBAR_SESSION_CLOSE_SIZE}px;
            min-height: {SIDEBAR_SESSION_CLOSE_SIZE}px;
            padding: 0;
            opacity: 0;
            transition: opacity {SIDEBAR_CLOSE_TRANSITION_DURATION_MS}ms ease;
        }}

        .navigation-sidebar row {{
            min-height: {SIDEBAR_SESSION_ROW_HEIGHT}px;
            padding: 0;
            border-radius: {SIDEBAR_CONTROL_RADIUS}px;
            margin: {SIDEBAR_SESSION_ROW_VERTICAL_MARGIN}px {SIDEBAR_SESSION_ROW_HORIZONTAL_INSET}px;
            transition: background-color {SIDEBAR_ROW_TRANSITION_DURATION_MS}ms ease;
        }}

        .navigation-sidebar row > box.header {{
            min-height: {SIDEBAR_SESSION_ROW_HEIGHT}px;
            margin-left: {SIDEBAR_SESSION_CONTENT_START_INSET}px;
            margin-right: {SIDEBAR_SESSION_CONTENT_END_INSET}px;
            padding: 0;
        }}

        .navigation-sidebar row:selected {{
            background-color: color-mix(in srgb, {sidebar_foreground} 13%, transparent);
        }}

        .navigation-sidebar row.tab-group-row,
        .navigation-sidebar row.tab-group-row:hover,
        .navigation-sidebar row.tab-group-row:selected {{
            min-height: 0;
            margin: 0;
            padding: 0;
            background: transparent;
            box-shadow: none;
        }}

        .tab-group-boxed {{
            margin: 3px {SIDEBAR_SESSION_ROW_HORIZONTAL_INSET}px;
            border-radius: {SIDEBAR_TAB_GROUP_RADIUS}px;
            background-color: color-mix(in srgb, {sidebar_foreground} 6.5%, transparent);
        }}

        .tab-group-members {{
            background: transparent;
            margin: 0;
            padding: 0;
        }}

        .tab-group-members row {{
            min-height: {SIDEBAR_TAB_GROUP_ROW_HEIGHT}px;
            margin: 0;
            padding: 0;
            border-radius: 0;
            background: transparent;
            transition: background-color {SIDEBAR_ROW_TRANSITION_DURATION_MS}ms ease;
        }}

        .tab-group-members row > box.header {{
            min-height: {SIDEBAR_TAB_GROUP_ROW_HEIGHT}px;
            margin-left: {SIDEBAR_SESSION_CONTENT_START_INSET}px;
            margin-right: 6px;
        }}

        .tab-group-members row + row {{
            border-top: 1px solid color-mix(in srgb, {sidebar_foreground} 8%, transparent);
        }}

        .tab-group-members row:hover {{
            background-color: color-mix(in srgb, {sidebar_foreground} 7.5%, transparent);
        }}

        .tab-group-members row:selected,
        .tab-group-members row.focused-pane {{
            background-color: color-mix(in srgb, {sidebar_foreground} 13%, transparent);
        }}

        .pane-focus-dot {{
            min-width: 6px;
            min-height: 6px;
            border-radius: 99px;
            background-color: @accent_color;
        }}

        .compact-tab-group {{
            padding: 2px;
            border-radius: 10px;
            background-color: color-mix(in srgb, {sidebar_foreground} 6.5%, transparent);
        }}

        .tile-drop-preview {{
            background-color: color-mix(in srgb, @accent_bg_color 25%, transparent);
            border: 2px solid @accent_bg_color;
        }}

        .navigation-sidebar row:hover .session-close-button,
        .navigation-sidebar row:selected .session-close-button {{
            opacity: 0.7;
        }}

        .tab-group-members row:selected:not(:hover) .session-close-button {{
            opacity: 0;
        }}

        .tab-group-members row:hover .session-close-button {{
            opacity: 0.7;
        }}

        .navigation-sidebar row .session-close-button:hover,
        .tab-group-members row .session-close-button:hover {{
            opacity: 1.0;
        }}

        .new-session-button {{
            min-height: {SIDEBAR_SESSION_ROW_HEIGHT}px;
            padding: 0 {SIDEBAR_SESSION_CONTENT_START_INSET}px;
            margin: {SIDEBAR_SESSION_ROW_VERTICAL_MARGIN}px {SIDEBAR_SESSION_ROW_HORIZONTAL_INSET}px;
            border-radius: {SIDEBAR_CONTROL_RADIUS}px;
        }}

        .session-index-badge {{
            font-size: 10px;
            font-weight: 600;
            padding: 1px 5px;
            border-radius: 5px;
            background-color: color-mix(in srgb, {sidebar_foreground} 8%, transparent);
            color: color-mix(in srgb, {sidebar_foreground} 65%, transparent);
        }}

        .pinned-session-area {{
            border-radius: {SIDEBAR_PINNED_TILE_RADIUS}px;
            transition: background-color {SIDEBAR_ROW_TRANSITION_DURATION_MS}ms ease;
        }}

        .pinned-session-area.drop-target {{
            background-color: color-mix(in srgb, @accent_bg_color 18%, transparent);
        }}

        .pinned-session-empty {{
            min-height: {SIDEBAR_PINNED_TILE_SIZE}px;
            margin: {SIDEBAR_PINNED_TOP_INSET}px {SIDEBAR_CONTENT_INSET}px {SIDEBAR_PINNED_BOTTOM_INSET}px;
            border: 1px dashed color-mix(in srgb, {sidebar_foreground} 30%, transparent);
            border-radius: {SIDEBAR_PINNED_TILE_RADIUS}px;
        }}

        .pinned-session-tile {{
            min-width: {SIDEBAR_PINNED_TILE_SIZE}px;
            min-height: {SIDEBAR_PINNED_TILE_SIZE}px;
            padding: 0;
            border-radius: {SIDEBAR_PINNED_TILE_RADIUS}px;
            background-color: color-mix(in srgb, {sidebar_foreground} 6%, transparent);
            transition: background-color {SIDEBAR_ROW_TRANSITION_DURATION_MS}ms ease;
        }}

        .pinned-session-tiles > flowboxchild,
        .pinned-session-tiles > flowboxchild:hover {{
            background: transparent;
            box-shadow: none;
        }}

        .pinned-session-tile:hover {{
            background-color: color-mix(in srgb, {sidebar_foreground} 11%, transparent);
        }}

        .pinned-session-tile:checked {{
            background-color: color-mix(in srgb, {sidebar_foreground} 16%, transparent);
        }}

        .workspace-overview,
        .workspace-overview headerbar.flat {{
            background-color: @window_bg_color;
            color: @window_fg_color;
        }}

        .workspace-overview-section {{
            padding: {WORKSPACE_OVERVIEW_SECTION_PADDING}px;
            border-bottom: 1px solid color-mix(in srgb, @window_fg_color 10%, transparent);
            transition: background-color 150ms ease;
        }}

        .workspace-overview-section.drop-target {{
            background-color: color-mix(in srgb, @accent_bg_color 8%, transparent);
            border-radius: 12px;
        }}

        .workspace-session-tiles > flowboxchild,
        .workspace-session-tiles > flowboxchild:hover {{
            background: transparent;
            box-shadow: none;
        }}

        .workspace-session-card.active-session {{
            border-color: @accent_color;
            box-shadow: 0 0 0 {WORKSPACE_OVERVIEW_ACTIVE_RING_WIDTH}px color-mix(in srgb, @accent_color 72%, transparent);
        }}

        .workspace-session-card {{
            transition: box-shadow 140ms ease;
        }}

        .workspace-session-card:hover {{
            box-shadow: 0 0 0 {WORKSPACE_OVERVIEW_HOVER_HIGHLIGHT_SPREAD}px color-mix(in srgb, @window_fg_color 9%, transparent);
        }}

        .workspace-session-card.active-session:hover {{
            box-shadow: 0 0 0 {WORKSPACE_OVERVIEW_ACTIVE_RING_WIDTH}px color-mix(in srgb, @accent_color 72%, transparent), 0 0 0 {WORKSPACE_OVERVIEW_HOVER_HIGHLIGHT_SPREAD}px color-mix(in srgb, @window_fg_color 9%, transparent);
        }}

        .workspace-session-card .workspace-session-heading:hover {{
            background-color: transparent;
        }}

        .workspace-session-heading {{
            min-height: {WORKSPACE_OVERVIEW_SESSION_HEADER_HEIGHT}px;
        }}

        .workspace-session-open,
        .workspace-session-open:hover,
        .workspace-session-open:active {{
            padding: 0;
            border: none;
            background: transparent;
            box-shadow: none;
        }}

        .workspace-session-open:focus-visible {{
            outline: 2px solid @accent_color;
            outline-offset: -2px;
        }}

        .workspace-session-preview {{
            font-size: 0.82em;
        }}

        .workspace-session-drag-preview {{
            padding: 8px 12px;
            border: 1px solid color-mix(in srgb, @accent_color 55%, transparent);
            border-radius: 10px;
            background-color: @popover_bg_color;
            color: @popover_fg_color;
            box-shadow: 0 3px 8px color-mix(in srgb, black 22%, transparent);
        }}

        .workspace-new-session-tile {{
            border: 1px dashed color-mix(in srgb, @window_fg_color 22%, transparent);
            background: transparent;
        }}

        .workspace-new-session-tile:hover,
        .workspace-create-section:hover {{
            background-color: color-mix(in srgb, @window_fg_color 5%, transparent);
        }}

        .workspace-create-section.drop-target {{
            background-color: transparent;
            border-color: @accent_color;
            box-shadow: none;
        }}

        .workspace-create-section {{
            background: transparent;
        }}

        .workspace-create-drop-target {{
            border: 1px dashed color-mix(in srgb, @window_fg_color 22%, transparent);
            box-shadow: none;
        }}

        .theme-swatch {{
            min-width: 44px;
            min-height: 44px;
            padding: 0;
            border-radius: 50%;
            background: transparent;
            border: 2px solid color-mix(in srgb, @window_fg_color 15%, transparent);
            transition: border-color 140ms ease, box-shadow 140ms ease;
        }}

        .theme-swatch:checked {{
            border-color: @accent_bg_color;
            box-shadow: 0 0 0 1px @accent_bg_color;
        }}

        .theme-check {{
            min-width: 18px;
            min-height: 18px;
            border-radius: 99px;
            background-color: @accent_bg_color;
            color: @accent_fg_color;
            padding: 2px;
        }}

        .zoom-percent-label {{
            font-weight: 500;
        }}

        "#
    );
    provider.load_from_data(&css);
}
