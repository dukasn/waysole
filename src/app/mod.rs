use crate::color::Rgb;
use crate::palette::{PALETTES, find_palette};
use crate::persistence::{AppConfig, SavedWorkspaceState};
use crate::session::TerminalTheme;
use crate::ui_tokens::*;
use crate::workspace::{TileEdge, WorkspaceController, WorkspaceUi};
use adw::prelude::*;
use gtk::gio;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

mod dialogs;
mod menu;
mod preferences;
mod sidebar;
mod theme;

use dialogs::{apply_titlebar_overlay, show_about_dialog, show_shortcuts_dialog};
use menu::make_primary_menu_button;
use preferences::show_preferences_dialog;
use sidebar::{
    SidebarParts, ViewportTier, clone_sidebar_parts, configure_rail_control, make_sidebar,
    set_sidebar_mode, sync_responsive_sidebar,
};
pub(crate) use theme::install_session_css;
use theme::{
    build_terminal_theme, install_palette_css, install_zoom_css, make_palette_grid,
    update_session_css, update_zoom_css,
};

const APP_ID: &str = "io.github.waysole.Waysole";
const ICON_RESOURCE_PATH: &str = "/io/github/waysole/Waysole/icons";

fn window_button_side(layout: Option<&str>) -> gtk::PackType {
    let Some((start, end)) = layout.and_then(|value| value.split_once(':')) else {
        return gtk::PackType::End;
    };
    if start.split(',').any(|button| button.trim() == "close") {
        gtk::PackType::Start
    } else if end.split(',').any(|button| button.trim() == "close") {
        gtk::PackType::End
    } else if !start.trim().is_empty() && end.trim().is_empty() {
        gtk::PackType::Start
    } else {
        gtk::PackType::End
    }
}

fn compact_sidebar_supported(layout: Option<&str>) -> bool {
    // GNOME can report appmenu:close even when Close is the only rendered button.
    layout.is_none_or(|layout| {
        layout
            .split([':', ','])
            .map(str::trim)
            .all(|button| button.is_empty() || button == "close" || button == "appmenu")
    })
}

fn register_app_icon() {
    static REGISTER: std::sync::Once = std::sync::Once::new();
    REGISTER.call_once(|| {
        gio::resources_register_include!("waysole.gresource")
            .expect("failed to register application artwork");
        let display = gtk::gdk::Display::default().expect("GTK display unavailable");
        gtk::IconTheme::for_display(&display).add_resource_path(ICON_RESOURCE_PATH);
    });
}

#[derive(Clone)]
struct ConfigStore {
    data: Rc<RefCell<AppConfig>>,
    save_scheduled: Rc<Cell<bool>>,
}

impl ConfigStore {
    fn load() -> Self {
        Self {
            data: Rc::new(RefCell::new(AppConfig::load())),
            save_scheduled: Rc::new(Cell::new(false)),
        }
    }

    fn update(&self, mutate: impl FnOnce(&mut AppConfig)) {
        mutate(&mut self.data.borrow_mut());
        if self.save_scheduled.replace(true) {
            return;
        }
        let store = self.clone();
        gtk::glib::timeout_add_local_once(Duration::from_millis(300), move || {
            store.save_now();
        });
    }

    fn save_now(&self) {
        self.save_scheduled.set(false);
        self.data.borrow().save();
    }
}

pub fn run() -> gtk::glib::ExitCode {
    let isolated = [
        "WAYSOLE_CONFIG_DIR",
        "WAYSOLE_STATE_DIR",
        "WAYSOLE_NON_UNIQUE",
    ]
    .iter()
    .any(|var| std::env::var_os(var).is_some_and(|val| !val.is_empty()));
    let mut builder = adw::Application::builder().application_id(APP_ID);
    if isolated {
        builder = builder.flags(gio::ApplicationFlags::NON_UNIQUE);
    }
    let app = builder.build();
    app.connect_activate(build_window);
    app.run()
}

fn make_overview_toolbar() -> adw::ToolbarView {
    let toolbar = adw::ToolbarView::new();
    toolbar.add_css_class("workspace-overview");
    toolbar
}

