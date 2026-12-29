use super::grid::{Cell, CellKind, TermColor, TerminalGrid};
use crate::color::Rgb;

impl TerminalGrid {
    pub fn encode_snapshot(&self) -> Vec<u8> {
        let mut last_screen_row: Option<usize> = None;
        for r in (0..self.rows).rev() {
            let start = r * self.cols;
            if self.cells[start..start + self.cols]
                .iter()
                .any(|c| !c.is_blank_default())
            {
                last_screen_row = Some(r);
                break;
            }
        }

        let mut screen_count = last_screen_row.map(|r| r + 1).unwrap_or(0);
        if self.alt_screen.is_none() && last_screen_row == Some(self.cursor.row) && screen_count > 0
        {
            screen_count -= 1;
        }
        let total = self.scrollback.len() + screen_count;
        let skip = total.saturating_sub(1000);
        let kept = total - skip;

        let mut out = Vec::with_capacity(kept * 64 + 8);
        out.extend_from_slice(b"WSB2");
        out.extend_from_slice(&(kept as u32).to_le_bytes());

        let write_color = |buf: &mut Vec<u8>, c: TermColor| match c {
            TermColor::DefaultFg => buf.push(0),
            TermColor::DefaultBg => buf.push(1),
            TermColor::Indexed(idx) => {
                buf.push(2);
                buf.push(idx);
            }
            TermColor::TrueColor(Rgb(r, g, b)) => {
                buf.push(3);
                buf.extend_from_slice(&[r, g, b]);
            }
        };

        for idx in skip..total {
            let (row_slice, wrapped) = if idx < self.scrollback.len() {
                let (ref cells, w) = self.scrollback[idx];
                (cells.as_slice(), w)
            } else {
                let sr = idx - self.scrollback.len();
                let start = sr * self.cols;
                (
                    &self.cells[start..start + self.cols],
                    self.row_wrapped.get(sr).copied().unwrap_or(false),
                )
            };
            let mut len = row_slice.len();
            while len > 0 && row_slice[len - 1].is_blank_default() {
                len -= 1;
            }
            let len = len.min(u16::MAX as usize);
            out.push(u8::from(wrapped));
            out.extend_from_slice(&(len as u16).to_le_bytes());
            for cell in &row_slice[..len] {
                out.extend_from_slice(&(cell.ch as u32).to_le_bytes());
                let kind_bits = match cell.kind {
                    CellKind::Single => 0u8,
                    CellKind::WideLead => 1u8,
                    CellKind::WideTrail => 2u8,
                    CellKind::WrapSpacer => 3u8,
                };
                let flags = u8::from(cell.bold)
                    | (u8::from(cell.dim) << 1)
                    | (u8::from(cell.italic) << 2)
                    | (u8::from(cell.underline) << 3)
                    | (u8::from(cell.inverse) << 4)
                    | (kind_bits << 5);
                out.push(flags);
                write_color(&mut out, cell.fg);
                write_color(&mut out, cell.bg);
                let suffix = cell.suffix.as_bytes();
                let mut suffix_len = suffix.len().min(u16::MAX as usize);
                while !cell.suffix.is_char_boundary(suffix_len) {
                    suffix_len -= 1;
                }
                out.extend_from_slice(&(suffix_len as u16).to_le_bytes());
                out.extend_from_slice(&suffix[..suffix_len]);
            }
        }
        out
    }

