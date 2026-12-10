use super::*;

pub(super) fn show_shortcuts_dialog(
    window: &adw::ApplicationWindow,
    workspace: &WorkspaceController,
) {
    let dialog = adw::PreferencesDialog::new();
    dialog.set_title("Keyboard Shortcuts");

    let page = adw::PreferencesPage::new();
    let sessions_group = adw::PreferencesGroup::builder()
        .title("Sessions &amp; Workspaces")
        .build();
    for (title, accel) in [
        ("New Session", "Ctrl+Shift+T"),
        ("Close Session", "Ctrl+Shift+W"),
        (
            "Split Side by Side / Above-Below",
            "Ctrl+Shift+D / Ctrl+Shift+E",
        ),
        ("Focus Adjacent Pane", "Ctrl+Shift+Arrow"),
        ("Switch to Session 1–9", "Ctrl+1 … Ctrl+9"),
        ("New Workspace", "Ctrl+Shift+G"),
        ("Cycle Workspaces", "Ctrl+Alt+Left / Right"),
        ("Workspace Overview", "Ctrl+Shift+O"),
        ("Toggle Sidebar", "Ctrl+Shift+B"),
    ] {
        let row = adw::ActionRow::builder().title(title).build();
        let badge = gtk::Label::new(Some(accel));
        badge.add_css_class("dim-label");
        badge.set_valign(gtk::Align::Center);
        row.add_suffix(&badge);
        sessions_group.add(&row);
    }

    let window_group = adw::PreferencesGroup::builder().title("Window").build();
    for (title, accel) in [
        ("Zoom In / Out / Reset", "Ctrl++ / Ctrl+- / Ctrl+0"),
        ("Titlebar Overlay Mode", "Ctrl+Shift+H"),
        ("Fullscreen", "F11"),
        ("Preferences", "Ctrl+,"),
        ("Keyboard Shortcuts", "Ctrl+?"),
    ] {
        let row = adw::ActionRow::builder().title(title).build();
        let badge = gtk::Label::new(Some(accel));
        badge.add_css_class("dim-label");
        badge.set_valign(gtk::Align::Center);
        row.add_suffix(&badge);
        window_group.add(&row);
    }

    page.add(&sessions_group);
    page.add(&window_group);
    dialog.add(&page);
    let workspace = workspace.clone();
    dialog.connect_closed(move |_| workspace.focus_active_session());
    dialog.present(Some(window));
}

pub(super) fn apply_titlebar_overlay(
    content_overlay: &gtk::Overlay,
    toolbar: &adw::ToolbarView,
    header: &adw::HeaderBar,
    title: &adw::WindowTitle,
    narrow_reveal_button: &gtk::Button,
    overlay: bool,
) {
    let control_side = window_button_side(
        gtk::Settings::default()
            .and_then(|settings| settings.gtk_decoration_layout())
            .as_deref(),
    );
    let header_is_overlaid = header.parent().as_ref() == Some(content_overlay.upcast_ref());
    if overlay && !header_is_overlaid {
        toolbar.remove(header);
        content_overlay.add_overlay(header);
    } else if !overlay && header_is_overlaid {
        content_overlay.remove_overlay(header);
        toolbar.add_top_bar(header);
    }

    let reveal_is_overlaid =
        narrow_reveal_button.parent().as_ref() == Some(content_overlay.upcast_ref());
    if overlay {
        if !reveal_is_overlaid {
            if narrow_reveal_button.parent().is_some() {
                header.remove(narrow_reveal_button);
            }
            content_overlay.add_overlay(narrow_reveal_button);
        }
        narrow_reveal_button.set_halign(if control_side == gtk::PackType::Start {
            gtk::Align::Start
        } else {
            gtk::Align::End
        });
        narrow_reveal_button.set_valign(gtk::Align::Start);
        narrow_reveal_button.set_margin_top(6);
        narrow_reveal_button.set_margin_start(if control_side == gtk::PackType::Start {
            6
        } else {
            0
        });
        narrow_reveal_button.set_margin_end(if control_side == gtk::PackType::End {
            6
        } else {
            0
        });
        narrow_reveal_button.add_css_class("overlay-sidebar-button");
    } else {
        if reveal_is_overlaid {
            content_overlay.remove_overlay(narrow_reveal_button);
        }
        if narrow_reveal_button.parent().is_none() {
            if control_side == gtk::PackType::Start {
                header.pack_start(narrow_reveal_button);
            } else {
                header.pack_end(narrow_reveal_button);
            }
        }
        narrow_reveal_button.set_halign(gtk::Align::Center);
        narrow_reveal_button.set_valign(gtk::Align::Center);
        narrow_reveal_button.set_margin_top(0);
        narrow_reveal_button.set_margin_start(0);
        narrow_reveal_button.set_margin_end(0);
        narrow_reveal_button.remove_css_class("overlay-sidebar-button");
    }

    toolbar.set_extend_content_to_top_edge(overlay);
    title.set_visible(!overlay);
    header.set_halign(if overlay {
        gtk::Align::End
    } else {
        gtk::Align::Fill
    });
    header.set_valign(if overlay {
        gtk::Align::Start
    } else {
        gtk::Align::Fill
    });
    if overlay {
        header.add_css_class("overlay-header");
    } else {
        header.remove_css_class("overlay-header");
    }
}

pub(super) fn make_copyable_path_row(
    title: &str,
    path: &str,
    window: &adw::ApplicationWindow,
    workspace: &WorkspaceController,
) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(title)
        .subtitle(path)
        .build();
    let copy_btn = gtk::Button::from_icon_name("edit-copy-symbolic");
    copy_btn.add_css_class("flat");
    copy_btn.add_css_class("circular");
    copy_btn.set_valign(gtk::Align::Center);
    copy_btn.set_tooltip_text(Some("Copy path"));
    let path_owned = path.to_string();
    let window = window.clone();
    let workspace = workspace.clone();
    copy_btn.connect_clicked(move |_| {
        window.clipboard().set_text(&path_owned);
        workspace.show_toast("Path copied to clipboard");
    });
    row.add_suffix(&copy_btn);
    row
}

pub(super) fn show_about_dialog(window: &adw::ApplicationWindow, workspace: &WorkspaceController) {
    let dialog = make_about_dialog();
    let workspace = workspace.clone();
    dialog.connect_closed(move |_| workspace.focus_active_session());
    dialog.present(Some(window));
}

pub(super) fn make_about_dialog() -> adw::AboutDialog {
    adw::AboutDialog::builder()
        .application_name("Waysole")
        .application_icon(APP_ID)
        .version(env!("CARGO_PKG_VERSION"))
        .comments("A distraction-free, Wayland-native terminal workspace.")
        .license_type(gtk::License::Gpl30)
        .build()
}
