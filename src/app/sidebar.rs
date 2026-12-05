use super::*;
use crate::context_menu::{attach_context_menu, make_context_popover};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ViewportTier {
    Wide,
    Medium,
    Narrow,
}

pub(super) struct SidebarParts {
    pub(super) toolbar: adw::ToolbarView,
    pub(super) top_stack: gtk::Stack,
    pub(super) content_stack: gtk::Stack,
    pub(super) toggle_button: gtk::Button,
    pub(super) expanded_header: adw::HeaderBar,
    pub(super) compact_window_controls: gtk::WindowControls,
    pub(super) expanded_menu_slot: gtk::Box,
    pub(super) compact_menu_slot: gtk::Box,
    pub(super) expanded_groups_stack: gtk::Stack,
    pub(super) compact_groups_stack: gtk::Stack,
    pub(super) switcher_strip: gtk::Box,
    pub(super) compact_switcher_strip: gtk::Box,
    pub(super) animation: std::rc::Rc<std::cell::RefCell<Option<adw::TimedAnimation>>>,
}

pub(super) fn make_sidebar() -> SidebarParts {
    let toolbar = adw::ToolbarView::new();
    toolbar.add_css_class("terminal-sidebar-pane");
    toolbar.set_overflow(gtk::Overflow::Hidden);
    let header = adw::HeaderBar::new();
    header.add_css_class("flat");
    header.add_css_class("sidebar-rail-header");
    header.set_hexpand(true);
    header.set_width_request(SIDEBAR_EXPANDED_MIN_WIDTH);
    let toggle_button = gtk::Button::from_icon_name("sidebar-show-symbolic");
    configure_rail_control(&toggle_button);
    toggle_button.set_action_name(Some("win.toggle-sidebar"));
    toggle_button.set_tooltip_text(Some("Use compact sidebar (Ctrl+Shift+B)"));
    header.pack_start(&toggle_button);
    let expanded_menu_slot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    header.pack_end(&expanded_menu_slot);
    let brand = gtk::Label::new(Some("Waysole"));
    brand.add_css_class("heading");
    header.set_title_widget(Some(&brand));
    let expanded_header = wrap_horizontal_clip(&header, false);

    let compact_toggle_button = gtk::Button::from_icon_name("sidebar-show-symbolic");
    configure_rail_control(&compact_toggle_button);
    compact_toggle_button.set_action_name(Some("win.toggle-sidebar"));
    compact_toggle_button.set_tooltip_text(Some("Expand sidebar (Ctrl+Shift+B)"));
    let compact_header_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    compact_header_box.set_halign(gtk::Align::Start);
    compact_header_box.set_width_request(SIDEBAR_COMPACT_WIDTH);
    compact_header_box.set_margin_top(SIDEBAR_RAIL_VERTICAL_INSET);
    compact_header_box.set_margin_bottom(SIDEBAR_RAIL_VERTICAL_INSET);
    let compact_window_controls = gtk::WindowControls::new(gtk::PackType::End);
    compact_window_controls.set_decoration_layout(Some(":close"));
    compact_window_controls.set_halign(gtk::Align::Center);
    compact_window_controls.set_margin_bottom(SIDEBAR_RAIL_WINDOW_CONTROL_GAP);
    compact_header_box.append(&compact_window_controls);
    compact_toggle_button.set_margin_bottom(SIDEBAR_CONTROL_GAP);
    compact_header_box.append(&compact_toggle_button);
    let compact_menu_slot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    compact_menu_slot.set_halign(gtk::Align::Center);
    compact_header_box.append(&compact_menu_slot);
    let compact_header_separator = gtk::Separator::new(gtk::Orientation::Horizontal);
    compact_header_separator.set_margin_top(SIDEBAR_SECTION_GAP);
    compact_header_box.append(&compact_header_separator);
    let compact_header = gtk::WindowHandle::new();
    compact_header.set_child(Some(&compact_header_box));

    let top_stack = gtk::Stack::new();
    top_stack.set_hhomogeneous(false);
    top_stack.set_vhomogeneous(false);
    top_stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    top_stack.set_transition_duration(SIDEBAR_TOGGLE_TRANSITION_DURATION_MS);
    top_stack.add_named(&expanded_header, Some("expanded"));
    top_stack.add_named(&compact_header, Some("compact"));
    top_stack.set_visible_child_name("expanded");
    toolbar.add_top_bar(&top_stack);

    let expanded_groups_stack = gtk::Stack::new();
    expanded_groups_stack.set_hhomogeneous(true);
    expanded_groups_stack.set_vhomogeneous(false);
    expanded_groups_stack.set_transition_type(gtk::StackTransitionType::SlideLeftRight);
    expanded_groups_stack.set_transition_duration(SIDEBAR_TRANSITION_DURATION_MS);
    expanded_groups_stack.set_vexpand(true);

    let switcher_strip = gtk::Box::new(gtk::Orientation::Horizontal, SIDEBAR_CONTROL_GAP);
    switcher_strip.set_halign(gtk::Align::End);
    let switcher_scroll = gtk::ScrolledWindow::new();
    switcher_scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Never);
    switcher_scroll.set_propagate_natural_height(true);
    switcher_scroll.set_hexpand(true);
    switcher_scroll.set_child(Some(&switcher_strip));

    let new_workspace_button = make_action_button(
        "list-add-symbolic",
        "win.new-workspace",
        "New workspace (Ctrl+Shift+G)",
    );
    let overview_button = make_action_button(
        "view-grid-symbolic",
        "win.tab-overview",
        "Workspace overview (Ctrl+Shift+O)",
    );

    let bar_sep = gtk::Separator::new(gtk::Orientation::Vertical);
    bar_sep.set_margin_top(SIDEBAR_CONTROL_GAP);
    bar_sep.set_margin_bottom(SIDEBAR_CONTROL_GAP);

    let workspace_bar = gtk::Box::new(gtk::Orientation::Horizontal, SIDEBAR_CONTROL_GAP);
    workspace_bar.append(&overview_button);
    workspace_bar.append(&bar_sep);
    workspace_bar.append(&switcher_scroll);
    workspace_bar.append(&new_workspace_button);

    let groups = gtk::Box::new(gtk::Orientation::Vertical, SIDEBAR_SECTION_GAP);
    groups.set_margin_start(SIDEBAR_CONTENT_INSET);
    groups.set_margin_end(SIDEBAR_CONTENT_INSET);
    groups.set_margin_top(SIDEBAR_SECTION_GAP);
    groups.set_margin_bottom(SIDEBAR_SECTION_GAP);
    groups.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    groups.append(&workspace_bar);

    let expanded = gtk::Box::new(gtk::Orientation::Vertical, 0);
    expanded.set_margin_top(SIDEBAR_TOP_CONTENT_INSET);
    expanded.append(&expanded_groups_stack);
    expanded.append(&groups);
    expanded.set_hexpand(true);
    expanded.set_vexpand(true);
    expanded.set_width_request(SIDEBAR_EXPANDED_MIN_WIDTH);
    let expanded_panel = wrap_horizontal_clip(&expanded, true);

    let compact = gtk::Box::new(gtk::Orientation::Vertical, SIDEBAR_CONTROL_GAP);
    compact.add_css_class("compact-session-rail");
    compact.set_halign(gtk::Align::Start);
    compact.set_width_request(SIDEBAR_COMPACT_WIDTH);
    compact.set_margin_top(SIDEBAR_TOP_CONTENT_INSET);
    compact.set_margin_bottom(SIDEBAR_RAIL_VERTICAL_INSET);

    let compact_groups_stack = gtk::Stack::new();
    compact_groups_stack.set_hhomogeneous(true);
    compact_groups_stack.set_vhomogeneous(false);
    compact_groups_stack.set_halign(gtk::Align::Center);
    compact_groups_stack.set_width_request(SIDEBAR_COMPACT_WIDTH);
    compact_groups_stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    compact_groups_stack.set_transition_duration(SIDEBAR_STACK_TRANSITION_DURATION_MS);

    let compact_new_button = gtk::Button::from_icon_name("tab-new-symbolic");
    compact_new_button.add_css_class("flat");
    configure_rail_control(&compact_new_button);
    compact_new_button.set_action_name(Some("win.new-session"));
    compact_new_button.set_tooltip_text(Some("New session (Ctrl+Shift+T)"));
    compact.append(&compact_groups_stack);
    compact.append(&compact_new_button);

    let rail_spacer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    rail_spacer.set_vexpand(true);
    compact.append(&rail_spacer);
    compact.append(&gtk::Separator::new(gtk::Orientation::Horizontal));

    let compact_new_workspace_button = make_action_button(
        "list-add-symbolic",
        "win.new-workspace",
        "New workspace (Ctrl+Shift+G)",
    );
    configure_rail_control(&compact_new_workspace_button);
    compact.append(&compact_new_workspace_button);

    let compact_switcher_strip = gtk::Box::new(gtk::Orientation::Vertical, SIDEBAR_CONTROL_GAP);
    compact_switcher_strip.set_halign(gtk::Align::Center);
    compact.append(&compact_switcher_strip);

    let compact_overview_button = make_action_button(
        "view-grid-symbolic",
        "win.tab-overview",
        "Workspace overview (Ctrl+Shift+O)",
    );
    configure_rail_control(&compact_overview_button);
    compact.append(&compact_overview_button);

    let content_stack = gtk::Stack::new();
    content_stack.set_hhomogeneous(false);
    content_stack.set_vhomogeneous(false);
    content_stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    content_stack.set_transition_duration(SIDEBAR_TOGGLE_TRANSITION_DURATION_MS);
    content_stack.add_named(&expanded_panel, Some("expanded"));
    content_stack.add_named(&compact, Some("compact"));
    content_stack.set_visible_child_name("expanded");
    toolbar.set_content(Some(&content_stack));
    attach_context_menu(&toolbar, make_sidebar_context_menu);

    SidebarParts {
        toolbar,
        top_stack,
        content_stack,
        toggle_button,
        expanded_header: header,
        compact_window_controls,
        expanded_menu_slot,
        compact_menu_slot,
        expanded_groups_stack,
        compact_groups_stack,
        switcher_strip,
        compact_switcher_strip,
        animation: std::rc::Rc::new(std::cell::RefCell::new(None)),
    }
}

