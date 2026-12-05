use super::*;

#[derive(Clone, Debug)]
pub enum SessionEvent {
    BackgroundChanged(Option<Rgb>),
    CwdChanged(String),
    TitleChanged(String),
    Activity(String),
    Exited,
}

pub(super) fn map_terminal_event(event: TerminalEvent, ring_bell: impl FnOnce()) -> SessionEvent {
    match event {
        TerminalEvent::TitleChanged(title) => SessionEvent::TitleChanged(title),
        TerminalEvent::CwdChanged(path) => SessionEvent::CwdChanged(path),
        TerminalEvent::BackgroundChanged(color) => SessionEvent::BackgroundChanged(color),
        TerminalEvent::Bell => {
            ring_bell();
            SessionEvent::Activity("Bell".to_string())
        }
        TerminalEvent::Exited => SessionEvent::Exited,
    }
}

#[derive(Clone, Debug)]
pub struct TerminalTheme {
    pub fg: Rgb,
    pub bg: Rgb,
    pub swatches: [Rgb; 6],
    pub ansi_colors: Option<[Rgb; 16]>,
    pub font_desc: String,
    pub zoom_percent: u32,
    pub line_spacing: f64,
    pub column_spacing: f64,
    pub cursor_shape: String,
    pub cursor_blinking: String,
    pub cursor_color: Option<Rgb>,
    pub cursor_thickness: u32,
    pub wrap_on_resize: bool,
    pub max_scrollback: usize,
    pub scroll_past_end: bool,
}

impl TerminalTheme {
    pub(super) fn with_palette_override(&self, palette_id: Option<&str>) -> Self {
        let mut theme = self.clone();
        if let Some(palette_id) = palette_id {
            let palette = find_palette(palette_id);
            theme.fg = palette.fg;
            theme.bg = palette.bg;
            theme.swatches = palette.swatches;
            theme.ansi_colors = palette.ansi_colors;
        }
        theme
    }

    pub(super) fn resolve_color(&self, color: TermColor) -> Rgb {
        match color {
            TermColor::DefaultFg => self.fg,
            TermColor::DefaultBg => self.bg,
            TermColor::Indexed(idx) => {
                resolve_indexed_color(idx, &self.swatches, self.fg, self.ansi_colors.as_ref())
            }
            TermColor::TrueColor(rgb) => rgb,
        }
    }
}
