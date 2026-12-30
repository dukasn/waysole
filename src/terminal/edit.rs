use super::grid::{AltScreenBackup, Cell, CellKind, Cursor, SavedCursor, TermColor, TerminalGrid};
use super::snapshot::trim_blank_tail;
use super::width::{classify_char, classify_grapheme};
use unicode_segmentation::UnicodeSegmentation;

impl TerminalGrid {
    fn blank_cell(&self) -> Cell {
        Cell {
            ch: ' ',
            suffix: String::new(),
            kind: CellKind::Single,
            link_id: None,
            fg: self.fg,
            bg: self.bg,
            bold: false,
            dim: false,
            italic: false,
            underline: false,
            inverse: false,
        }
    }

    pub(super) fn repair_wide_at(&mut self, row: usize, col: usize) {
        if row >= self.rows || col >= self.cols {
            return;
        }
        let idx = row * self.cols + col;
        let blank = self.blank_cell();
        match self.cells[idx].kind {
            CellKind::Single => {}
            CellKind::WideLead => {
                self.cells[idx] = blank.clone();
                if col + 1 < self.cols && self.cells[idx + 1].is_wide_trail() {
                    self.cells[idx + 1] = blank;
                }
            }
            CellKind::WideTrail => {
                self.cells[idx] = blank.clone();
                if col > 0 && self.cells[idx - 1].is_wide_lead() {
                    self.cells[idx - 1] = blank;
                }
            }
            CellKind::WrapSpacer => {
                self.cells[idx] = blank;
            }
        }
    }

    pub(super) fn repair_row_wide_cells(&mut self, row: usize) {
        if row >= self.rows {
            return;
        }
        let start = row * self.cols;
        let wrapped = self.row_wrapped.get(row).copied().unwrap_or(false);
        let blank = self.blank_cell();
        for c in 0..self.cols {
            let idx = start + c;
            match self.cells[idx].kind {
                CellKind::Single => {}
                CellKind::WideLead => {
                    if c + 1 >= self.cols || !self.cells[idx + 1].is_wide_trail() {
                        self.cells[idx] = blank.clone();
                    }
                }
                CellKind::WideTrail => {
                    if c == 0 || !self.cells[idx - 1].is_wide_lead() {
                        self.cells[idx] = blank.clone();
                    }
                }
                CellKind::WrapSpacer => {
                    if !wrapped || c + 1 != self.cols {
                        self.cells[idx] = blank.clone();
                    }
                }
            }
        }
    }

