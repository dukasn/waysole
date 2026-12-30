mod links;
mod pane;
mod preview;
mod theme;

pub use pane::TerminalSessionPane;
pub use theme::{SessionEvent, TerminalTheme};

use crate::color::Rgb;
use crate::palette::find_palette;
use crate::terminal::{
    Cell as TerminalCell, LinkMatch, PtyHandle, TermColor, TerminalEvent, TerminalGrid,
    expand_tilde, resolve_indexed_color,
};
use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
#[cfg(test)]
use preview::preview_markup;
use preview::refresh_preview;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

impl Rgb {
    fn to_rgba(self, alpha: f32) -> gtk::gdk::RGBA {
        gtk::gdk::RGBA::new(
            self.0 as f32 / 255.0,
            self.1 as f32 / 255.0,
            self.2 as f32 / 255.0,
            alpha,
        )
    }
}

pub(super) mod imp {
    use super::*;

    type SharedPty = Rc<RefCell<Option<Arc<PtyHandle>>>>;
    type ResizeCallback = Box<dyn Fn(&TerminalGrid)>;

    #[derive(Default)]
    pub struct TerminalCanvas {
        pub grid: RefCell<Option<Arc<Mutex<TerminalGrid>>>>,
        pub theme: RefCell<Option<Rc<RefCell<TerminalTheme>>>>,
        pub palette_override: RefCell<Option<String>>,
        pub pty: RefCell<Option<SharedPty>>,
        pub cell_metrics: Cell<(f64, f64)>,
        pub on_resize: RefCell<Option<ResizeCallback>>,
        pub cursor_blink_visible: Cell<bool>,
        pub cursor_blink_source: RefCell<Option<glib::SourceId>>,
        pub hovered_link: RefCell<Option<LinkMatch>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for TerminalCanvas {
        const NAME: &'static str = "WaysoleTerminalCanvas";
        type Type = super::TerminalCanvas;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for TerminalCanvas {}

    impl WidgetImpl for TerminalCanvas {
        fn size_allocate(&self, width: i32, height: i32, baseline: i32) {
            self.parent_size_allocate(width, height, baseline);
            let (cell_w, cell_h) = self.obj().measure_cell_metrics();
            let cols = ((width as f64 - 16.0) / cell_w).floor().max(10.0) as usize;
            let rows = ((height as f64 - 8.0) / cell_h).floor().max(4.0) as usize;
            let reflow = self
                .theme
                .borrow()
                .as_ref()
                .map(|t| t.borrow().wrap_on_resize)
                .unwrap_or(true);

            if let Some(grid_arc) = self.grid.borrow().as_ref()
                && let Ok(mut locked) = grid_arc.lock()
            {
                let changed = locked.viewport_cols != cols || locked.rows != rows;
                locked.resize(cols, rows, reflow);
                if changed && let Some(cb) = self.on_resize.borrow().as_ref() {
                    cb(&locked);
                }
            }
            if let Some(pty_rc) = self.pty.borrow().as_ref()
                && let Some(pty) = pty_rc.borrow().as_ref()
            {
                pty.resize(cols as u16, rows as u16);
            }
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let obj = self.obj();
            let width = obj.width() as f32;
            let height = obj.height() as f32;
            if width <= 0.0 || height <= 0.0 {
                return;
            }

            let Some(theme_rc) = self.theme.borrow().clone() else {
                return;
            };
            let Some(grid_arc) = self.grid.borrow().clone() else {
                return;
            };

            let th = theme_rc
                .borrow()
                .with_palette_override(self.palette_override.borrow().as_deref());
            snapshot.append_color(
                &th.bg.to_rgba(1.0),
                &gtk::graphene::Rect::new(0.0, 0.0, width, height),
            );

            let layout = obj.create_pango_layout(None);
            let base_desc = scaled_font_description(&th);
            layout.set_font_description(Some(&base_desc));
            let (cell_w, cell_h) = measure_layout_cell_metrics(&layout, &th);
            self.cell_metrics.set((cell_w, cell_h));

            let pad_x = 8.0;
            let pad_y = 4.0;
            let target_cols = (((width as f64 - pad_x * 2.0) / cell_w).floor() as usize).max(10);
            let target_rows = (((height as f64 - pad_y * 2.0) / cell_h).floor() as usize).max(4);

            let Ok(mut locked) = grid_arc.lock() else {
                return;
            };
            if locked.max_scrollback != th.max_scrollback {
                locked.set_max_scrollback(th.max_scrollback);
            }
            if locked.allow_scroll_past_end != th.scroll_past_end {
                locked.set_scroll_past_end(th.scroll_past_end);
                if let Some(cb) = self.on_resize.borrow().as_ref() {
                    cb(&locked);
                }
            }
            if locked.viewport_cols != target_cols || locked.rows != target_rows {
                locked.resize(target_cols, target_rows, th.wrap_on_resize);
                if let Some(cb) = self.on_resize.borrow().as_ref() {
                    cb(&locked);
                }
                if let Some(pty_rc) = self.pty.borrow().as_ref()
                    && let Some(pty_handle) = pty_rc.borrow().as_ref()
                {
                    pty_handle.resize(target_cols as u16, target_rows as u16);
                }
            }

            let visible_rows = target_rows.min(locked.rows);
            let h_off = locked.h_scroll_offset;
            let visible_cols = target_cols.min(locked.cols.saturating_sub(h_off));

            let resolve = |tc: TermColor| th.resolve_color(tc);
            let hovered_link = self.hovered_link.borrow().clone();

            let mut run_buf = String::with_capacity(128);
            for r in 0..visible_rows {
                let row = locked.row_slice(r);
                let abs_line = locked.view_abs_line(r);
                let y = pad_y + r as f64 * cell_h;

                // Pass 1: non-default cell backgrounds + selection + underlines
                for c in 0..visible_cols {
                    let Some(cell) = row.get(h_off + c) else {
                        break;
                    };
                    let mut fg_rgb = resolve(cell.fg);
                    let mut bg_rgb = resolve(cell.bg);
                    if cell.inverse {
                        std::mem::swap(&mut fg_rgb, &mut bg_rgb);
                    }
                    let x = pad_x + c as f64 * cell_w;
                    if bg_rgb != th.bg {
                        snapshot.append_color(
                            &bg_rgb.to_rgba(1.0),
                            &gtk::graphene::Rect::new(
                                x as f32,
                                y as f32,
                                (cell_w + 0.5) as f32,
                                (cell_h + 0.5) as f32,
                            ),
                        );
                    }
                    if cell.underline {
                        snapshot.append_color(
                            &fg_rgb.to_rgba(1.0),
                            &gtk::graphene::Rect::new(
                                x as f32,
                                (y + cell_h - 1.5) as f32,
                                cell_w as f32,
                                1.0,
                            ),
                        );
                    }
                }

                if let Some((sel_c0, sel_c1)) =
                    locked.row_selection_range(abs_line, h_off, visible_cols)
                {
                    let x0 = (pad_x + sel_c0 as f64 * cell_w).round() as f32;
                    let x1 = (pad_x + (sel_c1 + 1) as f64 * cell_w).round() as f32;
                    let y0 = y.round() as f32;
                    let y1 = (pad_y + (r + 1) as f64 * cell_h).round() as f32;
                    snapshot.append_color(
                        &Rgb(53, 132, 228).to_rgba(0.35),
                        &gtk::graphene::Rect::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0)),
                    );
                }

                if let Some(link) = hovered_link.as_ref() {
                    let link_rgba = Rgb(53, 132, 228).to_rgba(0.95);
                    for (link_c0, link_c1) in
                        link.row_highlight_ranges(abs_line, h_off, visible_cols)
                    {
                        let x0 = (pad_x + link_c0 as f64 * cell_w) as f32;
                        let width = ((link_c1 - link_c0 + 1) as f64 * cell_w) as f32;
                        snapshot.append_color(
                            &link_rgba,
                            &gtk::graphene::Rect::new(x0, (y + cell_h - 1.5) as f32, width, 1.5),
                        );
                    }
                }

                // Pass 2: batched ASCII runs and complete Unicode grapheme clusters.
                let mut c = 0usize;
                while c < visible_cols {
                    let Some(first) = row.get(h_off + c) else {
                        break;
                    };
                    if (first.ch == ' ' && first.suffix.is_empty()) || first.is_non_character() {
                        c += 1;
                        continue;
                    }

                    let mut fg_rgb = resolve(first.fg);
                    let mut bg_rgb = resolve(first.bg);
                    if first.inverse {
                        std::mem::swap(&mut fg_rgb, &mut bg_rgb);
                    }
                    if first.dim {
                        fg_rgb = Rgb(
                            ((fg_rgb.0 as u16 + th.bg.0 as u16) / 2) as u8,
                            ((fg_rgb.1 as u16 + th.bg.1 as u16) / 2) as u8,
                            ((fg_rgb.2 as u16 + th.bg.2 as u16) / 2) as u8,
                        );
                    }

                    let mut run_desc = base_desc.clone();
                    if first.emoji_presentation() {
                        run_desc.set_family("Noto Color Emoji");
                    }
                    if first.bold {
                        run_desc.set_weight(gtk::pango::Weight::Bold);
                    }
                    if first.italic {
                        run_desc.set_style(gtk::pango::Style::Italic);
                    }
                    layout.set_font_description(Some(&run_desc));

                    let x = pad_x + c as f64 * cell_w;
                    let rgba = fg_rgb.to_rgba(1.0);
                    if first.ch.is_ascii() && first.suffix.is_empty() {
                        run_buf.clear();
                        run_buf.push(first.ch);
                        let mut next_c = c + 1;
                        while next_c < visible_cols {
                            let Some(next) = row.get(h_off + next_c) else {
                                break;
                            };
                            if !next.ch.is_ascii()
                                || !next.suffix.is_empty()
                                || next.is_non_character()
                                || next.fg != first.fg
                                || next.bg != first.bg
                                || next.bold != first.bold
                                || next.dim != first.dim
                                || next.italic != first.italic
                                || next.inverse != first.inverse
                            {
                                break;
                            }
                            run_buf.push(next.ch);
                            next_c += 1;
                        }
                        layout.set_text(&run_buf);
                        let (run_pango_w, _) = layout.size();
                        let actual_w = run_pango_w as f64 / gtk::pango::SCALE as f64;
                        let expected_w = run_buf.len() as f64 * cell_w;
                        if run_buf.len() == 1 || (actual_w - expected_w).abs() <= 0.25 {
                            snapshot.save();
                            snapshot.translate(&gtk::graphene::Point::new(x as f32, y as f32));
                            snapshot.append_layout(&layout, &rgba);
                            snapshot.restore();
                        } else {
                            let mut glyph_buf = [0u8; 4];
                            for (offset, ch) in run_buf.chars().enumerate() {
                                if ch == ' ' {
                                    continue;
                                }
                                let gx = pad_x + (c + offset) as f64 * cell_w;
                                layout.set_text(ch.encode_utf8(&mut glyph_buf));
                                snapshot.save();
                                snapshot.translate(&gtk::graphene::Point::new(gx as f32, y as f32));
                                snapshot.append_layout(&layout, &rgba);
                                snapshot.restore();
                            }
                        }
                        c = next_c;
                    } else {
                        run_buf.clear();
                        run_buf.push(first.ch);
                        run_buf.push_str(&first.suffix);
                        layout.set_text(&run_buf);
                        let is_box_or_block = matches!(first.ch as u32, 0x2500..=0x259F);
                        if is_box_or_block
                            && first.suffix.is_empty()
                            && draw_box_drawing_char(
                                snapshot, first.ch, x, y, cell_w, cell_h, &rgba,
                            )
                        {
                            c += 1;
                            continue;
                        }
                        snapshot.save();
                        if is_box_or_block {
                            snapshot.translate(&gtk::graphene::Point::new(x as f32, y as f32));
                        } else {
                            let cell_span = first.display_span() as f64;
                            let box_w = cell_span * cell_w;
                            let (ink_rect, _) = layout.pixel_extents();
                            let ink_w = (ink_rect.width() as f64).max(1.0);
                            let ink_h = (ink_rect.height() as f64).max(1.0);
                            let scale = (box_w / ink_w).min(cell_h / ink_h).min(1.0);
                            let draw_x =
                                x + (box_w - ink_w * scale) / 2.0 - ink_rect.x() as f64 * scale;
                            let draw_y = if scale < 0.999 {
                                y + (cell_h - ink_h * scale) / 2.0 - ink_rect.y() as f64 * scale
                            } else {
                                y
                            };
                            snapshot.translate(&gtk::graphene::Point::new(
                                draw_x as f32,
                                draw_y as f32,
                            ));
                            if scale < 0.999 {
                                snapshot.scale(scale as f32, scale as f32);
                            }
                        }
                        snapshot.append_layout(&layout, &rgba);
                        snapshot.restore();
                        c += first.display_span();
                    }
                }
            }

            let cursor_row = locked.cursor_row();
            let cursor_view_row = cursor_row.saturating_sub(locked.past_end_rows());
            if locked.cursor_visible()
                && locked.viewport_top() >= locked.visible_history_len()
                && locked.past_end_rows() <= cursor_row
                && cursor_view_row < visible_rows
                && self.cursor_blink_visible.get()
            {
                let cur_col = locked.cursor_col();
                if cur_col >= h_off && cur_col - h_off < target_cols {
                    let cx = (pad_x + (cur_col - h_off) as f64 * cell_w) as f32;
                    let cy = (pad_y + cursor_view_row as f64 * cell_h) as f32;
                    let cursor_w = (locked.cursor_cell_span() as f64 * cell_w) as f32;
                    let color = th.cursor_color.unwrap_or(th.fg);
                    let rect = cursor_rect(
                        &th.cursor_shape,
                        th.cursor_thickness,
                        cx,
                        cy,
                        cursor_w,
                        cell_h as f32,
                    );
                    if obj.has_focus() {
                        snapshot.append_color(&color.to_rgba(0.85), &rect);
                    } else if th.cursor_shape != "block" {
                        snapshot.append_color(&color.to_rgba(0.5), &rect);
                    } else {
                        append_cursor_outline(snapshot, &rect, &color.to_rgba(0.8));
                    }
                }
            }
        }
    }
}

