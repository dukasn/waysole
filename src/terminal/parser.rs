use super::grid::{TermColor, TerminalEvent, TerminalGrid};
use super::links::parse_osc8;
use crate::color::Rgb;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ParseState {
    Ground,
    Escape,
    EscapeIntermediate,
    Csi,
    Osc,
    OscEsc,
}

pub struct VtParser {
    state: ParseState,
    csi_buf: Vec<u8>,
    osc_buf: Vec<u8>,
    utf8_buf: Vec<u8>,
}

impl VtParser {
    pub fn new() -> Self {
        Self {
            state: ParseState::Ground,
            csi_buf: Vec::with_capacity(32),
            osc_buf: Vec::with_capacity(128),
            utf8_buf: Vec::with_capacity(4),
        }
    }

    pub fn feed(&mut self, bytes: &[u8], grid: &mut TerminalGrid, events: &mut Vec<TerminalEvent>) {
        for &byte in bytes {
            match self.state {
                ParseState::Ground => self.handle_ground(byte, grid, events),
                ParseState::Escape => self.handle_escape(byte, grid),
                ParseState::EscapeIntermediate => match byte {
                    0x1b => self.state = ParseState::Escape,
                    0x18 | 0x1a => self.state = ParseState::Ground,
                    0x20..=0x2f => {}
                    0x30..=0x7e => self.state = ParseState::Ground,
                    0x00..=0x1f => self.handle_ground(byte, grid, events),
                    _ => {}
                },
                ParseState::Csi => self.handle_csi(byte, grid),
                ParseState::Osc => self.handle_osc(byte, grid, events),
                ParseState::OscEsc => {
                    if byte == b'\\' {
                        self.dispatch_osc(grid, events);
                        self.state = ParseState::Ground;
                    } else {
                        self.osc_buf.push(0x1b);
                        self.osc_buf.push(byte);
                        self.state = ParseState::Osc;
                    }
                }
            }
        }
    }

    fn handle_ground(
        &mut self,
        byte: u8,
        grid: &mut TerminalGrid,
        events: &mut Vec<TerminalEvent>,
    ) {
        if !self.utf8_buf.is_empty() {
            if (byte & 0b1100_0000) == 0b1000_0000 {
                self.utf8_buf.push(byte);
                if let Ok(s) = std::str::from_utf8(&self.utf8_buf) {
                    if let Some(ch) = s.chars().next() {
                        grid.put_char(ch);
                    }
                    self.utf8_buf.clear();
                } else if self.utf8_buf.len() >= 4 {
                    self.utf8_buf.clear();
                }
                return;
            } else {
                self.utf8_buf.clear();
            }
        }

        match byte {
            0x07 => events.push(TerminalEvent::Bell),
            0x08 => grid.backspace(),
            0x09 => grid.tab(),
            0x0a..=0x0c => grid.line_feed(),
            0x0d => grid.carriage_return(),
            0x1b => self.state = ParseState::Escape,
            0x20..=0x7e => grid.put_char(byte as char),
            0xc2..=0xf4 => {
                self.utf8_buf.clear();
                self.utf8_buf.push(byte);
            }
            _ => {}
        }
    }

    fn handle_escape(&mut self, byte: u8, grid: &mut TerminalGrid) {
        match byte {
            b'[' => {
                self.csi_buf.clear();
                self.state = ParseState::Csi;
            }
            b']' => {
                self.osc_buf.clear();
                self.state = ParseState::Osc;
            }
            b'7' => {
                grid.save_cursor();
                self.state = ParseState::Ground;
            }
            b'8' => {
                grid.restore_cursor();
                self.state = ParseState::Ground;
            }
            b'D' => {
                grid.line_feed();
                self.state = ParseState::Ground;
            }
            b'E' => {
                grid.next_line();
                self.state = ParseState::Ground;
            }
            b'M' => {
                grid.reverse_index();
                self.state = ParseState::Ground;
            }
            b'c' => {
                let (cols, rows) = (grid.cols, grid.rows);
                *grid = TerminalGrid::new(cols, rows);
                self.state = ParseState::Ground;
            }
            0x20..=0x2f => self.state = ParseState::EscapeIntermediate,
            _ => self.state = ParseState::Ground,
        }
    }

