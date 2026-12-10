use super::*;

pub(super) fn pinned_session_flow() -> gtk::FlowBox {
    let flow = gtk::FlowBox::new();
    flow.add_css_class("pinned-session-tiles");
    flow.set_selection_mode(gtk::SelectionMode::None);
    flow.set_column_spacing(SIDEBAR_PINNED_TILE_GAP);
    flow.set_row_spacing(SIDEBAR_PINNED_TILE_GAP);
    flow.set_min_children_per_line(1);
    flow.set_max_children_per_line(8);
    flow.set_homogeneous(true);
    flow.set_halign(gtk::Align::Start);
    flow.set_valign(gtk::Align::Start);
    flow.set_margin_start(SIDEBAR_CONTENT_INSET);
    flow.set_margin_end(SIDEBAR_CONTENT_INSET);
    flow.set_margin_top(SIDEBAR_PINNED_TOP_INSET);
    flow.set_margin_bottom(SIDEBAR_PINNED_BOTTOM_INSET);
    flow.set_visible(false);
    flow
}

pub(super) fn set_pinned_session_description(button: &gtk::ToggleButton, title: &str, cwd: &str) {
    button.set_tooltip_text(Some(&format!("{title} — {cwd}")));
    button.update_property(&[gtk::accessible::Property::Label(title)]);
}

pub(super) fn insert_pinned_session(flow: &gtk::FlowBox, button: &gtk::ToggleButton) {
    flow.insert(button, -1);
    let wrapper = button
        .parent()
        .expect("pinned session flow wrapper missing");
    button
        .bind_property("visible", &wrapper, "visible")
        .sync_create()
        .build();
}

pub(super) fn remove_pinned_session(flow: &gtk::FlowBox, button: &gtk::ToggleButton) {
    if let Some(wrapper) = button.parent() {
        flow.remove(&wrapper);
    }
}

pub(super) fn pinned_session_button(
    title: &str,
    cwd: &str,
    icon: &str,
) -> (gtk::ToggleButton, gtk::Image) {
    let button = gtk::ToggleButton::new();
    button.add_css_class("flat");
    button.add_css_class("pinned-session-tile");
    button.set_size_request(SIDEBAR_PINNED_TILE_SIZE, SIDEBAR_PINNED_TILE_SIZE);
    let image = gtk::Image::from_icon_name(icon);
    image.set_pixel_size(SIDEBAR_PINNED_ICON_SIZE);
    image.set_halign(gtk::Align::Center);
    image.set_valign(gtk::Align::Center);
    button.set_child(Some(&image));
    set_pinned_session_description(&button, title, cwd);
    (button, image)
}

pub(super) fn overview_session_tiles() -> gtk::FlowBox {
    let tiles = gtk::FlowBox::new();
    tiles.add_css_class("workspace-session-tiles");
    tiles.set_selection_mode(gtk::SelectionMode::None);
    tiles.set_column_spacing(WORKSPACE_OVERVIEW_TILE_GAP);
    tiles.set_row_spacing(WORKSPACE_OVERVIEW_TILE_GAP);
    tiles.set_min_children_per_line(1);
    tiles.set_max_children_per_line(4);
    tiles.set_homogeneous(true);
    tiles.set_halign(gtk::Align::Start);
    tiles.set_valign(gtk::Align::Start);
    tiles
}

pub(super) fn size_overview_tile(tile: &impl IsA<gtk::Widget>) {
    tile.set_size_request(
        WORKSPACE_OVERVIEW_SESSION_CARD_WIDTH,
        WORKSPACE_OVERVIEW_SESSION_CARD_HEIGHT,
    );
}

pub(super) fn insert_overview_tile(tiles: &gtk::FlowBox, tile: &impl IsA<gtk::Widget>) {
    let clamp = adw::Clamp::new();
    clamp.set_maximum_size(WORKSPACE_OVERVIEW_SESSION_CARD_WIDTH);
    clamp.set_tightening_threshold(WORKSPACE_OVERVIEW_SESSION_CARD_WIDTH);
    clamp.set_child(Some(tile));
    tiles.insert(&clamp, -1);
}

pub(super) fn overview_preview_button(
    label: &gtk::Label,
    title: &str,
    started: bool,
    on_open: impl Fn() + 'static,
) -> gtk::Button {
    let button = gtk::Button::new();
    button.add_css_class("flat");
    button.add_css_class("workspace-session-open");
    let preview = gtk::ScrolledWindow::new();
    // Clip overflowing output on both axes without propagating natural size or intercepting clicks.
    preview.set_policy(gtk::PolicyType::External, gtk::PolicyType::External);
    preview.set_overflow(gtk::Overflow::Hidden);
    preview.set_margin_start(WORKSPACE_OVERVIEW_PREVIEW_MARGIN_HORIZONTAL);
    preview.set_margin_end(WORKSPACE_OVERVIEW_PREVIEW_MARGIN_HORIZONTAL);
    preview.set_margin_top(WORKSPACE_OVERVIEW_PREVIEW_MARGIN_TOP);
    preview.set_margin_bottom(WORKSPACE_OVERVIEW_PREVIEW_MARGIN_BOTTOM);
    preview.set_can_target(false);
    preview.set_child(Some(label));
    preview.vadjustment().connect_changed(|adjustment| {
        adjustment.set_value((adjustment.upper() - adjustment.page_size()).max(adjustment.lower()));
    });
    button.set_child(Some(&preview));
    button.set_hexpand(true);
    button.set_vexpand(true);
    button.set_cursor_from_name(Some("pointer"));
    let description = if started {
        format!("Open session: {title}")
    } else {
        format!("Start and open session: {title}")
    };
    button.set_tooltip_text(Some(&description));
    button.update_property(&[gtk::accessible::Property::Label(&description)]);
    button.connect_clicked(move |_| on_open());
    button
}

pub(super) fn session_drag_preview(title: &str, icon_name: &str) -> gtk::Box {
    let preview = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    preview.add_css_class("workspace-session-drag-preview");
    let icon = gtk::Image::from_icon_name(icon_name);
    icon.set_pixel_size(18);
    preview.append(&icon);
    let label = gtk::Label::new(Some(title));
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    label.set_max_width_chars(24);
    preview.append(&label);
    preview
}

pub(super) fn remove_from_box_parent(widget: &impl IsA<gtk::Widget>) {
    if let Some(parent) = widget.parent().and_then(|w| w.downcast::<gtk::Box>().ok()) {
        parent.remove(widget);
    }
}

pub(super) fn empty_context_menu() -> gtk::PopoverMenu {
    let menu = gio::Menu::new();
    gtk::PopoverMenu::from_model(Some(&menu))
}