    pub fn restore_snapshot(&mut self, bytes: &[u8]) {
        if bytes.len() < 8 {
            return;
        }
        let version = match &bytes[0..4] {
            b"WSB1" => 1,
            b"WSB2" => 2,
            _ => return,
        };
        let count = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
        let mut pos = 8usize;

        let read_color = |buf: &[u8], p: &mut usize| -> Option<TermColor> {
            let tag = *buf.get(*p)?;
            *p += 1;
            match tag {
                0 => Some(TermColor::DefaultFg),
                1 => Some(TermColor::DefaultBg),
                2 => {
                    let idx = *buf.get(*p)?;
                    *p += 1;
                    Some(TermColor::Indexed(idx))
                }
                3 => {
                    if *p + 3 > buf.len() {
                        return None;
                    }
                    let c = TermColor::TrueColor(Rgb(buf[*p], buf[*p + 1], buf[*p + 2]));
                    *p += 3;
                    Some(c)
                }
                _ => None,
            }
        };

        let mut lines: Vec<(Vec<Cell>, bool)> = Vec::with_capacity(count.min(1000));
        for _ in 0..count {
            if pos + 3 > bytes.len() {
                break;
            }
            let wrapped = bytes[pos] != 0;
            let len = u16::from_le_bytes([bytes[pos + 1], bytes[pos + 2]]) as usize;
            pos += 3;
            let mut row = Vec::with_capacity(len.min(self.cols));
            for _ in 0..len {
                if pos + 5 > bytes.len() {
                    break;
                }
                let ch_u32 = u32::from_le_bytes([
                    bytes[pos],
                    bytes[pos + 1],
                    bytes[pos + 2],
                    bytes[pos + 3],
                ]);
                let flags = bytes[pos + 4];
                pos += 5;
                let Some(fg) = read_color(bytes, &mut pos) else {
                    break;
                };
                let Some(bg) = read_color(bytes, &mut pos) else {
                    break;
                };
                let suffix = if version == 2 {
                    if pos + 2 > bytes.len() {
                        break;
                    }
                    let suffix_len = u16::from_le_bytes([bytes[pos], bytes[pos + 1]]) as usize;
                    pos += 2;
                    let Some(end) = pos
                        .checked_add(suffix_len)
                        .filter(|end| *end <= bytes.len())
                    else {
                        break;
                    };
                    let Ok(suffix) = String::from_utf8(bytes[pos..end].to_vec()) else {
                        break;
                    };
                    pos = end;
                    suffix
                } else {
                    String::new()
                };
                let ch = char::from_u32(ch_u32).unwrap_or(' ');
                let kind = match (flags >> 5) & 0b11 {
                    1 => CellKind::WideLead,
                    2 => CellKind::WideTrail,
                    3 => CellKind::WrapSpacer,
                    _ if ch == '\0' => CellKind::WideTrail,
                    _ => CellKind::Single,
                };
                row.push(Cell {
                    ch,
                    suffix,
                    kind,
                    link_id: None,
                    fg,
                    bg,
                    bold: (flags & 1) != 0,
                    dim: (flags & 2) != 0,
                    italic: (flags & 4) != 0,
                    underline: (flags & 8) != 0,
                    inverse: (flags & 16) != 0,
                });
            }
            normalize_restored_row(&mut row, wrapped);
            lines.push((row, wrapped));
        }

        if lines.is_empty() {
            return;
        }

        // Keep 1 row at the bottom for the fresh shell prompt.
        let max_screen = self.rows.saturating_sub(1);
        let overflow = lines.len().saturating_sub(max_screen);
        self.scrollback.clear();
        let sb_skip = overflow.saturating_sub(self.max_scrollback);
        for (row, wrapped) in lines.iter().take(overflow).skip(sb_skip) {
            let mut trimmed = trim_blank_tail(row);
            normalize_restored_row(&mut trimmed, *wrapped);
            self.scrollback.push_back((trimmed, *wrapped));
        }

        self.cells.fill(Cell::default());
        self.row_wrapped.fill(false);
        let mut screen_rows_used = 0usize;
        for (i, (row, wrapped)) in lines.into_iter().skip(overflow).enumerate() {
            if i >= max_screen {
                break;
            }
            let copy_len = row.len().min(self.cols);
            self.cells[i * self.cols..i * self.cols + copy_len].clone_from_slice(&row[..copy_len]);
            self.row_wrapped[i] = wrapped;
            self.repair_row_wide_cells(i);
            screen_rows_used = i + 1;
        }
        self.cursor.col = 0;
        self.cursor.row = screen_rows_used.min(self.rows - 1);
        self.cursor.pending_wrap = false;
        self.last_written_cell = None;
        self.set_viewport_top(self.scrollback.len());
    }
}

fn normalize_restored_row(row: &mut [Cell], wrapped: bool) {
    // Legacy WSB1/WSB2 snapshots encoded wide continuations as '\0' without marking the lead cell.
    for i in 0..row.len() {
        if row[i].kind == CellKind::Single
            && i + 1 < row.len()
            && row[i + 1].kind == CellKind::WideTrail
        {
            row[i].kind = CellKind::WideLead;
        }
    }
    let len = row.len();
    for i in 0..len {
        match row[i].kind {
            CellKind::Single => {}
            CellKind::WideLead => {
                if i + 1 >= len || !row[i + 1].is_wide_trail() {
                    row[i] = Cell::default();
                }
            }
            CellKind::WideTrail => {
                if i == 0 || !row[i - 1].is_wide_lead() {
                    row[i] = Cell::default();
                }
            }
            CellKind::WrapSpacer => {
                if !wrapped || i + 1 != len {
                    row[i] = Cell::default();
                }
            }
        }
    }
}

pub(super) fn trim_blank_tail(cells: &[Cell]) -> Vec<Cell> {
    let mut len = cells.len();
    while len > 0 && cells[len - 1].is_blank_default() {
        len -= 1;
    }
    cells[..len].to_vec()
}
