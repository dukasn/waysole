use super::snapshot::trim_blank_tail;
use crate::color::Rgb;
use std::collections::VecDeque;

const DEFAULT_SCROLLBACK: usize = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TermColor {
    DefaultFg,
    DefaultBg,
    Indexed(u8),
    TrueColor(Rgb),
}

#[derive(Clone, Debug)]
pub struct Cell {
    pub ch: char,
    pub suffix: String,
    pub fg: TermColor,
    pub bg: TermColor,
    pub bold: bool,
    pub dim: bool,
    pub italic: bool,
    pub underline: bool,
    pub inverse: bool,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            ch: ' ',
            suffix: String::new(),
            fg: TermColor::DefaultFg,
            bg: TermColor::DefaultBg,
            bold: false,
            dim: false,
            italic: false,
            underline: false,
            inverse: false,
        }
    }
}

#[derive(Clone, Debug)]
pub enum TerminalEvent {
    TitleChanged(String),
    CwdChanged(String),
    BackgroundChanged(Option<Rgb>),
    Bell,
    Exited,
}

pub struct TerminalGrid {
    pub cols: usize,
    pub viewport_cols: usize,
    pub rows: usize,
    pub cells: Vec<Cell>,
    pub row_wrapped: Vec<bool>,
    pub scrollback: VecDeque<(Vec<Cell>, bool)>,
    pub max_scrollback: usize,
    /// Top visible row: 0 is the oldest history row, history length is the live screen.
    pub(super) viewport_top: usize,
    pub allow_scroll_past_end: bool,
    pub h_scroll_offset: usize,
    pub selection: Option<((usize, usize), (usize, usize))>,
    pub cursor_x: usize,
    pub cursor_y: usize,
    pub cursor_visible: bool,
    pub(super) saved_cursor: (usize, usize),
    pub(super) scroll_top: usize,
    pub(super) scroll_bottom: usize,
    pub(super) alt_screen: Option<(Vec<Cell>, Vec<bool>, usize, usize)>,
    pub(super) fg: TermColor,
    pub(super) bg: TermColor,
    pub(super) bold: bool,
    pub(super) dim: bool,
    pub(super) italic: bool,
    pub(super) underline: bool,
    pub(super) inverse: bool,
}

impl TerminalGrid {
    pub fn new(cols: usize, rows: usize) -> Self {
        let cols = cols.max(10);
        let rows = rows.max(4);
        Self {
            cols,
            viewport_cols: cols,
            rows,
            cells: vec![Cell::default(); cols * rows],
            row_wrapped: vec![false; rows],
            scrollback: VecDeque::with_capacity(256),
            max_scrollback: DEFAULT_SCROLLBACK,
            viewport_top: 0,
            allow_scroll_past_end: false,
            h_scroll_offset: 0,
            selection: None,
            cursor_x: 0,
            cursor_y: 0,
            cursor_visible: true,
            saved_cursor: (0, 0),
            scroll_top: 0,
            scroll_bottom: rows - 1,
            alt_screen: None,
            fg: TermColor::DefaultFg,
            bg: TermColor::DefaultBg,
            bold: false,
            dim: false,
            italic: false,
            underline: false,
            inverse: false,
        }
    }

    pub fn set_max_scrollback(&mut self, max: usize) {
        let clamped = max.clamp(500, 50_000);
        let previous_len = self.scrollback.len();
        let was_following_output = self.viewport_top == previous_len;
        self.max_scrollback = clamped;
        while self.scrollback.len() > clamped {
            self.scrollback.pop_front();
        }
        let removed = previous_len - self.scrollback.len();
        self.viewport_top = if was_following_output {
            self.scrollback.len()
        } else {
            self.viewport_top.saturating_sub(removed)
        };
        self.set_viewport_top(self.viewport_top);
    }

    pub fn set_scroll_past_end(&mut self, enabled: bool) {
        self.allow_scroll_past_end = enabled;
        self.set_viewport_top(self.viewport_top);
    }