fn build_window(app: &adw::Application) {
    register_app_icon();
    gtk::Window::set_default_icon_name(APP_ID);
    let config_store = ConfigStore::load();
    let initial_config = config_store.data.borrow().clone();

    let style_manager = adw::StyleManager::default();
    style_manager.set_color_scheme(match initial_config.color_scheme.as_str() {
        "light" => adw::ColorScheme::ForceLight,
        "dark" => adw::ColorScheme::ForceDark,
        _ => adw::ColorScheme::Default,
    });

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Waysole")
        .default_width(initial_config.window_width.max(480))
        .default_height(initial_config.window_height.max(360))
        .build();

    let split = adw::OverlaySplitView::new();
    split.set_show_sidebar(true);
    split.set_sidebar_width_fraction(SIDEBAR_EXPANDED_WIDTH_FRACTION);
    split.set_min_sidebar_width(SIDEBAR_EXPANDED_MIN_WIDTH as f64);
    split.set_max_sidebar_width(SIDEBAR_EXPANDED_MAX_WIDTH as f64);

    let sidebar = make_sidebar();
    split.set_sidebar(Some(&sidebar.toolbar));
    let settings = gtk::Settings::default().expect("GTK settings unavailable");
    let compact_supported = Rc::new(Cell::new(compact_sidebar_supported(
        settings.gtk_decoration_layout().as_deref(),
    )));
    let toggle_sidebar = gio::SimpleAction::new("toggle-sidebar", None);
    toggle_sidebar.set_enabled(compact_supported.get());

    let sidebar_mode = Rc::new(Cell::new(initial_config.sidebar_expanded));
    let overlay_titlebar = Rc::new(Cell::new(initial_config.overlay_titlebar));
    let sync_header_bg = Rc::new(Cell::new(initial_config.sync_header_bg));
    let smooth_sidebar = Rc::new(Cell::new(initial_config.smooth_sidebar));
    let active_palette = Rc::new(RefCell::new(initial_config.palette.clone()));
    let default_cwd = Rc::new(RefCell::new(initial_config.default_cwd.clone()));
    let cwd_memory_mode = Rc::new(Cell::new(initial_config.cwd_memory_mode));
    let restore_scrollback = Rc::new(Cell::new(initial_config.restore_scrollback));
    let zoom_percent = Rc::new(Cell::new(initial_config.zoom_percent.clamp(50, 200)));
    if !initial_config.sidebar_expanded && compact_supported.get() {
        set_sidebar_mode(&split, &sidebar, false, false);
    }

    let content_toolbar = adw::ToolbarView::new();
    content_toolbar.add_css_class("terminal-content-pane");
    let zoom_labels: Vec<_> = (0..3)
        .map(|_| gtk::Label::new(Some(&format!("{}%", zoom_percent.get()))))
        .collect();
    let content_header = adw::HeaderBar::new();
    content_header.add_css_class("flat");
    content_header.set_show_start_title_buttons(false);
    content_header.set_show_end_title_buttons(false);
    let narrow_reveal_button = gtk::Button::from_icon_name("sidebar-show-symbolic");
    configure_rail_control(&narrow_reveal_button);
    narrow_reveal_button.set_action_name(Some("win.toggle-sidebar"));
    narrow_reveal_button.set_tooltip_text(Some("Show sessions (Ctrl+Shift+B)"));
    narrow_reveal_button.set_visible(false);
    let content_title = adw::WindowTitle::new("Waysole", "");
    content_header.set_title_widget(Some(&content_title));
    let expanded_menu_button = make_primary_menu_button(&zoom_labels[0], &config_store);
    sidebar.expanded_menu_slot.append(&expanded_menu_button);
    let compact_menu_button = make_primary_menu_button(&zoom_labels[1], &config_store);
    configure_rail_control(&compact_menu_button);
    sidebar.compact_menu_slot.append(&compact_menu_button);
    let content_menu_button = make_primary_menu_button(&zoom_labels[2], &config_store);
    content_menu_button.set_visible(false);
    content_header.pack_end(&content_menu_button);
    let sync_window_chrome = {
        let split = split.clone();
        let sidebar = clone_sidebar_parts(&sidebar);
        let content_header = content_header.clone();
        let content_menu_button = content_menu_button.clone();
        let narrow_reveal_button = narrow_reveal_button.clone();
        let compact_supported = compact_supported.clone();
        let toggle_sidebar = toggle_sidebar.clone();
        let settings_for_update = settings.clone();
        let update = Rc::new(move |narrow: bool| {
            let layout = settings_for_update.gtk_decoration_layout();
            let side = window_button_side(layout.as_deref());
            let supported = compact_sidebar_supported(layout.as_deref());
            compact_supported.set(supported);
            toggle_sidebar.set_enabled(supported || narrow);
            split.set_sidebar_position(side);
            if side == gtk::PackType::End {
                sidebar.toolbar.add_css_class("sidebar-at-end");
            } else {
                sidebar.toolbar.remove_css_class("sidebar-at-end");
            }
            sidebar.expanded_header.remove(&sidebar.expanded_menu_slot);
            if side == gtk::PackType::Start {
                sidebar
                    .expanded_header
                    .pack_start(&sidebar.expanded_menu_slot);
            } else {
                sidebar
                    .expanded_header
                    .pack_end(&sidebar.expanded_menu_slot);
            }
            sidebar
                .expanded_header
                .set_show_start_title_buttons(!narrow);
            sidebar.expanded_header.set_show_end_title_buttons(!narrow);
            sidebar.compact_window_controls.set_side(side);
            sidebar
                .compact_window_controls
                .set_visible(layout.as_deref().is_none_or(|layout| {
                    layout
                        .split([':', ','])
                        .any(|button| button.trim() == "close")
                }));
            sidebar.compact_window_controls.set_decoration_layout(Some(
                if side == gtk::PackType::Start {
                    "close:"
                } else {
                    ":close"
                },
            ));
            content_header.set_show_start_title_buttons(narrow);
            content_header.set_show_end_title_buttons(narrow);
            content_menu_button.set_visible(narrow);
            if narrow_reveal_button.parent().as_ref() == Some(content_header.upcast_ref()) {
                content_header.remove(&narrow_reveal_button);
                if side == gtk::PackType::Start {
                    content_header.pack_start(&narrow_reveal_button);
                } else {
                    content_header.pack_end(&narrow_reveal_button);
                }
            }
        });
        update(false);
        update
    };
    content_toolbar.add_top_bar(&content_header);
    let content_overlay = gtk::Overlay::new();
    content_overlay.add_css_class("terminal-content-overlay");
    content_overlay.set_child(Some(&content_toolbar));
    apply_titlebar_overlay(
        &content_overlay,
        &content_toolbar,
        &content_header,
        &content_title,
        &narrow_reveal_button,
        overlay_titlebar.get(),
    );

    let tab_view = adw::TabView::new();
    let empty_action = gtk::Button::with_label("New Session");
    empty_action.add_css_class("pill");
    empty_action.add_css_class("suggested-action");
    empty_action.set_halign(gtk::Align::Center);
    empty_action.set_action_name(Some("win.new-session"));

    let empty_status = adw::StatusPage::builder()
        .icon_name("utilities-terminal-symbolic")
        .title("No Open Sessions")
        .description(
            "Create a new session (Ctrl+Shift+T) or move one here from Workspace Overview.",
        )
        .child(&empty_action)
        .build();

    let content_view_stack = gtk::Stack::new();
    content_view_stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    content_view_stack.set_transition_duration(150);
    content_view_stack.set_vexpand(true);
    content_view_stack.add_named(&tab_view, Some("tabs"));
    content_view_stack.add_named(&empty_status, Some("empty"));
    content_view_stack.set_visible_child_name("tabs");

    let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    body.add_css_class("terminal-session");
    body.set_vexpand(true);
    body.append(&content_view_stack);
    let toast_overlay = adw::ToastOverlay::new();
    toast_overlay.set_child(Some(&body));
    content_toolbar.set_content(Some(&toast_overlay));
    split.set_content(Some(&content_overlay));

    let window_stack = gtk::Stack::new();
    window_stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    window_stack.set_transition_duration(120);
    window_stack.add_named(&split, Some("main"));

    let overview_toolbar = make_overview_toolbar();
    let overview_header = adw::HeaderBar::new();
    overview_header.add_css_class("flat");
    let overview_new_ws = gtk::Button::from_icon_name("list-add-symbolic");
    overview_new_ws.set_tooltip_text(Some("New workspace (Ctrl+Shift+G)"));
    overview_new_ws.set_action_name(Some("win.new-workspace"));
    overview_header.pack_start(&overview_new_ws);
    overview_header.set_title_widget(Some(&adw::WindowTitle::new(
        "Workspace Overview",
        "Click a session to open it, or drag it to another workspace",
    )));
    let overview_close = gtk::Button::with_label("Done");
    overview_close.add_css_class("suggested-action");
    overview_close.set_action_name(Some("win.tab-overview"));
    overview_header.pack_end(&overview_close);
    overview_toolbar.add_top_bar(&overview_header);

    let overview_sections = gtk::Box::new(gtk::Orientation::Vertical, 18);
    overview_sections.set_valign(gtk::Align::Start);

    let overview_clamp = adw::Clamp::new();
    overview_clamp.set_maximum_size(1100);
    overview_clamp.set_tightening_threshold(700);
    overview_clamp.set_margin_top(12);
    overview_clamp.set_margin_bottom(24);
    overview_clamp.set_margin_start(12);
    overview_clamp.set_margin_end(12);
    overview_clamp.set_child(Some(&overview_sections));

    let overview_scroll = gtk::ScrolledWindow::new();
    overview_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    overview_scroll.set_vexpand(true);
    overview_scroll.set_child(Some(&overview_clamp));
    overview_toolbar.set_content(Some(&overview_scroll));

    window_stack.add_named(&overview_toolbar, Some("overview"));
    window_stack.set_visible_child_name("main");
    window.set_content(Some(&window_stack));

    let css_provider = install_session_css();
    let zoom_provider = install_zoom_css(&initial_config);
    let _palette_provider = install_palette_css();
    let terminal_theme = Rc::new(RefCell::new(build_terminal_theme(&initial_config)));
    let viewport_tier = Rc::new(Cell::new(ViewportTier::Wide));
    let narrow_tiling = Rc::new(Cell::new(false));
    let workspace_for_breakpoints: Rc<RefCell<Option<WorkspaceController>>> =
        Rc::new(RefCell::new(None));
    let medium_active = Rc::new(Cell::new(false));
    let narrow_active = Rc::new(Cell::new(false));
    let update_breakpoint_tier = {
        let split = split.clone();
        let sidebar = clone_sidebar_parts(&sidebar);
        let sidebar_mode = sidebar_mode.clone();
        let compact_supported = compact_supported.clone();
        let smooth_sidebar = smooth_sidebar.clone();
        let viewport_tier = viewport_tier.clone();
        let narrow_tiling = narrow_tiling.clone();
        let workspace_for_breakpoints = workspace_for_breakpoints.clone();
        let medium_active = medium_active.clone();
        let narrow_active = narrow_active.clone();
        let overlay_titlebar = overlay_titlebar.clone();
        let content_overlay = content_overlay.clone();
        let content_toolbar = content_toolbar.clone();
        let content_header = content_header.clone();
        let content_title = content_title.clone();
        let narrow_reveal_button = narrow_reveal_button.clone();
        let sync_window_chrome = sync_window_chrome.clone();
        Rc::new(move || {
            let next_tier = if narrow_active.get() {
                ViewportTier::Narrow
            } else if medium_active.get() {
                ViewportTier::Medium
            } else {
                ViewportTier::Wide
            };
            if viewport_tier.get() != next_tier {
                viewport_tier.set(next_tier);
                narrow_tiling.set(next_tier == ViewportTier::Narrow);
                if let Some(workspace) = workspace_for_breakpoints.borrow().as_ref() {
                    workspace.set_narrow_tiling(next_tier == ViewportTier::Narrow);
                }
                sync_window_chrome(next_tier == ViewportTier::Narrow);
                apply_titlebar_overlay(
                    &content_overlay,
                    &content_toolbar,
                    &content_header,
                    &content_title,
                    &narrow_reveal_button,
                    overlay_titlebar.get() && next_tier != ViewportTier::Narrow,
                );
                sync_responsive_sidebar(
                    &split,
                    &sidebar,
                    sidebar_mode.get(),
                    compact_supported.get(),
                    next_tier,
                    &narrow_reveal_button,
                    smooth_sidebar.get(),
                );
            }
        })
    };
    {
        let bp_medium = adw::Breakpoint::new(
            adw::BreakpointCondition::parse("max-width: 759sp")
                .expect("valid medium breakpoint condition"),
        );
        let medium_a = medium_active.clone();
        let update_a = update_breakpoint_tier.clone();
        bp_medium.connect_apply(move |_| {
            medium_a.set(true);
            update_a();
        });
        let medium_u = medium_active.clone();
        let update_u = update_breakpoint_tier.clone();
        bp_medium.connect_unapply(move |_| {
            medium_u.set(false);
            update_u();
        });
        window.add_breakpoint(bp_medium);

        let bp_narrow = adw::Breakpoint::new(
            adw::BreakpointCondition::parse("max-width: 539sp")
                .expect("valid narrow breakpoint condition"),
        );
        let narrow_a = narrow_active.clone();
        let update_na = update_breakpoint_tier.clone();
        bp_narrow.connect_apply(move |_| {
            narrow_a.set(true);
            update_na();
        });
        let narrow_u = narrow_active.clone();
        let update_nu = update_breakpoint_tier;
        bp_narrow.connect_unapply(move |_| {
            narrow_u.set(false);
            update_nu();
        });
        window.add_breakpoint(bp_narrow);
    }
    {
        let sync_window_chrome = sync_window_chrome.clone();
        let split = split.clone();
        let sidebar = clone_sidebar_parts(&sidebar);
        let sidebar_mode = sidebar_mode.clone();
        let compact_supported = compact_supported.clone();
        let viewport_tier = viewport_tier.clone();
        let narrow_reveal_button = narrow_reveal_button.clone();
        let smooth_sidebar = smooth_sidebar.clone();
        let handler = settings.connect_gtk_decoration_layout_notify(move |_| {
            let tier = viewport_tier.get();
            sync_window_chrome(tier == ViewportTier::Narrow);
            if tier != ViewportTier::Narrow {
                sync_responsive_sidebar(
                    &split,
                    &sidebar,
                    sidebar_mode.get(),
                    compact_supported.get(),
                    tier,
                    &narrow_reveal_button,
                    smooth_sidebar.get(),
                );
            }
        });
        let handler = RefCell::new(Some(handler));
        window.connect_destroy(move |_| {
            if let Some(handler) = handler.borrow_mut().take() {
                settings.disconnect(handler);
            }
        });
    }

    let content_title_for_ui = content_title.clone();
    let workspace = WorkspaceController::new(WorkspaceUi {
        tab_view,
        content_view_stack,
        window_stack: window_stack.clone(),
        overview_sections,
        toast_overlay,
        content_title: content_title_for_ui,
        expanded_groups_stack: sidebar.expanded_groups_stack.clone(),
        compact_groups_stack: sidebar.compact_groups_stack.clone(),
        switcher_strip: sidebar.switcher_strip.clone(),
        compact_switcher_strip: sidebar.compact_switcher_strip.clone(),
        css_provider,
        update_css: update_session_css,
        sync_header_bg: sync_header_bg.clone(),
        sidebar_contrast: Cell::new(initial_config.sidebar_contrast),
        active_palette: active_palette.clone(),
        terminal_theme: terminal_theme.clone(),
        cwd_memory_mode: cwd_memory_mode.clone(),
        default_cwd: default_cwd.clone(),
        restore_on_startup: initial_config.restore_on_startup,
        restore_scrollback: restore_scrollback.clone(),
        on_session_activated: {
            let split = split.clone();
            let viewport_tier = viewport_tier.clone();
            Rc::new(move || {
                if viewport_tier.get() == ViewportTier::Narrow && split.shows_sidebar() {
                    split.set_show_sidebar(false);
                }
            })
        },
        narrow_tiling: narrow_tiling.clone(),
    });
    *workspace_for_breakpoints.borrow_mut() = Some(workspace.clone());
    workspace.set_narrow_tiling(viewport_tier.get() == ViewportTier::Narrow);
    for menu_button in [
        &expanded_menu_button,
        &compact_menu_button,
        &content_menu_button,
    ] {
        if let Some(popover) = menu_button.popover().and_downcast::<gtk::PopoverMenu>() {
            let workspace = workspace.clone();
            popover.connect_closed(move |_| workspace.focus_active_session());
        }
    }
    workspace.refresh_active_chrome();
    {
        let settings = gtk::Settings::default().expect("GTK settings unavailable");
        let mut handlers = Vec::new();
        for property in [
            "gtk-cursor-blink",
            "gtk-cursor-blink-time",
            "gtk-cursor-blink-timeout",
            "gtk-enable-animations",
        ] {
            let workspace = workspace.clone();
            handlers.push(settings.connect_notify_local(Some(property), move |_, _| {
                workspace.refresh_terminal_views();
            }));
        }
        let handlers = RefCell::new(handlers);
        window.connect_destroy(move |_| {
            for handler in handlers.borrow_mut().drain(..) {
                settings.disconnect(handler);
            }
        });
        let workspace = workspace.clone();
        window.connect_is_active_notify(move |_| workspace.refresh_terminal_views());
    }
    register_window_actions(
        app,
        &window,
        &split,
        &sidebar,
        &sidebar_mode,
        &compact_supported,
        &toggle_sidebar,
        &viewport_tier,
        &narrow_reveal_button,
        &smooth_sidebar,
        &sync_header_bg,
        &overlay_titlebar,
        &content_overlay,
        &content_toolbar,
        &content_header,
        &content_title,
        &active_palette,
        &terminal_theme,
        &cwd_memory_mode,
        &default_cwd,
        &restore_scrollback,
        &window_stack,
        &workspace,
        &zoom_labels,
        &zoom_percent,
        &zoom_provider,
        &config_store,
    );

    {
        let workspace = workspace.clone();
        let config_store = config_store.clone();
        window.connect_close_request(move |win| {
            let (w, h) = (win.width(), win.height());
            if w > 0 && h > 0 {
                config_store.update(|cfg| {
                    cfg.window_width = w;
                    cfg.window_height = h;
                });
            }
            config_store.save_now();
            workspace.save_now();
            gtk::glib::Propagation::Proceed
        });
    }

    let key_controller = gtk::EventControllerKey::new();
    {
        let workspace = workspace.clone();
        let window_stack = window_stack.clone();
        key_controller.connect_key_pressed(move |_, key, _, _| {
            if key == gtk::gdk::Key::Escape
                && window_stack.visible_child_name().as_deref() == Some("overview")
            {
                workspace.set_overview_open(false);
                return gtk::glib::Propagation::Stop;
            }
            gtk::glib::Propagation::Proceed
        });
    }
    window.add_controller(key_controller);

    window.present();
}