    pub(super) fn put_char(&mut self, ch: char) {
        if !ch.is_ascii()
            && let Some((prev_row, prev_col)) = self.last_written_cell
            && prev_row < self.rows
            && prev_col < self.cols
        {
            let prev_idx = prev_row * self.cols + prev_col;
            if matches!(
                self.cells[prev_idx].kind,
                CellKind::Single | CellKind::WideLead
            ) {
                let (old_width, mut candidate) = {
                    let previous = &self.cells[prev_idx];
                    let mut text = String::with_capacity(
                        previous.ch.len_utf8() + previous.suffix.len() + ch.len_utf8(),
                    );
                    text.push(previous.ch);
                    text.push_str(&previous.suffix);
                    (previous.display_span(), text)
                };
                candidate.push(ch);
                if UnicodeSegmentation::graphemes(candidate.as_str(), true).count() == 1 {
                    let new_width = classify_grapheme(&candidate).width as usize;
                    self.cells[prev_idx].suffix.push(ch);

                    if new_width == 2 && old_width == 1 {
                        if prev_col + 1 < self.cols {
                            self.repair_wide_at(prev_row, prev_col + 1);
                            self.cells[prev_idx].kind = CellKind::WideLead;
                            let trail = Cell::wide_trail_from(&self.cells[prev_idx]);
                            self.cells[prev_idx + 1] = trail;
                            if self.cursor.row == prev_row
                                && !self.cursor.pending_wrap
                                && self.cursor.col == prev_col + 1
                            {
                                if prev_col + 2 < self.cols {
                                    self.cursor.col = prev_col + 2;
                                } else {
                                    self.cursor.col = self.cols - 1;
                                    self.cursor.pending_wrap = true;
                                }
                            }
                        } else if self.auto_wrap {
                            // Expanded grapheme no longer fits in the final column:
                            // move it to column 0 of the next row with a WrapSpacer.
                            let mut expanded = self.cells[prev_idx].clone();
                            expanded.kind = CellKind::WideLead;
                            let trail = Cell::wide_trail_from(&expanded);
                            self.cells[prev_idx] = Cell::wrap_spacer(self.fg, self.bg);
                            self.row_wrapped[prev_row] = true;
                            self.cursor.row = prev_row;
                            self.cursor.col = 0;
                            self.cursor.pending_wrap = false;
                            self.line_feed_internal();
                            let new_row = self.cursor.row;
                            self.repair_wide_at(new_row, 0);
                            self.repair_wide_at(new_row, 1);
                            let new_idx = new_row * self.cols;
                            self.cells[new_idx] = expanded;
                            self.cells[new_idx + 1] = trail;
                            self.last_written_cell = Some((new_row, 0));
                            self.cursor.col = 2.min(self.cols - 1);
                            self.cursor.pending_wrap = 2 >= self.cols;
                        }
                    } else if new_width == 1 && old_width == 2 {
                        self.cells[prev_idx].kind = CellKind::Single;
                        if prev_col + 1 < self.cols && self.cells[prev_idx + 1].is_wide_trail() {
                            self.cells[prev_idx + 1] = self.blank_cell();
                        }
                        if self.cursor.row == prev_row {
                            if self.cursor.pending_wrap && prev_col + 2 == self.cols {
                                self.cursor.col = prev_col + 1;
                                self.cursor.pending_wrap = false;
                            } else if !self.cursor.pending_wrap && self.cursor.col == prev_col + 2 {
                                self.cursor.col = prev_col + 1;
                            }
                        }
                    }
                    return;
                }
            }
        }

        let w = classify_char(ch).width as usize;
        if w == 0 {
            return;
        }

        if self.cursor.pending_wrap {
            if self.auto_wrap {
                self.row_wrapped[self.cursor.row] = true;
                self.cursor.col = 0;
                self.line_feed_internal();
            }
            self.cursor.pending_wrap = false;
        }

        if w == 2 && self.cursor.col + 2 > self.cols {
            if self.auto_wrap {
                let row = self.cursor.row;
                let last_col = self.cols - 1;
                self.repair_wide_at(row, last_col);
                self.cells[row * self.cols + last_col] = Cell::wrap_spacer(self.fg, self.bg);
                self.row_wrapped[row] = true;
                self.cursor.col = 0;
                self.line_feed_internal();
            } else {
                // DECAWM disabled: a 2-column glyph cannot fit in the final column.
                self.repair_wide_at(self.cursor.row, self.cursor.col);
                self.last_written_cell = None;
                return;
            }
        }

        let row = self.cursor.row;
        let col = self.cursor.col;
        self.repair_wide_at(row, col);
        if w == 2 {
            self.repair_wide_at(row, col + 1);
        }

        let idx = row * self.cols + col;
        let cell = Cell {
            ch,
            suffix: String::new(),
            kind: if w == 2 {
                CellKind::WideLead
            } else {
                CellKind::Single
            },
            link_id: self.active_hyperlink,
            fg: self.fg,
            bg: self.bg,
            bold: self.bold,
            dim: self.dim,
            italic: self.italic,
            underline: self.underline,
            inverse: self.inverse,
        };
        if w == 2 {
            let trail = Cell::wide_trail_from(&cell);
            self.cells[idx] = cell;
            self.cells[idx + 1] = trail;
        } else {
            self.cells[idx] = cell;
        }
        self.last_written_cell = Some((row, col));

        if col + w < self.cols {
            self.cursor.col = col + w;
            self.cursor.pending_wrap = false;
        } else {
            self.cursor.col = self.cols - 1;
            self.cursor.pending_wrap = true;
        }
    }

    pub(super) fn backspace(&mut self) {
        self.cursor.pending_wrap = false;
        self.cursor.col = self.cursor.col.saturating_sub(1);
        self.last_written_cell = None;
    }

    pub(super) fn tab(&mut self) {
        self.cursor.pending_wrap = false;
        let next_tab = ((self.cursor.col / 8) + 1) * 8;
        self.cursor.col = next_tab.min(self.cols - 1);
        self.last_written_cell = None;
    }

    pub(super) fn carriage_return(&mut self) {
        self.cursor.pending_wrap = false;
        self.cursor.col = 0;
        self.last_written_cell = None;
    }

    pub(super) fn line_feed(&mut self) {
        self.cursor.pending_wrap = false;
        self.last_written_cell = None;
        self.line_feed_internal();
    }