    pub fn max_h_scroll(&self) -> usize {
        self.cols.saturating_sub(self.viewport_cols)
    }

    pub fn scroll_horizontal(&mut self, delta: i32) {
        let max_h = self.max_h_scroll();
        self.h_scroll_offset =
            (self.h_scroll_offset as i32 + delta).clamp(0, max_h as i32) as usize;
    }

    pub fn resize(&mut self, new_cols: usize, new_rows: usize, reflow: bool) {
        let new_cols = new_cols.max(10);
        let new_rows = new_rows.max(4);
        self.viewport_cols = new_cols;

        if self.alt_screen.is_some() || !reflow {
            let was_following_output = self.viewport_top == self.scrollback.len();
            let target_cols = if reflow {
                new_cols
            } else {
                self.cols.max(new_cols)
            };
            if target_cols == self.cols && new_rows == self.rows {
                self.h_scroll_offset = self.h_scroll_offset.min(self.max_h_scroll());
                return;
            }
            let mut next = vec![Cell::default(); target_cols * new_rows];
            let mut next_wrapped = vec![false; new_rows];
            let copy_rows = self.rows.min(new_rows);
            let copy_cols = self.cols.min(target_cols);
            for r in 0..copy_rows {
                next_wrapped[r] = self.row_wrapped.get(r).copied().unwrap_or(false);
                for c in 0..copy_cols {
                    next[r * target_cols + c] = self.cells[r * self.cols + c].clone();
                }
            }
            self.cells = next;
            self.row_wrapped = next_wrapped;
            self.cols = target_cols;
            self.rows = new_rows;
            self.cursor_x = self.cursor_x.min(target_cols - 1);
            self.cursor_y = self.cursor_y.min(new_rows - 1);
            self.scroll_top = 0;
            self.scroll_bottom = new_rows - 1;
            if was_following_output {
                self.viewport_top = self.scrollback.len();
            }
            self.set_viewport_top(self.viewport_top);
            self.h_scroll_offset = self.h_scroll_offset.min(self.max_h_scroll());
            return;
        }

        self.h_scroll_offset = 0;
        if new_cols == self.cols && new_rows == self.rows {
            return;
        }
        self.reflow(new_cols, new_rows);
    }