fn make_sidebar_context_menu(anchor: &gtk::Widget) -> gtk::PopoverMenu {
    let menu = gio::Menu::new();
    let create = gio::Menu::new();
    create.append(Some("New Session"), Some("win.new-session"));
    create.append(Some("New Workspace"), Some("win.new-workspace"));
    menu.append_section(None, &create);
    let view = gio::Menu::new();
    view.append(Some("Workspace Overview"), Some("win.tab-overview"));
    view.append(Some("Toggle Sidebar"), Some("win.toggle-sidebar"));
    menu.append_section(None, &view);
    let settings = gio::Menu::new();
    settings.append(Some("Preferences"), Some("win.preferences"));
    menu.append_section(None, &settings);
    make_context_popover(anchor, &menu, &gio::SimpleActionGroup::new())
}

fn make_action_button(icon_name: &str, action_name: &str, tooltip: &str) -> gtk::Button {
    let button = gtk::Button::from_icon_name(icon_name);
    button.add_css_class("flat");
    button.add_css_class("workspace-pill");
    button.set_size_request(SIDEBAR_CONTROL_SIZE, SIDEBAR_CONTROL_SIZE);
    button.set_halign(gtk::Align::Center);
    button.set_valign(gtk::Align::Center);
    button.set_action_name(Some(action_name));
    button.set_tooltip_text(Some(tooltip));
    button
}

