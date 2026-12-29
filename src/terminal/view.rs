use super::grid::{Cell, TerminalGrid};

impl TerminalGrid {
    pub fn visible_history_len(&self) -> usize {
        if self.alt_screen.is_some() {
            0
        } else {
            self.scrollback.len()
        }
    }

    /// The last valid top row, including optional blank space below the live screen.
    pub fn max_viewport_top(&self) -> usize {
        if self.alt_screen.is_some() {
            return 0;
        }
        let past_end = if self.allow_scroll_past_end {
            self.rows.saturating_sub(1)
        } else {
            0
        };
        self.scrollback.len().saturating_add(past_end)
    }

    pub fn viewport_top(&self) -> usize {
        self.viewport_top.min(self.max_viewport_top())
    }

    pub fn set_viewport_top(&mut self, top: usize) {
        self.viewport_top = top.min(self.max_viewport_top());
    }

    pub fn past_end_rows(&self) -> usize {
        self.viewport_top()
            .saturating_sub(self.visible_history_len())
    }

    /// Move the viewport by terminal rows. Positive deltas move toward older output.
    pub fn scroll_view(&mut self, delta: i32) {
        if self.alt_screen.is_some() {
            return;
        }
        let top = self.viewport_top();
        let next = if delta >= 0 {
            top.saturating_sub(delta as usize)
        } else {
            top.saturating_add(delta.unsigned_abs() as usize)
        };
        self.set_viewport_top(next);
    }

    pub fn view_abs_line(&self, view_row: usize) -> usize {
        self.viewport_top().saturating_add(view_row)
    }

    pub fn view_to_abs(&self, view_row: usize, view_col: usize) -> (usize, usize) {
        let abs_line = self.view_abs_line(view_row);
        let col = (view_col + self.h_scroll_offset).min(self.cols.saturating_sub(1));
        (abs_line, col)
    }

    pub fn clear_selection(&mut self) {
        self.selection = None;
    }

    pub fn select_all(&mut self) {
        let history = if self.alt_screen.is_some() {
            0
        } else {
            self.scrollback.len()
        };
        self.set_selection((0, 0), (history + self.rows - 1, self.cols - 1));
    }

    pub fn set_selection(&mut self, anchor: (usize, usize), head: (usize, usize)) {
        self.selection = Some((anchor, head));
    }

    pub fn select_word_at(&mut self, view_row: usize, view_col: usize) {
        let (abs_line, mut col) = self.view_to_abs(view_row, view_col);
        let row = self.abs_row_slice(abs_line);
        if col >= row.len() {
            self.selection = None;
            return;
        }
        if row[col].is_wide_trail() && col > 0 {
            col -= 1;
        }
        if row[col].is_wrap_spacer() {
            self.selection = Some(((abs_line, col), (abs_line, col)));
            return;
        }
        let is_word =
            |ch: char| ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.' | '/' | '~' | ':');
        if !is_word(row[col].ch) {
            let end = if row[col].is_wide_lead() && col + 1 < row.len() {
                col + 1
            } else {
                col
            };
            self.selection = Some(((abs_line, col), (abs_line, end)));
            return;
        }
        let mut start = col;
        while start > 0 && !row[start - 1].is_non_character() && is_word(row[start - 1].ch) {
            start -= 1;
        }
        let mut end = col;
        while end + 1 < row.len() && !row[end + 1].is_non_character() && is_word(row[end + 1].ch) {
            end += 1;
        }
        if row[end].is_wide_lead() && end + 1 < row.len() {
            end += 1;
        }
        self.selection = Some(((abs_line, start), (abs_line, end)));
    }

    pub fn select_line_at(&mut self, view_row: usize) {
        let abs_line = self.view_abs_line(view_row);
        self.selection = Some(((abs_line, 0), (abs_line, self.cols.saturating_sub(1))));
    }

    fn normalized_selection(&self) -> Option<((usize, usize), (usize, usize))> {
        let (a, b) = self.selection?;
        if a <= b { Some((a, b)) } else { Some((b, a)) }
    }

    pub fn is_selected(&self, abs_line: usize, col: usize) -> bool {
        let Some((start, end)) = self.normalized_selection() else {
            return false;
        };
        (abs_line, col) >= start && (abs_line, col) <= end
    }

