use super::links::{HyperlinkId, HyperlinkTable};
use super::snapshot::trim_blank_tail;
use super::width::classify_cell;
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CellKind {
    #[default]
    Single,
    WideLead,
    WideTrail,
    WrapSpacer,
}

#[derive(Clone, Debug)]
pub struct Cell {
    pub ch: char,
    pub suffix: String,
    pub kind: CellKind,
    pub link_id: Option<HyperlinkId>,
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
            kind: CellKind::Single,
            link_id: None,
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

impl Cell {
    pub fn is_wide_lead(&self) -> bool {
        self.kind == CellKind::WideLead
    }

    pub fn is_wide_trail(&self) -> bool {
        self.kind == CellKind::WideTrail
    }

    pub fn is_wrap_spacer(&self) -> bool {
        self.kind == CellKind::WrapSpacer
    }

    pub fn is_non_character(&self) -> bool {
        matches!(self.kind, CellKind::WideTrail | CellKind::WrapSpacer)
    }

    pub fn display_span(&self) -> usize {
        if self.kind == CellKind::WideLead {
            2
        } else {
            1
        }
    }

    pub fn emoji_presentation(&self) -> bool {
        !self.is_non_character() && classify_cell(self.ch, &self.suffix).emoji_presentation
    }

    pub fn is_blank_default(&self) -> bool {
        self.kind == CellKind::Single
            && self.ch == ' '
            && self.suffix.is_empty()
            && self.link_id.is_none()
            && self.fg == TermColor::DefaultFg
            && self.bg == TermColor::DefaultBg
            && !self.bold
            && !self.dim
            && !self.italic
            && !self.underline
            && !self.inverse
    }

    pub(super) fn wide_trail_from(lead: &Cell) -> Self {
        Self {
            ch: '\0',
            suffix: String::new(),
            kind: CellKind::WideTrail,
            link_id: lead.link_id,
            fg: lead.fg,
            bg: lead.bg,
            bold: lead.bold,
            dim: lead.dim,
            italic: lead.italic,
            underline: lead.underline,
            inverse: lead.inverse,
        }
    }