    fn reflow(&mut self, new_cols: usize, new_rows: usize) {
        let is_blank = |cell: &Cell| {
            cell.ch == ' '
                && cell.suffix.is_empty()
                && cell.fg == TermColor::DefaultFg
                && cell.bg == TermColor::DefaultBg
                && !cell.bold
                && !cell.dim
                && !cell.italic
                && !cell.underline
                && !cell.inverse
        };

        let mut last_screen_row = self.cursor_y.min(self.rows - 1);
        for r in (0..self.rows).rev() {
            let start = r * self.cols;
            if self.cells[start..start + self.cols]
                .iter()
                .any(|c| !is_blank(c))
            {
                last_screen_row = last_screen_row.max(r);
                break;
            }
        }

        let mut logical_lines: Vec<(Vec<Cell>, Option<usize>)> = Vec::new();
        let mut cur_cells: Vec<Cell> = Vec::new();
        let mut cur_cursor: Option<usize> = None;
        let mut prev_wrapped = false;

        let sb_len = self.scrollback.len();
        let previous_view_top = self.viewport_top();
        let was_following_output = previous_view_top == sb_len;
        let previous_past_end = previous_view_top.saturating_sub(sb_len);
        let mut view_anchor = None;
        let total_rows = sb_len + last_screen_row + 1;
        for idx in 0..total_rows {
            let (row_slice, wrapped, is_cursor_row) = if idx < sb_len {
                let (ref cells, w) = self.scrollback[idx];
                (cells.as_slice(), w, false)
            } else {
                let sr = idx - sb_len;
                let start = sr * self.cols;
                (
                    &self.cells[start..start + self.cols],
                    self.row_wrapped.get(sr).copied().unwrap_or(false),
                    sr == self.cursor_y,
                )
            };

            if !prev_wrapped && idx > 0 {
                let keep_min = cur_cursor.map(|c| c + 1).unwrap_or(0);
                while cur_cells.len() > keep_min && cur_cells.last().is_some_and(is_blank) {
                    cur_cells.pop();
                }
                logical_lines.push((std::mem::take(&mut cur_cells), cur_cursor.take()));
            }

            if idx == previous_view_top && previous_view_top < sb_len {
                view_anchor = Some((logical_lines.len(), cur_cells.len()));
            }

            if is_cursor_row {
                cur_cursor = Some(cur_cells.len() + self.cursor_x.min(self.cols - 1));
            }
            cur_cells.extend_from_slice(row_slice);
            prev_wrapped = wrapped;
        }

        let keep_min = cur_cursor.map(|c| c + 1).unwrap_or(0);
        while cur_cells.len() > keep_min && cur_cells.last().is_some_and(is_blank) {
            cur_cells.pop();
        }
        logical_lines.push((cur_cells, cur_cursor));

        let mut physical: Vec<(Vec<Cell>, bool)> = Vec::new();
        let mut new_cursor = (0usize, 0usize);
        let mut reflowed_view_top = None;
        for (line_index, (line, cursor_col)) in logical_lines.into_iter().enumerate() {
            if let Some((anchor_line, anchor_col)) = view_anchor
                && line_index == anchor_line
            {
                let last_chunk = line.len().saturating_sub(1) / new_cols;
                reflowed_view_top = Some(physical.len() + (anchor_col / new_cols).min(last_chunk));
            }
            if line.is_empty() {
                if cursor_col.is_some() {
                    new_cursor = (0, physical.len());
                }
                physical.push((vec![Cell::default(); new_cols], false));
                continue;
            }
            let total_chunks = line.len().div_ceil(new_cols);
            for chunk_idx in 0..total_chunks {
                let start = chunk_idx * new_cols;
                let end = (start + new_cols).min(line.len());
                let mut row_cells = vec![Cell::default(); new_cols];
                row_cells[..(end - start)].clone_from_slice(&line[start..end]);
                let wrapped = chunk_idx + 1 < total_chunks;
                let row_num = physical.len();
                if let Some(c) = cursor_col
                    && c >= start
                    && (c < start + new_cols || !wrapped)
                {
                    new_cursor = ((c - start).min(new_cols - 1), row_num);
                }
                physical.push((row_cells, wrapped));
            }
        }

        self.scrollback.clear();
        let overflow = physical.len().saturating_sub(new_rows);
        let sb_skip = overflow.saturating_sub(self.max_scrollback);
        for (row_cells, wrapped) in physical.iter().take(overflow).skip(sb_skip) {
            self.scrollback
                .push_back((trim_blank_tail(row_cells), *wrapped));
        }

        let mut next_cells = vec![Cell::default(); new_cols * new_rows];
        let mut next_wrapped = vec![false; new_rows];
        for (i, (row_cells, wrapped)) in physical.into_iter().skip(overflow).enumerate() {
            if i >= new_rows {
                break;
            }
            next_cells[i * new_cols..(i + 1) * new_cols].clone_from_slice(&row_cells);
            next_wrapped[i] = wrapped;
        }

        self.cols = new_cols;
        self.rows = new_rows;
        self.cells = next_cells;
        self.row_wrapped = next_wrapped;
        self.cursor_x = new_cursor.0.min(new_cols - 1);
        self.cursor_y = new_cursor.1.saturating_sub(overflow).min(new_rows - 1);
        self.scroll_top = 0;
        self.scroll_bottom = new_rows - 1;
        self.viewport_top = if was_following_output {
            self.scrollback.len()
        } else if previous_past_end > 0 {
            self.scrollback.len().saturating_add(previous_past_end)
        } else {
            reflowed_view_top
                .unwrap_or_default()
                .saturating_sub(sb_skip)
        };
        self.set_viewport_top(self.viewport_top);
    }
}
