use super::super::dialogs::make_copyable_path_row;
use super::*;
use crate::persistence::WorkingDirectoryMode;

#[allow(clippy::too_many_arguments)]
pub(super) fn build_workspace_page(
    window: &adw::ApplicationWindow,
    dialog: &adw::PreferencesDialog,
    config_store: &ConfigStore,
    cwd_memory_mode: &Rc<Cell<WorkingDirectoryMode>>,
    default_cwd: &Rc<RefCell<String>>,
    restore_scrollback: &Rc<Cell<bool>>,
    terminal_theme: &Rc<RefCell<TerminalTheme>>,
    workspace: &WorkspaceController,
) -> adw::PreferencesPage {
    let workspace_page = adw::PreferencesPage::builder()
        .title("Workspace")
        .icon_name("utilities-terminal-symbolic")
        .build();

    let defaults_group = adw::PreferencesGroup::builder()
        .title("Session Defaults")
        .description("Starting directory and startup restoration")
        .build();
    let cwd_row = adw::EntryRow::builder()
        .title("Default Working Directory")
        .text(default_cwd.borrow().as_str())
        .sensitive(cwd_memory_mode.get() != WorkingDirectoryMode::Root)
        .build();
    {
        let default_cwd = default_cwd.clone();
        let config_store = config_store.clone();
        cwd_row.connect_changed(move |row| {
            let text = row.text().to_string();
            *default_cwd.borrow_mut() = text.clone();
            config_store.update(|cfg| cfg.default_cwd = text);
        });
    }

    let cwd_mode_labels = gtk::StringList::new(&["Session & Splits", "Workspace", "Home (~/)"]);
    let cwd_mode_subtitle = |mode: WorkingDirectoryMode| match mode {
        WorkingDirectoryMode::Session => {
            "Remember directory per session and inherit when splitting"
        }
        WorkingDirectoryMode::Workspace => {
            "Open new sessions in the workspace's last used directory"
        }
        WorkingDirectoryMode::Root => "Always start new sessions in your home directory",
    };
    let cwd_mode_index = |mode: WorkingDirectoryMode| match mode {
        WorkingDirectoryMode::Session => 0,
        WorkingDirectoryMode::Workspace => 1,
        WorkingDirectoryMode::Root => 2,
    };
    let initial_mode = cwd_memory_mode.get();
    let cwd_mode_row = adw::ComboRow::builder()
        .title("Working Directory Memory")
        .subtitle(cwd_mode_subtitle(initial_mode))
        .model(&cwd_mode_labels)
        .selected(cwd_mode_index(initial_mode))
        .build();
    {
        let cwd_memory_mode = cwd_memory_mode.clone();
        let config_store = config_store.clone();
        let cwd_row = cwd_row.clone();
        cwd_mode_row.connect_selected_notify(move |row| {
            let mode = match row.selected() {
                1 => WorkingDirectoryMode::Workspace,
                2 => WorkingDirectoryMode::Root,
                _ => WorkingDirectoryMode::Session,
            };
            cwd_memory_mode.set(mode);
            row.set_subtitle(cwd_mode_subtitle(mode));
            cwd_row.set_sensitive(mode != WorkingDirectoryMode::Root);
            config_store.update(|cfg| cfg.cwd_memory_mode = mode);
        });
    }

    let restore_row = adw::SwitchRow::builder()
        .title("Restore Workspaces on Launch")
        .subtitle("Reopen saved workspaces, pinned tiles, and active session")
        .active(config_store.data.borrow().restore_on_startup)
        .build();
    {
        let config_store = config_store.clone();
        restore_row.connect_active_notify(move |row| {
            let active = row.is_active();
            config_store.update(|cfg| cfg.restore_on_startup = active);
        });
    }
    let restore_output_row = adw::SwitchRow::builder()
        .title("Restore Session Output")
        .subtitle("Save and restore terminal scrollback (zstd) across restarts")
        .active(restore_scrollback.get())
        .build();
    {
        let config_store = config_store.clone();
        let restore_scrollback = restore_scrollback.clone();
        restore_output_row.connect_active_notify(move |row| {
            let active = row.is_active();
            restore_scrollback.set(active);
            config_store.update(|cfg| cfg.restore_scrollback = active);
        });
    }
    let scrollback_row = adw::SpinRow::with_range(500.0, 50_000.0, 500.0);
    scrollback_row.set_title("Scrollback History");
    scrollback_row.set_subtitle(
        "Lines kept per session — virtualized viewport keeps memory and rendering fast",
    );
    scrollback_row.set_value(config_store.data.borrow().scrollback_lines as f64);
    {
        let config_store = config_store.clone();
        let terminal_theme = terminal_theme.clone();
        let workspace = workspace.clone();
        scrollback_row.connect_value_notify(move |row| {
            let val = (row.value().round() as usize).clamp(500, 50_000);
            config_store.update(|cfg| cfg.scrollback_lines = val);
            *terminal_theme.borrow_mut() = build_terminal_theme(&config_store.data.borrow());
            workspace.refresh_terminal_views();
        });
    }

    let scroll_past_end_row = adw::SwitchRow::builder()
        .title("Scroll Past the End")
        .subtitle("Leave blank space below the latest terminal output while scrolling")
        .active(config_store.data.borrow().scroll_past_end)
        .build();
    {
        let config_store = config_store.clone();
        let terminal_theme = terminal_theme.clone();
        let workspace = workspace.clone();
        scroll_past_end_row.connect_active_notify(move |row| {
            let active = row.is_active();
            config_store.update(|cfg| cfg.scroll_past_end = active);
            *terminal_theme.borrow_mut() = build_terminal_theme(&config_store.data.borrow());
            workspace.refresh_terminal_views();
        });
    }

    defaults_group.add(&cwd_mode_row);
    defaults_group.add(&cwd_row);
    defaults_group.add(&scrollback_row);
    defaults_group.add(&scroll_past_end_row);
    defaults_group.add(&restore_row);
    defaults_group.add(&restore_output_row);
    workspace_page.add(&defaults_group);

    let config_group = adw::PreferencesGroup::builder()
        .title("Configuration &amp; Persistence")
        .description("Crash-safe atomic storage on every change")
        .build();
    let config_path = AppConfig::path().display().to_string();
    let state_path = SavedWorkspaceState::path().display().to_string();
    config_group.add(&make_copyable_path_row(
        "Config File",
        &config_path,
        window,
        workspace,
    ));
    config_group.add(&make_copyable_path_row(
        "Workspace State",
        &state_path,
        window,
        workspace,
    ));
    workspace_page.add(&config_group);

    let maintenance_group = adw::PreferencesGroup::builder()
        .title("Maintenance")
        .build();
    let reset_row = adw::ActionRow::builder()
        .title("Reset Workspace State")
        .subtitle("Clear saved workspaces and start with a fresh default")
        .build();
    let reset_btn = gtk::Button::with_label("Reset…");
    reset_btn.add_css_class("destructive-action");
    reset_btn.set_valign(gtk::Align::Center);
    {
        let dialog_parent = dialog.clone();
        let workspace = workspace.clone();
        reset_btn.connect_clicked(move |_| {
            let confirm = adw::AlertDialog::new(
                Some("Reset Workspace State?"),
                Some("This clears all saved workspaces and sessions and starts fresh."),
            );
            confirm.add_response("cancel", "Cancel");
            confirm.add_response("reset", "Reset");
            confirm.set_response_appearance("reset", adw::ResponseAppearance::Destructive);
            confirm.set_default_response(Some("cancel"));
            confirm.set_close_response("cancel");
            let workspace = workspace.clone();
            confirm.connect_response(None, move |_, response| {
                if response == "reset" {
                    workspace.reset_all();
                }
            });
            confirm.present(Some(&dialog_parent));
        });
    }
    reset_row.add_suffix(&reset_btn);
    maintenance_group.add(&reset_row);
    workspace_page.add(&maintenance_group);

    workspace_page
}