    /// Returns the inclusive viewport-relative column range `(c0, c1)` selected on `abs_line`.
    pub fn row_selection_range(
        &self,
        abs_line: usize,
        h_off: usize,
        visible_cols: usize,
    ) -> Option<(usize, usize)> {
        if visible_cols == 0 {
            return None;
        }
        let (start, end) = self.normalized_selection()?;
        if abs_line < start.0 || abs_line > end.0 {
            return None;
        }
        let max_col_excl = h_off + visible_cols;
        let c_start = if abs_line == start.0 { start.1 } else { 0 };
        let c_end_incl = if abs_line == end.0 {
            end.1
        } else {
            max_col_excl.saturating_sub(1)
        };
        let vis_start = c_start.max(h_off);
        let vis_end_incl = c_end_incl.min(max_col_excl.saturating_sub(1));
        if vis_start <= vis_end_incl {
            Some((vis_start - h_off, vis_end_incl - h_off))
        } else {
            None
        }
    }

    pub fn selected_text(&self) -> Option<String> {
        let (start, end) = self.normalized_selection()?;
        let mut out = String::new();
        for abs_line in start.0..=end.0 {
            let (row, wrapped) = self.abs_row_with_wrap(abs_line);
            let mut c_start = if abs_line == start.0 { start.1 } else { 0 };
            let c_end = if abs_line == end.0 {
                end.1.min(row.len().saturating_sub(1))
            } else {
                row.len().saturating_sub(1)
            };
            if c_start < row.len() && row[c_start].is_wide_trail() && c_start > 0 {
                c_start -= 1;
            }
            let mut line = String::new();
            if c_start < row.len() && c_start <= c_end {
                for cell in &row[c_start..=c_end] {
                    if !cell.is_non_character() {
                        line.push(cell.ch);
                        line.push_str(&cell.suffix);
                    }
                }
            }
            if abs_line != end.0 || c_end + 1 >= row.len() {
                while line.ends_with(' ') {
                    line.pop();
                }
            }
            out.push_str(&line);
            if abs_line < end.0 && !wrapped {
                out.push('\n');
            }
        }
        if out.is_empty() { None } else { Some(out) }
    }

    fn abs_row_slice(&self, abs_line: usize) -> &[Cell] {
        self.abs_row_with_wrap(abs_line).0
    }

    pub(super) fn abs_row_with_wrap(&self, abs_line: usize) -> (&[Cell], bool) {
        let sb_len = if self.alt_screen.is_some() {
            0
        } else {
            self.scrollback.len()
        };
        if abs_line < sb_len {
            let (ref row, w) = self.scrollback[abs_line];
            let len = row.len().min(self.cols);
            (&row[..len], w)
        } else if abs_line >= sb_len + self.rows {
            (&[], false)
        } else {
            let screen_row = (abs_line - sb_len).min(self.rows - 1);
            let start = screen_row * self.cols;
            let w = self.row_wrapped.get(screen_row).copied().unwrap_or(false);
            (&self.cells[start..start + self.cols], w)
        }
    }

    pub fn row_slice(&self, view_row: usize) -> &[Cell] {
        self.abs_row_slice(self.view_abs_line(view_row))
    }

    pub fn preview_rows(&self, max_rows: usize, max_cols: usize) -> Vec<&[Cell]> {
        if max_rows == 0 || max_cols == 0 {
            return Vec::new();
        }
        let scrollback_len = if self.alt_screen.is_some() {
            0
        } else {
            self.scrollback.len()
        };
        let last = (0..scrollback_len + self.rows).rev().find(|&index| {
            self.abs_row_slice(index)
                .iter()
                .any(|cell| !cell.is_non_character() && (cell.ch != ' ' || !cell.suffix.is_empty()))
        });
        let Some(last) = last else {
            return Vec::new();
        };
        let start = (last + 1).saturating_sub(max_rows);
        (start..=last)
            .map(|index| {
                let row = self.abs_row_slice(index);
                &row[..row.len().min(max_cols).min(self.viewport_cols)]
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/scrolling.rs"]
mod tests;