    pub(super) fn wrap_spacer(fg: TermColor, bg: TermColor) -> Self {
        Self {
            ch: ' ',
            suffix: String::new(),
            kind: CellKind::WrapSpacer,
            link_id: None,
            fg,
            bg,
            bold: false,
            dim: false,
            italic: false,
            underline: false,
            inverse: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Cursor {
    pub col: usize,
    pub row: usize,
    pub pending_wrap: bool,
    pub visible: bool,
}

impl Default for Cursor {
    fn default() -> Self {
        Self {
            col: 0,
            row: 0,
            pending_wrap: false,
            visible: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SavedCursor {
    pub col: usize,
    pub row: usize,
    pub pending_wrap: bool,
    pub fg: TermColor,
    pub bg: TermColor,
    pub bold: bool,
    pub dim: bool,
    pub italic: bool,
    pub underline: bool,
    pub inverse: bool,
}

impl Default for SavedCursor {
    fn default() -> Self {
        Self {
            col: 0,
            row: 0,
            pending_wrap: false,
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

pub(super) struct AltScreenBackup {
    pub cols: usize,
    pub rows: usize,
    pub cells: Vec<Cell>,
    pub row_wrapped: Vec<bool>,
    pub cursor: Cursor,
    pub saved_cursor: SavedCursor,
    pub scroll_top: usize,
    pub scroll_bottom: usize,
    pub auto_wrap: bool,
    pub application_cursor_keys: bool,
    pub bracketed_paste: bool,
    pub active_hyperlink: Option<HyperlinkId>,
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
    pub(super) cursor: Cursor,
    pub(super) saved_cursor: SavedCursor,
    pub(super) last_written_cell: Option<(usize, usize)>,
    pub(super) auto_wrap: bool,
    pub(super) application_cursor_keys: bool,
    pub(super) bracketed_paste: bool,
    pub(super) scroll_top: usize,
    pub(super) scroll_bottom: usize,
    pub(super) alt_screen: Option<AltScreenBackup>,
    pub(super) hyperlinks: HyperlinkTable,
    pub(super) active_hyperlink: Option<HyperlinkId>,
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
            cursor: Cursor::default(),
            saved_cursor: SavedCursor::default(),
            last_written_cell: None,
            auto_wrap: true,
            application_cursor_keys: false,
            bracketed_paste: false,
            scroll_top: 0,
            scroll_bottom: rows - 1,
            alt_screen: None,
            hyperlinks: HyperlinkTable::default(),
            active_hyperlink: None,
            fg: TermColor::DefaultFg,
            bg: TermColor::DefaultBg,
            bold: false,
            dim: false,
            italic: false,
            underline: false,
            inverse: false,
        }
    }

    pub fn cursor_col(&self) -> usize {
        self.cursor.col
    }

    pub fn cursor_row(&self) -> usize {
        self.cursor.row
    }

    pub fn cursor_visible(&self) -> bool {
        self.cursor.visible
    }

    pub fn cursor_pending_wrap(&self) -> bool {
        self.cursor.pending_wrap
    }

    pub fn application_cursor_keys(&self) -> bool {
        self.application_cursor_keys
    }

    pub fn bracketed_paste(&self) -> bool {
        self.bracketed_paste
    }

    /// Column span (`1` or `2`) of the cell currently under the cursor.
    pub fn cursor_cell_span(&self) -> usize {
        let idx = self.cursor.row * self.cols + self.cursor.col;
        self.cells.get(idx).map_or(1, Cell::display_span)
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
            for r in 0..self.rows {
                self.repair_row_wide_cells(r);
            }
            self.cursor.col = self.cursor.col.min(target_cols - 1);
            self.cursor.row = self.cursor.row.min(new_rows - 1);
            if self.cursor.col + 1 < target_cols {
                self.cursor.pending_wrap = false;
            }
            self.last_written_cell = None;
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
        let mut last_screen_row = self.cursor.row.min(self.rows - 1);
        for r in (0..self.rows).rev() {
            let start = r * self.cols;
            if self.cells[start..start + self.cols]
                .iter()
                .any(|c| !c.is_blank_default())
            {
                last_screen_row = last_screen_row.max(r);
                break;
            }
        }

        // Logical cursor offset may equal `line.len()` when `pending_wrap` was active
        // (i.e. cursor logically sits immediately after the final cell of the line).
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
                    sr == self.cursor.row,
                )
            };

            if !prev_wrapped && idx > 0 {
                let keep_min = cur_cursor.unwrap_or(0);
                while cur_cells.len() > keep_min
                    && cur_cells.last().is_some_and(Cell::is_blank_default)
                {
                    cur_cells.pop();
                }
                logical_lines.push((std::mem::take(&mut cur_cells), cur_cursor.take()));
            }

            if idx == previous_view_top && previous_view_top < sb_len {
                view_anchor = Some((logical_lines.len(), cur_cells.len()));
            }

            let row_base = cur_cells.len();
            let mut cursor_mapped = None;
            for (c, cell) in row_slice.iter().enumerate() {
                if cell.is_wrap_spacer() {
                    if is_cursor_row && c == self.cursor.col && cursor_mapped.is_none() {
                        cursor_mapped = Some(cur_cells.len());
                    }
                    continue;
                }
                if is_cursor_row && c == self.cursor.col {
                    cursor_mapped = Some(if self.cursor.pending_wrap {
                        cur_cells.len() + 1
                    } else {
                        cur_cells.len()
                    });
                }
                cur_cells.push(cell.clone());
            }
            if is_cursor_row {
                cur_cursor = Some(cursor_mapped.unwrap_or_else(|| {
                    let target = row_base + self.cursor.col;
                    if self.cursor.pending_wrap {
                        target + 1
                    } else {
                        target
                    }
                }));
            }
            prev_wrapped = wrapped;
        }

        let keep_min = cur_cursor.unwrap_or(0);
        while cur_cells.len() > keep_min && cur_cells.last().is_some_and(Cell::is_blank_default) {
            cur_cells.pop();
        }
        logical_lines.push((cur_cells, cur_cursor));

        let mut physical: Vec<(Vec<Cell>, bool)> = Vec::new();
        let mut new_cursor = (0usize, 0usize, false);
        let mut reflowed_view_top = None;

        for (line_index, (line, cursor_col)) in logical_lines.into_iter().enumerate() {
            let line_anchor = view_anchor.and_then(|(anchor_line, anchor_col)| {
                (line_index == anchor_line).then_some(anchor_col)
            });

            if line.is_empty() {
                if line_anchor.is_some() {
                    reflowed_view_top = Some(physical.len());
                }
                if cursor_col.is_some() {
                    new_cursor = (0, physical.len(), false);
                }
                physical.push((vec![Cell::default(); new_cols], false));
                continue;
            }

            let mut row_cells: Vec<Cell> = Vec::with_capacity(new_cols);
            let mut i = 0usize;
            while i < line.len() {
                let cell = &line[i];
                if cell.is_wrap_spacer() || cell.is_wide_trail() {
                    i += 1;
                    continue;
                }
                let is_wide =
                    cell.is_wide_lead() && i + 1 < line.len() && line[i + 1].is_wide_trail();
                let atom_width = if is_wide { 2 } else { 1 };

                if row_cells.len() + atom_width > new_cols {
                    if row_cells.len() < new_cols {
                        row_cells.resize(
                            new_cols,
                            Cell::wrap_spacer(TermColor::DefaultFg, TermColor::DefaultBg),
                        );
                    }
                    physical.push((row_cells, true));
                    row_cells = Vec::with_capacity(new_cols);
                }

                if let Some(anchor_col) = line_anchor
                    && reflowed_view_top.is_none()
                    && i + atom_width > anchor_col
                {
                    reflowed_view_top = Some(physical.len());
                }

                if let Some(c) = cursor_col
                    && (c == i || (is_wide && c == i + 1))
                {
                    new_cursor = (row_cells.len(), physical.len(), false);
                }

                if is_wide {
                    row_cells.push(line[i].clone());
                    row_cells.push(line[i + 1].clone());
                    i += 2;
                } else {
                    let mut single = line[i].clone();
                    single.kind = CellKind::Single;
                    row_cells.push(single);
                    i += 1;
                }
            }

            if let Some(c) = cursor_col
                && c >= line.len()
            {
                if row_cells.len() < new_cols {
                    new_cursor = (row_cells.len(), physical.len(), false);
                } else {
                    new_cursor = (new_cols - 1, physical.len(), true);
                }
            }
            if line_anchor.is_some() && reflowed_view_top.is_none() {
                reflowed_view_top = Some(physical.len());
            }

            row_cells.resize(new_cols, Cell::default());
            physical.push((row_cells, false));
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
        self.cursor.col = new_cursor.0.min(new_cols - 1);
        self.cursor.row = new_cursor.1.saturating_sub(overflow).min(new_rows - 1);
        self.cursor.pending_wrap = new_cursor.2 && self.cursor.col + 1 == new_cols;
        self.last_written_cell = None;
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

    #[cfg(test)]
    pub fn assert_invariants(&self) {
        assert!(self.cols >= 10, "cols must be >= 10, got {}", self.cols);
        assert!(self.rows >= 4, "rows must be >= 4, got {}", self.rows);
        assert_eq!(self.cells.len(), self.cols * self.rows);
        assert_eq!(self.row_wrapped.len(), self.rows);
        assert!(
            self.cursor.col < self.cols,
            "cursor col {} out of bounds for cols {}",
            self.cursor.col,
            self.cols
        );
        assert!(
            self.cursor.row < self.rows,
            "cursor row {} out of bounds for rows {}",
            self.cursor.row,
            self.rows
        );
        if self.cursor.pending_wrap {
            assert_eq!(
                self.cursor.col,
                self.cols - 1,
                "pending_wrap must only be set at the last column"
            );
        }
        assert!(self.scroll_top <= self.scroll_bottom && self.scroll_bottom < self.rows);
        assert!(self.viewport_top <= self.max_viewport_top());

        for r in 0..self.rows {
            let row = &self.cells[r * self.cols..(r + 1) * self.cols];
            assert_row_invariants(row, self.row_wrapped[r], format!("screen row {r}"));
        }
        for (i, (row, wrapped)) in self.scrollback.iter().enumerate() {
            assert_row_invariants(row, *wrapped, format!("scrollback row {i}"));
        }
    }
}

#[cfg(test)]
fn assert_row_invariants(row: &[Cell], wrapped: bool, label: String) {
    for (c, cell) in row.iter().enumerate() {
        match cell.kind {
            CellKind::Single => {}
            CellKind::WideLead => {
                assert!(
                    c + 1 < row.len() && row[c + 1].is_wide_trail(),
                    "{label} col {c}: WideLead without adjacent WideTrail"
                );
            }
            CellKind::WideTrail => {
                assert!(
                    c > 0 && row[c - 1].is_wide_lead(),
                    "{label} col {c}: orphaned WideTrail"
                );
            }
            CellKind::WrapSpacer => {
                assert!(
                    wrapped && c + 1 == row.len(),
                    "{label} col {c}: WrapSpacer only valid at final column of a wrapped row"
                );
            }
        }
    }
}