/// Clips a child horizontally without squishing it when the sidebar narrows during animation.
fn wrap_horizontal_clip(child: &impl IsA<gtk::Widget>, vexpand: bool) -> gtk::ScrolledWindow {
    let wrapper = gtk::ScrolledWindow::new();
    wrapper.set_policy(gtk::PolicyType::External, gtk::PolicyType::Never);
    wrapper.set_propagate_natural_width(false);
    wrapper.set_propagate_natural_height(!vexpand);
    wrapper.set_vexpand(vexpand);
    wrapper.set_child(Some(child));
    wrapper
}

/// Applies shared sizing and centering for compact sidebar rail controls.
pub(super) fn configure_rail_control(widget: &impl IsA<gtk::Widget>) {
    widget.add_css_class("sidebar-rail-control");
    widget.set_size_request(SIDEBAR_CONTROL_SIZE, SIDEBAR_CONTROL_SIZE);
    widget.set_halign(gtk::Align::Center);
    widget.set_valign(gtk::Align::Center);
}

pub(super) fn clone_sidebar_parts(sidebar: &SidebarParts) -> SidebarParts {
    SidebarParts {
        toolbar: sidebar.toolbar.clone(),
        top_stack: sidebar.top_stack.clone(),
        content_stack: sidebar.content_stack.clone(),
        toggle_button: sidebar.toggle_button.clone(),
        expanded_header: sidebar.expanded_header.clone(),
        compact_window_controls: sidebar.compact_window_controls.clone(),
        expanded_menu_slot: sidebar.expanded_menu_slot.clone(),
        compact_menu_slot: sidebar.compact_menu_slot.clone(),
        expanded_groups_stack: sidebar.expanded_groups_stack.clone(),
        compact_groups_stack: sidebar.compact_groups_stack.clone(),
        switcher_strip: sidebar.switcher_strip.clone(),
        compact_switcher_strip: sidebar.compact_switcher_strip.clone(),
        animation: sidebar.animation.clone(),
    }
}

