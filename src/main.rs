mod app;
mod color;
mod context_menu;
mod palette;
mod palette_picker;
mod persistence;
mod session;
mod terminal;
mod ui_tokens;
mod workspace;

fn main() -> gtk::glib::ExitCode {
    app::run()
}
