use super::grid::{Cell, TermColor, TerminalGrid};
use super::snapshot::trim_blank_tail;
use unicode_segmentation::UnicodeSegmentation;

impl TerminalGrid {
    fn blank_cell(&self) -> Cell {
        Cell {
            ch: ' ',
            suffix: String::new(),
            fg: self.fg,
            bg: self.bg,
            bold: false,
            dim: false,
            italic: false,
            underline: false,
            inverse: false,
        }
    }

    pub(super) fn put_char(&mut self, ch: char) {
        if !ch.is_ascii()
            && let Some(idx) = self.previous_cell_index()
        {
            let (old_width, mut candidate) = {
                let previous = &self.cells[idx];
                let mut text = String::new();
                text.push(previous.ch);
                text.push_str(&previous.suffix);
                (grapheme_display_width(&text), text)
            };
            candidate.push(ch);
            if UnicodeSegmentation::graphemes(candidate.as_str(), true).count() == 1 {
                let (new_width, style) = {
                    let previous = &mut self.cells[idx];
                    previous.suffix.push(ch);
                    (
                        grapheme_display_width(&candidate),
                        (
                            previous.fg,
                            previous.bg,
                            previous.bold,
                            previous.dim,
                            previous.italic,
                            previous.underline,
                            previous.inverse,
                        ),
                    )
                };
                if new_width > old_width {
                    let extra_width = new_width - old_width;
                    let col = idx % self.cols;
                    if idx / self.cols == self.cursor_y
                        && col + old_width == self.cursor_x
                        && col + new_width <= self.cols
                    {
                        let placeholder_idx = idx + old_width;
                        if placeholder_idx < self.cells.len() {
                            self.cells[placeholder_idx] = Cell {
                                ch: '\0',
                                suffix: String::new(),
                                fg: style.0,
                                bg: style.1,
                                bold: style.2,
                                dim: style.3,
                                italic: style.4,
                                underline: style.5,
                                inverse: style.6,
                            };
                            self.cursor_x += extra_width;
                        }
                    }
                }
                return;
            }
        }

        let w = char_display_width(ch);
        if w == 0 {
            return;
        }
        if self.cursor_x + w > self.cols {
            if self.cursor_y < self.row_wrapped.len() {
                self.row_wrapped[self.cursor_y] = true;
            }
            self.cursor_x = 0;
            self.line_feed();
        }
        let idx = self.cursor_y * self.cols + self.cursor_x;
        if idx < self.cells.len() {
            self.cells[idx] = Cell {
                ch,
                suffix: String::new(),
                fg: self.fg,
                bg: self.bg,
                bold: self.bold,
                dim: self.dim,
                italic: self.italic,
                underline: self.underline,
                inverse: self.inverse,
            };
        }
        if w == 2 && self.cursor_x + 1 < self.cols && idx + 1 < self.cells.len() {
            self.cells[idx + 1] = Cell {
                ch: '\0',
                suffix: String::new(),
                fg: self.fg,
                bg: self.bg,
                bold: self.bold,
                dim: self.dim,
                italic: self.italic,
                underline: self.underline,
                inverse: self.inverse,
            };
        }
        self.cursor_x += w;
    }

    fn previous_cell_index(&self) -> Option<usize> {
        let (row, mut col) = if self.cursor_x > 0 {
            (self.cursor_y, self.cursor_x - 1)
        } else if self.cursor_y > 0 && self.row_wrapped[self.cursor_y - 1] {
            let row = self.cursor_y - 1;
            let start = row * self.cols;
            let col = (0..self.cols).rev().find(|&col| {
                let ch = self.cells[start + col].ch;
                ch != ' ' && ch != '\0'
            })?;
            (row, col)
        } else {
            return None;
        };
        let idx = row * self.cols + col;
        if self.cells[idx].ch == '\0' && col > 0 {
            col -= 1;
        }
        Some(row * self.cols + col)
    }

    pub(super) fn line_feed(&mut self) {
        if self.cursor_y == self.scroll_bottom {
            self.scroll_up(1);
        } else if self.cursor_y + 1 < self.rows {
            self.cursor_y += 1;
        }
    }

    pub(super) fn reverse_index(&mut self) {
        if self.cursor_y == self.scroll_top {
            self.scroll_down(1);
        } else if self.cursor_y > 0 {
            self.cursor_y -= 1;
        }
    }