pub(super) fn sync_responsive_sidebar(
    split: &adw::OverlaySplitView,
    sidebar: &SidebarParts,
    preferred_expanded: bool,
    compact_supported: bool,
    tier: ViewportTier,
    narrow_reveal_button: &gtk::Button,
    animate: bool,
) {
    match tier {
        ViewportTier::Wide => {
            let expanded = preferred_expanded || !compact_supported;
            split.set_collapsed(false);
            split.set_show_sidebar(true);
            narrow_reveal_button.set_visible(false);
            sidebar
                .toggle_button
                .set_tooltip_text(Some(if !compact_supported {
                    "Compact sidebar unavailable with current window buttons"
                } else if expanded {
                    "Use compact sidebar (Ctrl+Shift+B)"
                } else {
                    "Expand sidebar (Ctrl+Shift+B)"
                }));
            set_sidebar_mode(split, sidebar, expanded, animate);
        }
        ViewportTier::Medium => {
            split.set_collapsed(false);
            split.set_show_sidebar(true);
            narrow_reveal_button.set_visible(false);
            sidebar
                .toggle_button
                .set_tooltip_text(Some(if compact_supported {
                    "Use compact sidebar (Ctrl+Shift+B)"
                } else {
                    "Compact sidebar unavailable with current window buttons"
                }));
            set_sidebar_mode(split, sidebar, !compact_supported, animate);
        }
        ViewportTier::Narrow => {
            split.set_collapsed(true);
            split.set_show_sidebar(false);
            narrow_reveal_button.set_visible(true);
            sidebar
                .toggle_button
                .set_tooltip_text(Some("Close sessions (Ctrl+Shift+B)"));
            set_sidebar_mode(split, sidebar, true, false);
            split.set_min_sidebar_width(SIDEBAR_EXPANDED_MIN_WIDTH as f64);
            split.set_max_sidebar_width(600.0);
            split.set_sidebar_width_fraction(1.0);
        }
    }
}