    fn handle_csi(&mut self, byte: u8, grid: &mut TerminalGrid) {
        if (0x40..=0x7e).contains(&byte) {
            self.dispatch_csi(byte, grid);
            self.state = ParseState::Ground;
        } else {
            if self.csi_buf.len() < 64 {
                self.csi_buf.push(byte);
            }
        }
    }

    fn dispatch_csi(&self, final_byte: u8, grid: &mut TerminalGrid) {
        let raw = std::str::from_utf8(&self.csi_buf).unwrap_or("");
        let is_private = raw.starts_with('?');
        let param_str = raw.trim_start_matches('?');
        let params: Vec<usize> = if param_str.is_empty() {
            Vec::new()
        } else {
            param_str
                .split(';')
                .map(|part| part.parse::<usize>().unwrap_or(0))
                .collect()
        };
        let p0 = params.first().copied().unwrap_or(0);
        let p0_nz = p0.max(1);

        if is_private {
            match final_byte {
                b'h' => {
                    for &p in &params {
                        match p {
                            1 => grid.set_application_cursor_keys(true),
                            7 => grid.set_auto_wrap(true),
                            25 => grid.set_cursor_visible(true),
                            2004 => grid.set_bracketed_paste(true),
                            1049 | 1047 | 47 => grid.enter_alt_screen(),
                            _ => {}
                        }
                    }
                }
                b'l' => {
                    for &p in &params {
                        match p {
                            1 => grid.set_application_cursor_keys(false),
                            7 => grid.set_auto_wrap(false),
                            25 => grid.set_cursor_visible(false),
                            2004 => grid.set_bracketed_paste(false),
                            1049 | 1047 | 47 => grid.leave_alt_screen(),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
            return;
        }

        match final_byte {
            b'A' => grid.move_cursor_up(p0_nz),
            b'B' | b'e' => grid.move_cursor_down(p0_nz),
            b'C' | b'a' => grid.move_cursor_right(p0_nz),
            b'D' => grid.move_cursor_left(p0_nz),
            b'E' => grid.move_cursor_next_line(p0_nz),
            b'F' => grid.move_cursor_prev_line(p0_nz),
            b'G' | b'`' => grid.set_cursor_col(p0_nz.saturating_sub(1)),
            b'd' => grid.set_cursor_row(p0_nz.saturating_sub(1)),
            b'H' | b'f' => {
                let row = params.first().copied().unwrap_or(1).max(1) - 1;
                let col = params.get(1).copied().unwrap_or(1).max(1) - 1;
                grid.set_cursor_pos(row, col);
            }
            b'J' => grid.erase_in_display(p0),
            b'K' => grid.erase_in_line(p0),
            b'L' => grid.insert_lines(p0_nz),
            b'M' => grid.delete_lines(p0_nz),
            b'P' => grid.delete_chars(p0_nz),
            b'S' => grid.scroll_up_region(p0_nz),
            b'T' => grid.scroll_down_region(p0_nz),
            b'X' => grid.erase_chars(p0_nz),
            b'@' => grid.insert_chars(p0_nz),
            b'r' => {
                let top = params.first().copied().unwrap_or(1).max(1) - 1;
                let bottom = params
                    .get(1)
                    .copied()
                    .filter(|&v| v > 0)
                    .unwrap_or(grid.rows)
                    - 1;
                grid.set_scroll_region(top, bottom);
            }
            b's' => grid.save_cursor(),
            b'u' => grid.restore_cursor(),
            b'm' => self.apply_sgr(&params, grid),
            _ => {}
        }
    }

    fn apply_sgr(&self, params: &[usize], grid: &mut TerminalGrid) {
        if params.is_empty() {
            grid.reset_attrs();
            return;
        }
        let mut i = 0;
        while i < params.len() {
            match params[i] {
                0 => grid.reset_attrs(),
                1 => grid.bold = true,
                2 => grid.dim = true,
                3 => grid.italic = true,
                4 => grid.underline = true,
                7 => grid.inverse = true,
                22 => {
                    grid.bold = false;
                    grid.dim = false;
                }
                23 => grid.italic = false,
                24 => grid.underline = false,
                27 => grid.inverse = false,
                30..=37 => grid.fg = TermColor::Indexed((params[i] - 30) as u8),
                39 => grid.fg = TermColor::DefaultFg,
                40..=47 => grid.bg = TermColor::Indexed((params[i] - 40) as u8),
                49 => grid.bg = TermColor::DefaultBg,
                90..=97 => grid.fg = TermColor::Indexed((params[i] - 90 + 8) as u8),
                100..=107 => grid.bg = TermColor::Indexed((params[i] - 100 + 8) as u8),
                38 | 48 => {
                    let is_fg = params[i] == 38;
                    if let Some(&mode) = params.get(i + 1) {
                        if mode == 5 {
                            if let Some(&idx) = params.get(i + 2) {
                                let c = TermColor::Indexed((idx & 0xff) as u8);
                                if is_fg {
                                    grid.fg = c;
                                } else {
                                    grid.bg = c;
                                }
                                i += 2;
                            }
                        } else if mode == 2
                            && let (Some(&r), Some(&g), Some(&b)) =
                                (params.get(i + 2), params.get(i + 3), params.get(i + 4))
                        {
                            let c = TermColor::TrueColor(Rgb(r as u8, g as u8, b as u8));
                            if is_fg {
                                grid.fg = c;
                            } else {
                                grid.bg = c;
                            }
                            i += 4;
                        }
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }

    fn handle_osc(&mut self, byte: u8, grid: &mut TerminalGrid, events: &mut Vec<TerminalEvent>) {
        match byte {
            0x07 => {
                self.dispatch_osc(grid, events);
                self.state = ParseState::Ground;
            }
            0x1b => self.state = ParseState::OscEsc,
            _ => {
                if self.osc_buf.len() < 2048 {
                    self.osc_buf.push(byte);
                }
            }
        }
    }

    fn dispatch_osc(&self, grid: &mut TerminalGrid, events: &mut Vec<TerminalEvent>) {
        let Ok(raw) = std::str::from_utf8(&self.osc_buf) else {
            return;
        };
        let Some((code, payload)) = raw.split_once(';') else {
            return;
        };
        match code {
            "0" | "2" => {
                let title = payload.trim();
                if !title.is_empty() {
                    events.push(TerminalEvent::TitleChanged(title.to_string()));
                }
            }
            "7" => {
                if let Some(path) = parse_osc7_path(payload) {
                    events.push(TerminalEvent::CwdChanged(path));
                }
            }
            "8" => {
                if let Some(link) = parse_osc8(payload) {
                    grid.set_active_hyperlink(link);
                }
            }
            "11" => {
                if let Some(rgb) = parse_osc_color(payload) {
                    events.push(TerminalEvent::BackgroundChanged(Some(rgb)));
                }
            }
            "111" => {
                events.push(TerminalEvent::BackgroundChanged(None));
            }
            _ => {}
        }
    }
}

fn parse_osc7_path(payload: &str) -> Option<String> {
    let rest = payload.strip_prefix("file://")?;
    let slash = rest.find('/')?;
    let raw_path = &rest[slash..];
    let decoded = percent_decode(raw_path);
    if let Some(home) = dirs::home_dir()
        && let Some(home_str) = home.to_str()
        && let Some(rel) = decoded.strip_prefix(home_str)
    {
        if rel.is_empty() {
            return Some("~".to_string());
        }
        return Some(format!("~{rel}"));
    }
    Some(decoded)
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn parse_osc_color(payload: &str) -> Option<Rgb> {
    if let Some(hex) = payload.strip_prefix('#')
        && hex.len() == 6
    {
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        return Some(Rgb(r, g, b));
    }
    if let Some(rgb) = payload.strip_prefix("rgb:") {
        let parts: Vec<&str> = rgb.split('/').collect();
        if parts.len() == 3 {
            let parse_comp = |s: &str| -> Option<u8> {
                let val = u16::from_str_radix(s, 16).ok()?;
                Some(if s.len() <= 2 {
                    val as u8
                } else {
                    (val >> 8) as u8
                })
            };
            return Some(Rgb(
                parse_comp(parts[0])?,
                parse_comp(parts[1])?,
                parse_comp(parts[2])?,
            ));
        }
    }
    None
}

#[cfg(test)]
#[path = "tests/parser.rs"]
mod tests;