    fn line_feed_internal(&mut self) {
        if self.cursor.row == self.scroll_bottom {
            self.scroll_up(1);
        } else if self.cursor.row + 1 < self.rows {
            self.cursor.row += 1;
        }
    }

    pub(super) fn next_line(&mut self) {
        self.cursor.pending_wrap = false;
        self.cursor.col = 0;
        self.last_written_cell = None;
        self.line_feed_internal();
    }

    pub(super) fn reverse_index(&mut self) {
        self.cursor.pending_wrap = false;
        self.last_written_cell = None;
        if self.cursor.row == self.scroll_top {
            self.scroll_down(1);
        } else if self.cursor.row > 0 {
            self.cursor.row -= 1;
        }
    }

    pub(super) fn move_cursor_up(&mut self, count: usize) {
        self.cursor.pending_wrap = false;
        self.cursor.row = self.cursor.row.saturating_sub(count.max(1));
        self.last_written_cell = None;
    }

    pub(super) fn move_cursor_down(&mut self, count: usize) {
        self.cursor.pending_wrap = false;
        self.cursor.row = (self.cursor.row + count.max(1)).min(self.rows - 1);
        self.last_written_cell = None;
    }

    pub(super) fn move_cursor_right(&mut self, count: usize) {
        self.cursor.pending_wrap = false;
        self.cursor.col = (self.cursor.col + count.max(1)).min(self.cols - 1);
        self.last_written_cell = None;
    }

    pub(super) fn move_cursor_left(&mut self, count: usize) {
        self.cursor.pending_wrap = false;
        self.cursor.col = self.cursor.col.saturating_sub(count.max(1));
        self.last_written_cell = None;
    }

    pub(super) fn move_cursor_next_line(&mut self, count: usize) {
        self.cursor.pending_wrap = false;
        self.cursor.col = 0;
        self.cursor.row = (self.cursor.row + count.max(1)).min(self.rows - 1);
        self.last_written_cell = None;
    }

    pub(super) fn move_cursor_prev_line(&mut self, count: usize) {
        self.cursor.pending_wrap = false;
        self.cursor.col = 0;
        self.cursor.row = self.cursor.row.saturating_sub(count.max(1));
        self.last_written_cell = None;
    }

    pub(super) fn set_cursor_col(&mut self, col: usize) {
        self.cursor.pending_wrap = false;
        self.cursor.col = col.min(self.cols - 1);
        self.last_written_cell = None;
    }

    pub(super) fn set_cursor_row(&mut self, row: usize) {
        self.cursor.pending_wrap = false;
        self.cursor.row = row.min(self.rows - 1);
        self.last_written_cell = None;
    }

    pub(super) fn set_cursor_pos(&mut self, row: usize, col: usize) {
        self.cursor.pending_wrap = false;
        self.cursor.row = row.min(self.rows - 1);
        self.cursor.col = col.min(self.cols - 1);
        self.last_written_cell = None;
    }

    pub(super) fn set_cursor_visible(&mut self, visible: bool) {
        self.cursor.visible = visible;
    }

    pub(super) fn set_auto_wrap(&mut self, enabled: bool) {
        self.auto_wrap = enabled;
        if !enabled {
            self.cursor.pending_wrap = false;
        }
    }

    pub(super) fn set_application_cursor_keys(&mut self, enabled: bool) {
        self.application_cursor_keys = enabled;
    }

    pub(super) fn set_bracketed_paste(&mut self, enabled: bool) {
        self.bracketed_paste = enabled;
    }

    pub(super) fn save_cursor(&mut self) {
        self.saved_cursor = SavedCursor {
            col: self.cursor.col,
            row: self.cursor.row,
            pending_wrap: self.cursor.pending_wrap,
            fg: self.fg,
            bg: self.bg,
            bold: self.bold,
            dim: self.dim,
            italic: self.italic,
            underline: self.underline,
            inverse: self.inverse,
        };
    }

    pub(super) fn restore_cursor(&mut self) {
        let saved = self.saved_cursor;
        self.cursor.col = saved.col.min(self.cols - 1);
        self.cursor.row = saved.row.min(self.rows - 1);
        self.cursor.pending_wrap = saved.pending_wrap && self.cursor.col + 1 == self.cols;
        self.fg = saved.fg;
        self.bg = saved.bg;
        self.bold = saved.bold;
        self.dim = saved.dim;
        self.italic = saved.italic;
        self.underline = saved.underline;
        self.inverse = saved.inverse;
        self.last_written_cell = None;
    }