#[allow(clippy::too_many_arguments)]
fn register_window_actions(
    app: &adw::Application,
    window: &adw::ApplicationWindow,
    split: &adw::OverlaySplitView,
    sidebar: &SidebarParts,
    sidebar_mode: &Rc<Cell<bool>>,
    compact_supported: &Rc<Cell<bool>>,
    toggle_sidebar: &gio::SimpleAction,
    viewport_tier: &Rc<Cell<ViewportTier>>,
    narrow_reveal_button: &gtk::Button,
    smooth_sidebar: &Rc<Cell<bool>>,
    sync_header_bg: &Rc<Cell<bool>>,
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
    window_stack: &gtk::Stack,
    workspace: &WorkspaceController,
    zoom_labels: &[gtk::Label],
    zoom_percent: &Rc<Cell<u32>>,
    zoom_provider: &gtk::CssProvider,
    config_store: &ConfigStore,
) {
    let toggle_overlay = gio::SimpleAction::new("toggle-titlebar-overlay", None);
    {
        let overlay_titlebar = overlay_titlebar.clone();
        let viewport_tier = viewport_tier.clone();
        let content_overlay = content_overlay.clone();
        let content_toolbar = content_toolbar.clone();
        let content_header = content_header.clone();
        let content_title = content_title.clone();
        let narrow_reveal_button = narrow_reveal_button.clone();
        let config_store = config_store.clone();
        toggle_overlay.connect_activate(move |_, _| {
            let next = !overlay_titlebar.get();
            overlay_titlebar.set(next);
            apply_titlebar_overlay(
                &content_overlay,
                &content_toolbar,
                &content_header,
                &content_title,
                &narrow_reveal_button,
                next && viewport_tier.get() != ViewportTier::Narrow,
            );
            config_store.update(|cfg| cfg.overlay_titlebar = next);
        });
    }
    window.add_action(&toggle_overlay);
    app.set_accels_for_action("win.toggle-titlebar-overlay", &["<Primary><Shift>h"]);
    {
        let split = split.clone();
        let sidebar = clone_sidebar_parts(sidebar);
        let mode = sidebar_mode.clone();
        let viewport_tier = viewport_tier.clone();
        let compact_supported = compact_supported.clone();
        let smooth = smooth_sidebar.clone();
        let config_store = config_store.clone();
        toggle_sidebar.connect_activate(move |_, _| {
            if viewport_tier.get() == ViewportTier::Narrow {
                split.set_show_sidebar(!split.shows_sidebar());
                return;
            }
            if !compact_supported.get() {
                return;
            }
            let next = !mode.get();
            mode.set(next);
            set_sidebar_mode(&split, &sidebar, next, smooth.get());
            config_store.update(|cfg| cfg.sidebar_expanded = next);
        });
    }
    window.add_action(toggle_sidebar);
    app.set_accels_for_action("win.toggle-sidebar", &["<Primary><Shift>b"]);

    let new_session = gio::SimpleAction::new("new-session", None);
    {
        let workspace = workspace.clone();
        new_session.connect_activate(move |_, _| {
            workspace.create_session_in_active_group();
        });
    }
    window.add_action(&new_session);
    app.set_accels_for_action("win.new-session", &["<Primary><Shift>t"]);

    let close_session = gio::SimpleAction::new("close-session", None);
    {
        let workspace = workspace.clone();
        close_session.connect_activate(move |_, _| {
            workspace.close_active_session();
        });
    }
    window.add_action(&close_session);
    app.set_accels_for_action("win.close-session", &["<Primary><Shift>w"]);

    for (name, edge, accel) in [
        ("split-right", TileEdge::Right, "<Primary><Shift>d"),
        ("split-bottom", TileEdge::Bottom, "<Primary><Shift>e"),
    ] {
        let action = gio::SimpleAction::new(name, None);
        let workspace = workspace.clone();
        action.connect_activate(move |_, _| workspace.split_focused(edge));
        window.add_action(&action);
        app.set_accels_for_action(&format!("win.{name}"), &[accel]);
    }
    for (name, edge, accel) in [
        ("focus-pane-left", TileEdge::Left, "<Primary><Shift>Left"),
        ("focus-pane-right", TileEdge::Right, "<Primary><Shift>Right"),
        ("focus-pane-up", TileEdge::Top, "<Primary><Shift>Up"),
        ("focus-pane-down", TileEdge::Bottom, "<Primary><Shift>Down"),
    ] {
        let action = gio::SimpleAction::new(name, None);
        let workspace = workspace.clone();
        action.connect_activate(move |_, _| workspace.focus_direction(edge));
        window.add_action(&action);
        app.set_accels_for_action(&format!("win.{name}"), &[accel]);
    }

    let new_workspace = gio::SimpleAction::new("new-workspace", None);
    {
        let workspace = workspace.clone();
        new_workspace.connect_activate(move |_, _| {
            workspace.create_group(None, true);
        });
    }
    window.add_action(&new_workspace);
    app.set_accels_for_action("win.new-workspace", &["<Primary><Shift>g"]);

    let next_workspace = gio::SimpleAction::new("next-workspace", None);
    {
        let workspace = workspace.clone();
        next_workspace.connect_activate(move |_, _| {
            workspace.cycle_group(1);
        });
    }
    window.add_action(&next_workspace);
    app.set_accels_for_action("win.next-workspace", &["<Primary><Alt>Right"]);

    let prev_workspace = gio::SimpleAction::new("prev-workspace", None);
    {
        let workspace = workspace.clone();
        prev_workspace.connect_activate(move |_, _| {
            workspace.cycle_group(-1);
        });
    }
    window.add_action(&prev_workspace);
    app.set_accels_for_action("win.prev-workspace", &["<Primary><Alt>Left"]);

    let overview_action = gio::SimpleAction::new("tab-overview", None);
    {
        let workspace = workspace.clone();
        let window_stack = window_stack.clone();
        overview_action.connect_activate(move |_, _| {
            let is_open = window_stack.visible_child_name().as_deref() == Some("overview");
            workspace.set_overview_open(!is_open);
        });
    }
    window.add_action(&overview_action);
    app.set_accels_for_action("win.tab-overview", &["<Primary><Shift>o"]);

    for idx in 1..=9usize {
        let action_name = format!("select-session-{idx}");
        let action = gio::SimpleAction::new(&action_name, None);
        let workspace = workspace.clone();
        action.connect_activate(move |_, _| {
            workspace.select_session_by_index(idx - 1);
        });
        window.add_action(&action);
        let detailed = format!("win.{action_name}");
        let accel = format!("<Primary>{idx}");
        app.set_accels_for_action(&detailed, &[&accel]);
    }

    let fullscreen_action = gio::SimpleAction::new("fullscreen", None);
    {
        let window = window.clone();
        fullscreen_action.connect_activate(move |_, _| {
            window.set_fullscreened(!window.is_fullscreen());
        });
    }
    window.add_action(&fullscreen_action);
    app.set_accels_for_action("win.fullscreen", &["F11"]);

    for (name, delta, accel) in [
        ("zoom-in", 10i32, "<Primary>plus"),
        ("zoom-out", -10i32, "<Primary>minus"),
        ("zoom-reset", 0i32, "<Primary>0"),
    ] {
        let action = gio::SimpleAction::new(name, None);
        let zoom_percent = zoom_percent.clone();
        let zoom_labels = zoom_labels.to_vec();
        let zoom_provider = zoom_provider.clone();
        let terminal_theme = terminal_theme.clone();
        let workspace = workspace.clone();
        let config_store = config_store.clone();
        action.connect_activate(move |_, _| {
            let next = if delta == 0 {
                100
            } else {
                (zoom_percent.get() as i32 + delta).clamp(50, 200) as u32
            };
            zoom_percent.set(next);
            for label in &zoom_labels {
                label.set_text(&format!("{next}%"));
            }
            config_store.update(|cfg| cfg.zoom_percent = next);
            let cfg = config_store.data.borrow();
            update_zoom_css(&zoom_provider, &cfg);
            *terminal_theme.borrow_mut() = build_terminal_theme(&cfg);
            workspace.refresh_terminal_views();
        });
        window.add_action(&action);
        app.set_accels_for_action(&format!("win.{name}"), &[accel]);
    }

    let preferences_action = gio::SimpleAction::new("preferences", None);
    {
        let window = window.clone();
        let split = split.clone();
        let sidebar = clone_sidebar_parts(sidebar);
        let sidebar_mode = sidebar_mode.clone();
        let compact_supported = compact_supported.clone();
        let viewport_tier = viewport_tier.clone();
        let narrow_reveal_button = narrow_reveal_button.clone();
        let config_store = config_store.clone();
        let sync_header_bg = sync_header_bg.clone();
        let smooth_sidebar = smooth_sidebar.clone();
        let overlay_titlebar = overlay_titlebar.clone();
        let content_overlay = content_overlay.clone();
        let content_toolbar = content_toolbar.clone();
        let content_header = content_header.clone();
        let content_title = content_title.clone();
        let active_palette = active_palette.clone();
        let terminal_theme = terminal_theme.clone();
        let cwd_memory_mode = cwd_memory_mode.clone();
        let default_cwd = default_cwd.clone();
        let restore_scrollback = restore_scrollback.clone();
        let zoom_percent = zoom_percent.clone();
        let zoom_labels = zoom_labels.to_vec();
        let zoom_provider = zoom_provider.clone();
        let workspace = workspace.clone();
        preferences_action.connect_activate(move |_, _| {
            show_preferences_dialog(
                &window,
                &split,
                &sidebar,
                &sidebar_mode,
                &compact_supported,
                &viewport_tier,
                &narrow_reveal_button,
                &config_store,
                &sync_header_bg,
                &smooth_sidebar,
                &overlay_titlebar,
                &content_overlay,
                &content_toolbar,
                &content_header,
                &content_title,
                &active_palette,
                &terminal_theme,
                &cwd_memory_mode,
                &default_cwd,
                &restore_scrollback,
                &zoom_percent,
                &zoom_labels,
                &zoom_provider,
                &workspace,
            );
        });
    }
    window.add_action(&preferences_action);
    app.set_accels_for_action("win.preferences", &["<Primary>comma"]);

    let shortcuts_action = gio::SimpleAction::new("shortcuts", None);
    {
        let window = window.clone();
        let workspace = workspace.clone();
        shortcuts_action.connect_activate(move |_, _| {
            show_shortcuts_dialog(&window, &workspace);
        });
    }
    window.add_action(&shortcuts_action);
    app.set_accels_for_action("win.shortcuts", &["<Primary>question"]);

    let about_action = gio::SimpleAction::new("about", None);
    {
        let window = window.clone();
        let workspace = workspace.clone();
        about_action.connect_activate(move |_, _| {
            show_about_dialog(&window, &workspace);
        });
    }
    window.add_action(&about_action);
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