gtk::glib::wrapper! {
    pub struct TerminalCanvas(ObjectSubclass<imp::TerminalCanvas>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl TerminalCanvas {
    fn new() -> Self {
        let canvas: Self = gtk::glib::Object::new();
        canvas.imp().cursor_blink_visible.set(true);
        canvas
    }

    fn reset_cursor_blink(&self) {
        let imp = self.imp();
        if let Some(source) = imp.cursor_blink_source.borrow_mut().take() {
            source.remove();
        }
        imp.cursor_blink_visible.set(true);
        self.queue_draw();

        let Some(theme) = imp.theme.borrow().clone() else {
            return;
        };
        let settings = self.settings();
        let mode = theme.borrow().cursor_blinking.clone();
        let timeout = settings.gtk_cursor_blink_timeout();
        let active = self.has_focus()
            && self.is_mapped()
            && self
                .root()
                .and_downcast::<gtk::Window>()
                .is_some_and(|window| window.is_active());
        if !cursor_should_blink(
            &mode,
            settings.is_gtk_cursor_blink(),
            settings.is_gtk_enable_animations(),
            timeout,
            active,
        ) {
            return;
        }

        let half_cycle =
            Duration::from_millis((settings.gtk_cursor_blink_time().max(2) / 2) as u64);
        let timeout = Duration::from_secs(timeout as u64);
        let start = Instant::now();
        let weak = self.downgrade();
        let source = glib::timeout_add_local(half_cycle.min(timeout), move || {
            let Some(area) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            let imp = area.imp();
            let elapsed = start.elapsed();
            if elapsed >= timeout || !area.has_focus() || !area.is_mapped() {
                imp.cursor_blink_source.borrow_mut().take();
                if !imp.cursor_blink_visible.replace(true) {
                    area.queue_draw();
                }
                return glib::ControlFlow::Break;
            }
            let visible = cursor_blink_visible(elapsed, half_cycle);
            if imp.cursor_blink_visible.replace(visible) != visible {
                area.queue_draw();
            }
            glib::ControlFlow::Continue
        });
        *imp.cursor_blink_source.borrow_mut() = Some(source);
    }

    fn effective_theme(&self) -> Option<TerminalTheme> {
        let imp = self.imp();
        let theme = imp.theme.borrow();
        let theme = theme.as_ref()?;
        Some(
            theme
                .borrow()
                .with_palette_override(imp.palette_override.borrow().as_deref()),
        )
    }

    pub(super) fn set_hovered_link(&self, link: Option<LinkMatch>) {
        let mut slot = self.imp().hovered_link.borrow_mut();
        if *slot == link {
            return;
        }
        let cursor_name = if link.is_some() { "pointer" } else { "text" };
        let tooltip = link.as_ref().map(|m| m.target.display_label());
        *slot = link;
        drop(slot);
        self.set_cursor_from_name(Some(cursor_name));
        self.set_tooltip_text(tooltip.as_deref());
        self.queue_draw();
    }

    pub(super) fn measure_cell_metrics(&self) -> (f64, f64) {
        if let Some(th) = self.effective_theme() {
            let layout = self.create_pango_layout(None);
            let base_desc = scaled_font_description(&th);
            layout.set_font_description(Some(&base_desc));
            let metrics = measure_layout_cell_metrics(&layout, &th);
            self.imp().cell_metrics.set(metrics);
            return metrics;
        }
        let (cell_w, cell_h) = self.imp().cell_metrics.get();
        if cell_w > 0.0 && cell_h > 0.0 {
            (cell_w, cell_h)
        } else {
            (9.5, 18.0)
        }
    }
}

fn scaled_font_description(th: &TerminalTheme) -> gtk::pango::FontDescription {
    let mut base_desc = gtk::pango::FontDescription::from_string(&th.font_desc);
    let base_pt = if base_desc.size() > 0 {
        base_desc.size() as f64 / gtk::pango::SCALE as f64
    } else {
        11.0
    };
    let scaled_pt = (base_pt * (th.zoom_percent as f64 / 100.0)).max(6.0);
    base_desc.set_size((scaled_pt * gtk::pango::SCALE as f64) as i32);
    base_desc
}

fn measure_layout_cell_metrics(layout: &gtk::pango::Layout, th: &TerminalTheme) -> (f64, f64) {
    layout.set_text("M");
    let (raw_w, raw_h) = layout.size();
    let (m_w, m_h) = if raw_w > 0 && raw_h > 0 {
        (
            raw_w as f64 / gtk::pango::SCALE as f64,
            raw_h as f64 / gtk::pango::SCALE as f64,
        )
    } else {
        let (pw, ph) = layout.pixel_size();
        (pw as f64, ph as f64)
    };
    let cell_w = (m_w * th.column_spacing).max(6.0);
    let cell_h = (m_h * th.line_spacing).max(10.0);
    (cell_w, cell_h)
}

fn cursor_blink_visible(elapsed: Duration, half_cycle: Duration) -> bool {
    (elapsed.as_millis() / half_cycle.as_millis()).is_multiple_of(2)
}

fn cursor_should_blink(
    mode: &str,
    system_blink: bool,
    animations: bool,
    timeout: i32,
    active: bool,
) -> bool {
    let enabled = match mode {
        "on" => true,
        "off" => false,
        _ => system_blink,
    };
    enabled && animations && timeout > 0 && active
}

fn cursor_rect(
    shape: &str,
    thickness: u32,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) -> gtk::graphene::Rect {
    let thickness = thickness.clamp(1, 6) as f32;
    match shape {
        "beam" => gtk::graphene::Rect::new(x, y, thickness.min(width), height),
        "underline" => {
            let thickness = thickness.min(height);
            gtk::graphene::Rect::new(x, y + height - thickness, width, thickness)
        }
        _ => gtk::graphene::Rect::new(x, y, width, height),
    }
}

fn append_cursor_outline(
    snapshot: &gtk::Snapshot,
    rect: &gtk::graphene::Rect,
    color: &gtk::gdk::RGBA,
) {
    let edge = 1.5_f32.min(rect.width()).min(rect.height());
    let x = rect.x();
    let y = rect.y();
    let width = rect.width();
    let height = rect.height();
    for border in [
        gtk::graphene::Rect::new(x, y, width, edge),
        gtk::graphene::Rect::new(x, y + height - edge, width, edge),
        gtk::graphene::Rect::new(x, y + edge, edge, (height - edge * 2.0).max(0.0)),
        gtk::graphene::Rect::new(
            x + width - edge,
            y + edge,
            edge,
            (height - edge * 2.0).max(0.0),
        ),
    ] {
        snapshot.append_color(color, &border);
    }
}

struct PreviewCache {
    markup: String,
    fallback: String,
    labels: Vec<glib::WeakRef<gtk::Label>>,
}

impl PreviewCache {
    fn new(fallback: &str) -> Self {
        Self {
            markup: String::new(),
            fallback: glib::markup_escape_text(fallback).to_string(),
            labels: Vec::new(),
        }
    }

    fn display_markup(&self) -> &str {
        if self.markup.is_empty() {
            &self.fallback
        } else {
            &self.markup
        }
    }

    fn publish(&mut self) {
        let content = if self.markup.is_empty() {
            &self.fallback
        } else {
            &self.markup
        };
        self.labels.retain(|weak| {
            if let Some(label) = weak.upgrade() {
                if label.label().as_str() != content {
                    label.set_markup(content);
                }
                true
            } else {
                false
            }
        });
    }
}

fn xterm_modifier_param(shift: bool, alt: bool, ctrl: bool) -> u8 {
    1 + u8::from(shift) + (u8::from(alt) << 1) + (u8::from(ctrl) << 2)
}

fn encode_key(
    keyval: gtk::gdk::Key,
    ctrl: bool,
    shift: bool,
    alt: bool,
    app_cursor_keys: bool,
) -> Option<Vec<u8>> {
    use gtk::gdk::Key;
    let modifier = xterm_modifier_param(shift, alt, ctrl);

    match keyval {
        Key::Return | Key::KP_Enter => {
            return Some(if alt {
                b"\x1b\r".to_vec()
            } else {
                b"\r".to_vec()
            });
        }
        Key::BackSpace => {
            return Some(match (ctrl, alt) {
                (true, true) => b"\x1b\x08".to_vec(),
                (true, false) => b"\x08".to_vec(),
                (false, true) => b"\x1b\x7f".to_vec(),
                (false, false) => b"\x7f".to_vec(),
            });
        }
        Key::Tab => {
            return Some(if shift {
                b"\x1b[Z".to_vec()
            } else if alt {
                b"\x1b\t".to_vec()
            } else {
                b"\t".to_vec()
            });
        }
        Key::ISO_Left_Tab => return Some(b"\x1b[Z".to_vec()),
        Key::Escape => {
            return Some(if alt {
                b"\x1b\x1b".to_vec()
            } else {
                b"\x1b".to_vec()
            });
        }
        Key::Up | Key::Down | Key::Right | Key::Left | Key::Home | Key::End => {
            let final_byte = match keyval {
                Key::Up => 'A',
                Key::Down => 'B',
                Key::Right => 'C',
                Key::Left => 'D',
                Key::Home => 'H',
                Key::End => 'F',
                _ => unreachable!(),
            };
            if modifier > 1 {
                return Some(format!("\x1b[1;{modifier}{final_byte}").into_bytes());
            }
            let prefix = if app_cursor_keys { "\x1bO" } else { "\x1b[" };
            return Some(format!("{prefix}{final_byte}").into_bytes());
        }
        Key::F1 | Key::F2 | Key::F3 | Key::F4 => {
            let final_byte = match keyval {
                Key::F1 => 'P',
                Key::F2 => 'Q',
                Key::F3 => 'R',
                Key::F4 => 'S',
                _ => unreachable!(),
            };
            if modifier > 1 {
                return Some(format!("\x1b[1;{modifier}{final_byte}").into_bytes());
            }
            return Some(format!("\x1bO{final_byte}").into_bytes());
        }
        Key::Insert
        | Key::Delete
        | Key::Page_Up
        | Key::Page_Down
        | Key::F5
        | Key::F6
        | Key::F7
        | Key::F8
        | Key::F9
        | Key::F10
        | Key::F11
        | Key::F12 => {
            let code = match keyval {
                Key::Insert => 2,
                Key::Delete => 3,
                Key::Page_Up => 5,
                Key::Page_Down => 6,
                Key::F5 => 15,
                Key::F6 => 17,
                Key::F7 => 18,
                Key::F8 => 19,
                Key::F9 => 20,
                Key::F10 => 21,
                Key::F11 => 23,
                Key::F12 => 24,
                _ => unreachable!(),
            };
            if modifier > 1 {
                return Some(format!("\x1b[{code};{modifier}~").into_bytes());
            }
            return Some(format!("\x1b[{code}~").into_bytes());
        }
        _ => {}
    }

    if let Some(ch) = keyval.to_unicode() {
        let mut out = Vec::with_capacity(4);
        if alt {
            out.push(0x1b);
        }
        if ctrl {
            let lower = ch.to_ascii_lowercase();
            let ctrl_byte = match lower {
                'a'..='z' => Some((lower as u8) - b'a' + 1),
                ' ' | '@' | '2' => Some(0x00),
                '[' | '3' => Some(0x1b),
                '\\' | '4' => Some(0x1c),
                ']' | '5' => Some(0x1d),
                '^' | '6' => Some(0x1e),
                '_' | '7' | '/' => Some(0x1f),
                '8' => Some(0x7f),
                _ => None,
            };
            if let Some(byte) = ctrl_byte {
                out.push(byte);
                return Some(out);
            }
        }
        let mut buf = [0u8; 4];
        out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
        return Some(out);
    }
    None
}

fn encode_paste(text: &str, bracketed: bool) -> Vec<u8> {
    let normalized = text.replace("\r\n", "\r").replace('\n', "\r");
    if !bracketed {
        return normalized.into_bytes();
    }
    let sanitized = normalized.replace("\x1b[200~", "").replace("\x1b[201~", "");
    let mut out = Vec::with_capacity(sanitized.len() + 12);
    out.extend_from_slice(b"\x1b[200~");
    out.extend_from_slice(sanitized.as_bytes());
    out.extend_from_slice(b"\x1b[201~");
    out
}

fn sync_scrollbars(
    grid: &TerminalGrid,
    hadj: &gtk::Adjustment,
    hscroll: &gtk::Scrollbar,
    vadj: &gtk::Adjustment,
    vscroll: &gtk::Scrollbar,
    syncing: &Cell<bool>,
) {
    syncing.set(true);
    let max_h = grid.max_h_scroll();
    hadj.configure(
        grid.h_scroll_offset as f64,
        0.0,
        grid.cols as f64,
        1.0,
        grid.viewport_cols as f64,
        grid.viewport_cols as f64,
    );
    hscroll.set_visible(max_h > 0);

    let max_top = grid.max_viewport_top();
    vadj.configure(
        grid.viewport_top() as f64,
        0.0,
        max_top.saturating_add(grid.rows) as f64,
        1.0,
        grid.rows as f64,
        grid.rows as f64,
    );
    vscroll.set_visible(max_top > 0);
    syncing.set(false);
}

fn draw_box_drawing_char(
    snapshot: &gtk::Snapshot,
    ch: char,
    x: f64,
    y: f64,
    cell_w: f64,
    cell_h: f64,
    color: &gtk::gdk::RGBA,
) -> bool {
    let stroke = (cell_w * 0.13).clamp(1.2, 2.2);
    let half = stroke / 2.0;
    let cx = x + cell_w / 2.0;
    let cy = y + cell_h / 2.0;

    let (up, down, left, right) = match ch {
        '─' => (false, false, true, true),
        '│' => (true, true, false, false),
        '┌' => (false, true, false, true),
        '┐' => (false, true, true, false),
        '└' => (true, false, false, true),
        '┘' => (true, false, true, false),
        '├' => (true, true, false, true),
        '┤' => (true, true, true, false),
        '┬' => (false, true, true, true),
        '┴' => (true, false, true, true),
        '┼' => (true, true, true, true),
        '╭' | '╮' | '╯' | '╰' => {
            let bounds = gtk::graphene::Rect::new(x as f32, y as f32, cell_w as f32, cell_h as f32);
            let ctx = snapshot.append_cairo(&bounds);
            ctx.set_source_rgba(
                color.red() as f64,
                color.green() as f64,
                color.blue() as f64,
                color.alpha() as f64,
            );
            ctx.set_line_width(stroke);
            let r = (cell_w.min(cell_h) * 0.45).min(4.5);
            match ch {
                '╭' => {
                    ctx.move_to(cx, y + cell_h);
                    ctx.line_to(cx, cy + r);
                    ctx.arc(
                        cx + r,
                        cy + r,
                        r,
                        std::f64::consts::PI,
                        1.5 * std::f64::consts::PI,
                    );
                    ctx.line_to(x + cell_w, cy);
                }
                '╮' => {
                    ctx.move_to(x, cy);
                    ctx.line_to(cx - r, cy);
                    ctx.arc(
                        cx - r,
                        cy + r,
                        r,
                        1.5 * std::f64::consts::PI,
                        2.0 * std::f64::consts::PI,
                    );
                    ctx.line_to(cx, y + cell_h);
                }
                '╯' => {
                    ctx.move_to(cx, y);
                    ctx.line_to(cx, cy - r);
                    ctx.arc(cx - r, cy - r, r, 0.0, 0.5 * std::f64::consts::PI);
                    ctx.line_to(x, cy);
                }
                '╰' => {
                    ctx.move_to(cx, y);
                    ctx.line_to(cx, cy - r);
                    ctx.arc_negative(
                        cx + r,
                        cy - r,
                        r,
                        std::f64::consts::PI,
                        0.5 * std::f64::consts::PI,
                    );
                    ctx.line_to(x + cell_w, cy);
                }
                _ => unreachable!(),
            }
            let _ = ctx.stroke();
            return true;
        }
        _ => return false,
    };

    if up {
        let h = if down { cell_h } else { cell_h / 2.0 + half };
        snapshot.append_color(
            color,
            &gtk::graphene::Rect::new((cx - half) as f32, y as f32, stroke as f32, h as f32),
        );
    } else if down {
        snapshot.append_color(
            color,
            &gtk::graphene::Rect::new(
                (cx - half) as f32,
                (cy - half) as f32,
                stroke as f32,
                (cell_h / 2.0 + half) as f32,
            ),
        );
    }

    if left {
        let w = if right { cell_w } else { cell_w / 2.0 + half };
        snapshot.append_color(
            color,
            &gtk::graphene::Rect::new(x as f32, (cy - half) as f32, w as f32, stroke as f32),
        );
    } else if right {
        snapshot.append_color(
            color,
            &gtk::graphene::Rect::new(
                (cx - half) as f32,
                (cy - half) as f32,
                (cell_w / 2.0 + half) as f32,
                stroke as f32,
            ),
        );
    }
    true
}

fn point_to_cell(x: f64, y: f64, cell_w: f64, cell_h: f64) -> (usize, usize) {
    let pad_x = 8.0;
    let pad_y = 4.0;
    let col = ((x - pad_x) / cell_w.max(1.0)).floor().max(0.0) as usize;
    let row = ((y - pad_y) / cell_h.max(1.0)).floor().max(0.0) as usize;
    (row, col)
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