    fn clear_row_range(&mut self, row: usize, start_col: usize, end_col: usize) {
        let start_col = start_col.min(self.cols);
        let end_col = end_col.min(self.cols);
        if start_col >= end_col || row >= self.rows {
            return;
        }
        self.repair_wide_at(row, start_col);
        self.repair_wide_at(row, end_col - 1);
        let row_start = row * self.cols;
        let blank = self.blank_cell();
        self.cells[row_start + start_col..row_start + end_col].fill(blank);
        if end_col == self.cols {
            self.row_wrapped[row] = false;
        }
    }

    pub(super) fn erase_in_display(&mut self, mode: usize) {
        self.cursor.pending_wrap = false;
        self.last_written_cell = None;
        match mode {
            0 => {
                self.clear_row_range(self.cursor.row, self.cursor.col, self.cols);
                for r in (self.cursor.row + 1)..self.rows {
                    self.clear_row_range(r, 0, self.cols);
                }
            }
            1 => {
                for r in 0..self.cursor.row {
                    self.clear_row_range(r, 0, self.cols);
                }
                self.clear_row_range(self.cursor.row, 0, self.cursor.col + 1);
            }
            2 | 3 => {
                let blank = self.blank_cell();
                self.cells.fill(blank);
                self.row_wrapped.fill(false);
                if mode == 3 {
                    self.scrollback.clear();
                    self.selection = None;
                    self.set_viewport_top(0);
                    self.prune_hyperlinks();
                } else if self.viewport_top() >= self.visible_history_len() {
                    // Clearing the live screen should reveal its next prompt even
                    // when scroll-past-end had left the viewport below it.
                    self.set_viewport_top(self.visible_history_len());
                }
            }
            _ => {}
        }
    }

    pub(super) fn erase_in_line(&mut self, mode: usize) {
        self.cursor.pending_wrap = false;
        self.last_written_cell = None;
        let row = self.cursor.row;
        let col = self.cursor.col;
        match mode {
            0 => self.clear_row_range(row, col, self.cols),
            1 => self.clear_row_range(row, 0, col + 1),
            2 => self.clear_row_range(row, 0, self.cols),
            _ => {}
        }
    }

    pub(super) fn erase_chars(&mut self, count: usize) {
        self.cursor.pending_wrap = false;
        self.last_written_cell = None;
        let end = (self.cursor.col + count.max(1)).min(self.cols);
        self.clear_row_range(self.cursor.row, self.cursor.col, end);
    }

    pub(super) fn delete_chars(&mut self, count: usize) {
        self.cursor.pending_wrap = false;
        self.last_written_cell = None;
        let row = self.cursor.row;
        let col = self.cursor.col;
        let del = count.max(1).min(self.cols - col);
        self.repair_wide_at(row, col);
        if col + del < self.cols {
            self.repair_wide_at(row, col + del);
        }
        let row_start = row * self.cols;
        let row_end = row_start + self.cols;
        let cur = row_start + col;
        let moved: Vec<Cell> = self.cells[cur + del..row_end].to_vec();
        self.cells[cur..cur + moved.len()].clone_from_slice(&moved);
        let blank = self.blank_cell();
        self.cells[row_end - del..row_end].fill(blank);
        self.row_wrapped[row] = false;
        self.repair_row_wide_cells(row);
    }

    pub(super) fn insert_chars(&mut self, count: usize) {
        self.cursor.pending_wrap = false;
        self.last_written_cell = None;
        let row = self.cursor.row;
        let col = self.cursor.col;
        let ins = count.max(1).min(self.cols - col);
        self.repair_wide_at(row, col);
        let row_start = row * self.cols;
        let row_end = row_start + self.cols;
        let cur = row_start + col;
        for idx in (cur + ins..row_end).rev() {
            self.cells[idx] = self.cells[idx - ins].clone();
        }
        let blank = self.blank_cell();
        self.cells[cur..cur + ins].fill(blank);
        self.row_wrapped[row] = false;
        self.repair_row_wide_cells(row);
    }

    pub(super) fn insert_lines(&mut self, count: usize) {
        self.cursor.pending_wrap = false;
        self.last_written_cell = None;
        if self.cursor.row < self.scroll_top || self.cursor.row > self.scroll_bottom {
            return;
        }
        let saved_top = self.scroll_top;
        self.scroll_top = self.cursor.row;
        self.scroll_down(count.max(1));
        self.scroll_top = saved_top;
        self.cursor.col = 0;
    }