    pub(super) fn scroll_up(&mut self, count: usize) {
        let top = self.scroll_top.min(self.rows - 1);
        let bottom = self.scroll_bottom.min(self.rows - 1);
        if top > bottom {
            return;
        }
        let count = count.min(bottom - top + 1);
        for _ in 0..count {
            if top == 0 && self.alt_screen.is_none() {
                let previous_scrollback_len = self.scrollback.len();
                let was_following_output = self.viewport_top == previous_scrollback_len;
                let previous_view_top = self.viewport_top;
                let evicted = trim_blank_tail(&self.cells[0..self.cols]);
                let evicted_wrap = self.row_wrapped.first().copied().unwrap_or(false);
                self.scrollback.push_back((evicted, evicted_wrap));
                while self.scrollback.len() > self.max_scrollback {
                    self.scrollback.pop_front();
                }
                if !was_following_output {
                    let removed = previous_scrollback_len
                        .saturating_add(1)
                        .saturating_sub(self.scrollback.len());
                    self.set_viewport_top(previous_view_top.saturating_sub(removed));
                } else {
                    self.set_viewport_top(self.scrollback.len());
                }
            }
            for r in top..bottom {
                let dst = r * self.cols;
                let src = (r + 1) * self.cols;
                let (before, after) = self.cells.split_at_mut(src);
                before[dst..dst + self.cols].clone_from_slice(&after[..self.cols]);
                self.row_wrapped[r] = self.row_wrapped[r + 1];
            }
            let last_start = bottom * self.cols;
            let blank = self.blank_cell();
            self.cells[last_start..last_start + self.cols].fill(blank);
            self.row_wrapped[bottom] = false;
        }
    }

    pub(super) fn scroll_down(&mut self, count: usize) {
        let top = self.scroll_top.min(self.rows - 1);
        let bottom = self.scroll_bottom.min(self.rows - 1);
        if top > bottom {
            return;
        }
        let count = count.min(bottom - top + 1);
        for _ in 0..count {
            for r in (top + 1..=bottom).rev() {
                let dst = r * self.cols;
                let src = (r - 1) * self.cols;
                let (before, after) = self.cells.split_at_mut(dst);
                after[..self.cols].clone_from_slice(&before[src..src + self.cols]);
                self.row_wrapped[r] = self.row_wrapped[r - 1];
            }
            let first_start = top * self.cols;
            let blank = self.blank_cell();
            self.cells[first_start..first_start + self.cols].fill(blank);
            self.row_wrapped[top] = false;
        }
    }

    pub(super) fn clear_range(&mut self, start_idx: usize, end_idx: usize) {
        let blank = self.blank_cell();
        let end = end_idx.min(self.cells.len());
        if start_idx < end {
            self.cells[start_idx..end].fill(blank);
        }
    }

    pub(super) fn enter_alt_screen(&mut self) {
        if self.alt_screen.is_some() {
            return;
        }
        let main = std::mem::replace(
            &mut self.cells,
            vec![Cell::default(); self.cols * self.rows],
        );
        let main_wrapped = std::mem::replace(&mut self.row_wrapped, vec![false; self.rows]);
        self.alt_screen = Some((main, main_wrapped, self.cursor_x, self.cursor_y));
        self.cursor_x = 0;
        self.cursor_y = 0;
        self.viewport_top = 0;
        self.h_scroll_offset = 0;
        self.selection = None;
    }

    pub(super) fn leave_alt_screen(&mut self) {
        if let Some((main, main_wrapped, cx, cy)) = self.alt_screen.take() {
            let mut restored = vec![Cell::default(); self.cols * self.rows];
            let copy_len = restored.len().min(main.len());
            restored[..copy_len].clone_from_slice(&main[..copy_len]);
            self.cells = restored;
            self.row_wrapped = main_wrapped;
            self.row_wrapped.resize(self.rows, false);
            self.cursor_x = cx.min(self.cols - 1);
            self.cursor_y = cy.min(self.rows - 1);
            self.selection = None;
            self.set_viewport_top(self.scrollback.len());
        }
    }

    pub(super) fn reset_attrs(&mut self) {
        self.fg = TermColor::DefaultFg;
        self.bg = TermColor::DefaultBg;
        self.bold = false;
        self.dim = false;
        self.italic = false;
        self.underline = false;
        self.inverse = false;
    }
}

fn char_display_width(ch: char) -> usize {
    let cp = ch as u32;
    if matches!(
        cp,
        0x0300..=0x036F
            | 0x1AB0..=0x1AFF
            | 0x1DC0..=0x1DFF
            | 0x200B..=0x200F
            | 0x20D0..=0x20FF
            | 0xFE00..=0xFE0F
            | 0xE0100..=0xE01EF
            | 0x1F3FB..=0x1F3FF
            | 0xE0020..=0xE007F
    ) {
        return 0;
    }
    if matches!(
        cp,
        0x1100..=0x115F
            | 0x231A..=0x231B
            | 0x2329..=0x232A
            | 0x23E9..=0x23FA
            | 0x25FD..=0x25FE
            | 0x2600..=0x27BF
            | 0x2934..=0x2935
            | 0x2B05..=0x2B55
            | 0x2E80..=0x303E
            | 0x3040..=0xA4CF
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE10..=0xFE19
            | 0xFE30..=0xFE6F
            | 0xFF00..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x1F000..=0x1FAFF
            | 0x20000..=0x2FFFF
            | 0x30000..=0x3FFFF
    ) {
        return 2;
    }
    1
}

fn grapheme_display_width(grapheme: &str) -> usize {
    if grapheme.contains('\u{20e3}') {
        return 2;
    }
    grapheme.chars().map(char_display_width).max().unwrap_or(0)
}