pub(super) fn set_sidebar_mode(
    split: &adw::OverlaySplitView,
    sidebar: &SidebarParts,
    expanded: bool,
    animate: bool,
) {
    if let Some(previous) = sidebar.animation.borrow_mut().take() {
        previous.pause();
    }

    let page = if expanded { "expanded" } else { "compact" };
    sidebar.top_stack.set_visible_child_name(page);
    sidebar.content_stack.set_visible_child_name(page);

    if !animate {
        if expanded {
            split.set_min_sidebar_width(SIDEBAR_EXPANDED_MIN_WIDTH as f64);
            split.set_max_sidebar_width(SIDEBAR_EXPANDED_MAX_WIDTH as f64);
            split.set_sidebar_width_fraction(SIDEBAR_EXPANDED_WIDTH_FRACTION);
        } else {
            split.set_min_sidebar_width(SIDEBAR_COMPACT_MIN_WIDTH as f64);
            split.set_max_sidebar_width(SIDEBAR_COMPACT_WIDTH as f64);
            split.set_sidebar_width_fraction(SIDEBAR_COMPACT_WIDTH_FRACTION);
        }
        return;
    }

    let current_width = sidebar.toolbar.width() as f64;
    let start_width = if current_width > 0.0 {
        current_width.clamp(
            SIDEBAR_COMPACT_MIN_WIDTH as f64,
            SIDEBAR_EXPANDED_MAX_WIDTH as f64,
        )
    } else if expanded {
        SIDEBAR_COMPACT_WIDTH as f64
    } else {
        SIDEBAR_EXPANDED_FALLBACK_WIDTH
    };
    let end_width = if expanded {
        let split_width = split.width() as f64;
        if split_width > 0.0 {
            (split_width * SIDEBAR_EXPANDED_WIDTH_FRACTION).clamp(
                SIDEBAR_EXPANDED_MIN_WIDTH as f64,
                SIDEBAR_EXPANDED_MAX_WIDTH as f64,
            )
        } else {
            SIDEBAR_EXPANDED_FALLBACK_WIDTH
        }
    } else {
        SIDEBAR_COMPACT_WIDTH as f64
    };

    let target = adw::CallbackAnimationTarget::new({
        let split = split.clone();
        move |width| {
            split.set_min_sidebar_width(width);
            split.set_max_sidebar_width(width);
        }
    });
    let animation = adw::TimedAnimation::new(
        split,
        start_width,
        end_width,
        SIDEBAR_TOGGLE_TRANSITION_DURATION_MS,
        target,
    );
    animation.set_easing(adw::Easing::EaseOutCubic);
    animation.connect_done({
        let split = split.clone();
        let active = sidebar.animation.clone();
        move |finished| {
            let mut slot = active.borrow_mut();
            if !slot.as_ref().is_some_and(|current| current == finished) {
                return;
            }
            *slot = None;
            if expanded {
                split.set_min_sidebar_width(SIDEBAR_EXPANDED_MIN_WIDTH as f64);
                split.set_max_sidebar_width(SIDEBAR_EXPANDED_MAX_WIDTH as f64);
                split.set_sidebar_width_fraction(SIDEBAR_EXPANDED_WIDTH_FRACTION);
            } else {
                split.set_min_sidebar_width(SIDEBAR_COMPACT_MIN_WIDTH as f64);
                split.set_max_sidebar_width(SIDEBAR_COMPACT_WIDTH as f64);
                split.set_sidebar_width_fraction(SIDEBAR_COMPACT_WIDTH_FRACTION);
            }
        }
    });
    *sidebar.animation.borrow_mut() = Some(animation.clone());
    animation.play();
}