    pub(super) fn delete_lines(&mut self, count: usize) {
        self.cursor.pending_wrap = false;
        self.last_written_cell = None;
        if self.cursor.row < self.scroll_top || self.cursor.row > self.scroll_bottom {
            return;
        }
        let saved_top = self.scroll_top;
        self.scroll_top = self.cursor.row;
        self.scroll_up(count.max(1));
        self.scroll_top = saved_top;
        self.cursor.col = 0;
    }

    pub(super) fn scroll_up_region(&mut self, count: usize) {
        self.cursor.pending_wrap = false;
        self.last_written_cell = None;
        self.scroll_up(count.max(1));
    }

    pub(super) fn scroll_down_region(&mut self, count: usize) {
        self.cursor.pending_wrap = false;
        self.last_written_cell = None;
        self.scroll_down(count.max(1));
    }

    pub(super) fn set_scroll_region(&mut self, top: usize, bottom: usize) {
        if top < bottom && bottom < self.rows {
            self.scroll_top = top;
            self.scroll_bottom = bottom;
        } else {
            self.scroll_top = 0;
            self.scroll_bottom = self.rows - 1;
        }
        self.cursor.col = 0;
        self.cursor.row = 0;
        self.cursor.pending_wrap = false;
        self.last_written_cell = None;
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

    pub(super) fn enter_alt_screen(&mut self) {
        if self.alt_screen.is_some() {
            return;
        }
        let main = std::mem::replace(
            &mut self.cells,
            vec![Cell::default(); self.cols * self.rows],
        );
        let main_wrapped = std::mem::replace(&mut self.row_wrapped, vec![false; self.rows]);
        self.alt_screen = Some(AltScreenBackup {
            cols: self.cols,
            rows: self.rows,
            cells: main,
            row_wrapped: main_wrapped,
            cursor: self.cursor,
            saved_cursor: self.saved_cursor,
            scroll_top: self.scroll_top,
            scroll_bottom: self.scroll_bottom,
            auto_wrap: self.auto_wrap,
            application_cursor_keys: self.application_cursor_keys,
            bracketed_paste: self.bracketed_paste,
            active_hyperlink: self.active_hyperlink,
        });
        self.cursor = Cursor::default();
        self.saved_cursor = SavedCursor::default();
        self.last_written_cell = None;
        self.active_hyperlink = None;
        self.auto_wrap = true;
        self.application_cursor_keys = false;
        self.bracketed_paste = false;
        self.scroll_top = 0;
        self.scroll_bottom = self.rows - 1;
        self.viewport_top = 0;
        self.h_scroll_offset = 0;
        self.selection = None;
    }

    pub(super) fn leave_alt_screen(&mut self) {
        if let Some(backup) = self.alt_screen.take() {
            let mut restored = vec![Cell::default(); self.cols * self.rows];
            let mut restored_wrapped = vec![false; self.rows];
            let copy_rows = backup.rows.min(self.rows);
            let copy_cols = backup.cols.min(self.cols);
            for (r, wrapped) in restored_wrapped.iter_mut().enumerate().take(copy_rows) {
                *wrapped = backup.row_wrapped.get(r).copied().unwrap_or(false);
                let src_start = r * backup.cols;
                let dst_start = r * self.cols;
                restored[dst_start..dst_start + copy_cols]
                    .clone_from_slice(&backup.cells[src_start..src_start + copy_cols]);
            }
            self.cells = restored;
            self.row_wrapped = restored_wrapped;
            for r in 0..self.rows {
                self.repair_row_wide_cells(r);
            }
            self.cursor = backup.cursor;
            self.cursor.col = self.cursor.col.min(self.cols - 1);
            self.cursor.row = self.cursor.row.min(self.rows - 1);
            self.cursor.pending_wrap = self.cursor.pending_wrap && self.cursor.col + 1 == self.cols;
            self.saved_cursor = backup.saved_cursor;
            self.auto_wrap = backup.auto_wrap;
            self.application_cursor_keys = backup.application_cursor_keys;
            self.bracketed_paste = backup.bracketed_paste;
            self.active_hyperlink = backup.active_hyperlink;
            if backup.scroll_top < backup.scroll_bottom && backup.scroll_bottom < self.rows {
                self.scroll_top = backup.scroll_top;
                self.scroll_bottom = backup.scroll_bottom;
            } else {
                self.scroll_top = 0;
                self.scroll_bottom = self.rows - 1;
            }
            self.last_written_cell = None;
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
