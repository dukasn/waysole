use super::grid::{Cell, TerminalGrid};
use super::pty::expand_tilde;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

const MAX_OSC8_URI_LEN: usize = 2048;
const MAX_HYPERLINK_ENTRIES: usize = 4096;
const MAX_WRAPPED_LINK_ROWS: usize = 16;

pub type HyperlinkId = NonZeroU32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HyperlinkEntry {
    pub uri: String,
    pub id: Option<String>,
}

#[derive(Default, Debug)]
pub struct HyperlinkTable {
    entries: Vec<Option<HyperlinkEntry>>,
}

impl HyperlinkTable {
    pub fn intern(&mut self, uri: String, id: Option<String>) -> Option<HyperlinkId> {
        if let Some((idx, _)) = self
            .entries
            .iter()
            .enumerate()
            .rev()
            .take(64)
            .find(|(_, entry)| entry.as_ref().is_some_and(|e| e.uri == uri && e.id == id))
        {
            return NonZeroU32::new((idx + 1) as u32);
        }
        if let Some((idx, slot)) = self
            .entries
            .iter_mut()
            .enumerate()
            .find(|(_, slot)| slot.is_none())
        {
            *slot = Some(HyperlinkEntry { uri, id });
            return NonZeroU32::new((idx + 1) as u32);
        }
        if self.entries.len() >= MAX_HYPERLINK_ENTRIES {
            return None;
        }
        self.entries.push(Some(HyperlinkEntry { uri, id }));
        NonZeroU32::new(self.entries.len() as u32)
    }

    pub fn get(&self, id: HyperlinkId) -> Option<&HyperlinkEntry> {
        self.entries.get(id.get() as usize - 1)?.as_ref()
    }

    pub fn retain_used(&mut self, is_used: impl Fn(HyperlinkId) -> bool) {
        for (idx, slot) in self.entries.iter_mut().enumerate() {
            if slot.is_some()
                && let Some(id) = NonZeroU32::new((idx + 1) as u32)
                && !is_used(id)
            {
                *slot = None;
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkTarget {
    Uri(String),
    FilePath {
        path: PathBuf,
        line: Option<u32>,
        col: Option<u32>,
    },
}

impl LinkTarget {
    pub fn display_label(&self) -> String {
        match self {
            Self::Uri(uri) => uri.clone(),
            Self::FilePath { path, line, col } => {
                let mut out = path.to_string_lossy().into_owned();
                if let Some(line) = line {
                    out.push(':');
                    out.push_str(&line.to_string());
                    if let Some(col) = col {
                        out.push(':');
                        out.push_str(&col.to_string());
                    }
                }
                out
            }
        }
    }

    pub fn copy_text(&self) -> String {
        match self {
            Self::Uri(uri) => uri.clone(),
            Self::FilePath { path, .. } => path.to_string_lossy().into_owned(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkMatch {
    pub target: LinkTarget,
    /// Inclusive `(abs_line, start_col, end_col_incl)` spans covered by this link.
    pub spans: Vec<(usize, usize, usize)>,
    pub is_explicit: bool,
}

impl LinkMatch {
    /// Returns viewport-relative inclusive `(c0, c1)` column ranges on `abs_line`.
    pub fn row_highlight_ranges(
        &self,
        abs_line: usize,
        h_off: usize,
        visible_cols: usize,
    ) -> Vec<(usize, usize)> {
        if visible_cols == 0 {
            return Vec::new();
        }
        let max_col_excl = h_off + visible_cols;
        let mut ranges = Vec::new();
        for &(line, start, end_incl) in &self.spans {
            if line != abs_line {
                continue;
            }
            let vis_start = start.max(h_off);
            let vis_end = end_incl.min(max_col_excl.saturating_sub(1));
            if vis_start <= vis_end {
                ranges.push((vis_start - h_off, vis_end - h_off));
            }
        }
        ranges
    }
}

pub fn is_allowed_uri_scheme(uri: &str) -> bool {
    let Some((scheme, rest)) = uri.split_once(':') else {
        return false;
    };
    if rest.is_empty() {
        return false;
    }
    matches!(
        scheme.to_ascii_lowercase().as_str(),
        "http" | "https" | "mailto" | "file" | "ftp"
    )
}

/// Parses an OSC 8 payload (`params;uri`).
/// Returns `Some(None)` to close the active hyperlink, `Some(Some((uri, id)))` to open one,
/// or `None` if malformed or rejected by the scheme allowlist.
pub fn parse_osc8(payload: &str) -> Option<Option<(String, Option<String>)>> {
    let (params, uri) = payload.split_once(';')?;
    if uri.is_empty() {
        return Some(None);
    }
    if uri.len() > MAX_OSC8_URI_LEN || !is_allowed_uri_scheme(uri) {
        return None;
    }
    let mut id = None;
    for pair in params.split(':') {
        if let Some(val) = pair.strip_prefix("id=")
            && !val.is_empty()
        {
            id = Some(val.to_string());
        }
    }
    Some(Some((uri.to_string(), id)))
}

fn uri_to_target(uri: &str) -> LinkTarget {
    if let Some(rest) = uri.strip_prefix("file://")
        && let Some(slash) = rest.find('/')
    {
        let decoded = percent_decode_path(&rest[slash..]);
        return LinkTarget::FilePath {
            path: PathBuf::from(decoded),
            line: None,
            col: None,
        };
    }
    LinkTarget::Uri(uri.to_string())
}

fn percent_decode_path(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_nibble(bytes[i + 1]), hex_nibble(bytes[i + 2]))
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

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

impl TerminalGrid {
    pub(super) fn set_active_hyperlink(&mut self, link: Option<(String, Option<String>)>) {
        match link {
            None => self.active_hyperlink = None,
            Some((uri, id)) => {
                if let Some(interned) = self.hyperlinks.intern(uri.clone(), id.clone()) {
                    self.active_hyperlink = Some(interned);
                } else {
                    self.prune_hyperlinks();
                    self.active_hyperlink = self.hyperlinks.intern(uri, id);
                }
            }
        }
    }

    pub(super) fn prune_hyperlinks(&mut self) {
        let mut used = vec![false; MAX_HYPERLINK_ENTRIES + 1];
        if let Some(active) = self.active_hyperlink {
            used[active.get() as usize] = true;
        }
        for cell in &self.cells {
            if let Some(id) = cell.link_id {
                used[id.get() as usize] = true;
            }
        }
        for (row, _) in &self.scrollback {
            for cell in row {
                if let Some(id) = cell.link_id {
                    used[id.get() as usize] = true;
                }
            }
        }
        if let Some(backup) = &self.alt_screen {
            for cell in &backup.cells {
                if let Some(id) = cell.link_id {
                    used[id.get() as usize] = true;
                }
            }
        }
        self.hyperlinks
            .retain_used(|id| used.get(id.get() as usize).copied().unwrap_or(false));
    }

    /// Resolves an explicit (OSC 8) or implicit (URL / existing file path) link at a viewport cell.
    pub fn link_at(
        &self,
        view_row: usize,
        view_col: usize,
        cwd: Option<&Path>,
    ) -> Option<LinkMatch> {
        let (abs_line, mut col) = self.view_to_abs(view_row, view_col);
        let (row, _) = self.abs_row_with_wrap(abs_line);
        if col >= row.len() {
            return None;
        }
        if row[col].is_wide_trail() && col > 0 {
            col -= 1;
        }
        if row[col].is_wrap_spacer() {
            return None;
        }

        if let Some(link_id) = row[col].link_id
            && let Some(entry) = self.hyperlinks.get(link_id)
        {
            let spans = self.collect_osc8_spans(abs_line, col, link_id, entry);
            return Some(LinkMatch {
                target: uri_to_target(&entry.uri),
                spans,
                is_explicit: true,
            });
        }

        self.detect_implicit_link(abs_line, col, cwd)
    }

    fn collect_osc8_spans(
        &self,
        abs_line: usize,
        col: usize,
        link_id: HyperlinkId,
        entry: &HyperlinkEntry,
    ) -> Vec<(usize, usize, usize)> {
        let matches_cell = |cell: &Cell| -> bool {
            let Some(cid) = cell.link_id else {
                return false;
            };
            if cid == link_id {
                return true;
            }
            if entry.id.is_some()
                && let Some(other) = self.hyperlinks.get(cid)
            {
                return other.id == entry.id && other.uri == entry.uri;
            }
            false
        };

        let (start_line, end_line) = self.logical_line_bounds(abs_line);
        let mut spans = Vec::new();
        if entry.id.is_some() {
            for line in start_line..=end_line {
                let (row, _) = self.abs_row_with_wrap(line);
                let mut c = 0;
                while c < row.len() {
                    if matches_cell(&row[c]) && !row[c].is_wrap_spacer() {
                        let s = c;
                        while c + 1 < row.len()
                            && matches_cell(&row[c + 1])
                            && !row[c + 1].is_wrap_spacer()
                        {
                            c += 1;
                        }
                        spans.push((line, s, c));
                    }
                    c += 1;
                }
            }
            if !spans.is_empty() {
                return spans;
            }
        }

        // Contiguous span across the logical line containing `(abs_line, col)`.
        let mut positions = Vec::new();
        let mut target_idx = None;
        for line in start_line..=end_line {
            let (row, _) = self.abs_row_with_wrap(line);
            for (c, cell) in row.iter().enumerate() {
                if cell.is_wrap_spacer() {
                    continue;
                }
                if line == abs_line && c == col {
                    target_idx = Some(positions.len());
                }
                positions.push((line, c, matches_cell(cell)));
            }
        }
        let Some(idx) = target_idx else {
            return vec![(abs_line, col, col)];
        };
        let mut lo = idx;
        while lo > 0 && positions[lo - 1].2 {
            lo -= 1;
        }
        let mut hi = idx;
        while hi + 1 < positions.len() && positions[hi + 1].2 {
            hi += 1;
        }
        merge_positions_to_spans(positions[lo..=hi].iter().map(|&(l, c, _)| (l, c)))
    }

    fn logical_line_bounds(&self, abs_line: usize) -> (usize, usize) {
        let total_lines = self.visible_history_len() + self.rows;
        let mut start = abs_line;
        let mut steps = 0;
        while start > 0 && steps < MAX_WRAPPED_LINK_ROWS {
            let (_, prev_wrapped) = self.abs_row_with_wrap(start - 1);
            if !prev_wrapped {
                break;
            }
            start -= 1;
            steps += 1;
        }
        let mut end = abs_line;
        let mut steps = 0;
        while end + 1 < total_lines && steps < MAX_WRAPPED_LINK_ROWS {
            let (_, cur_wrapped) = self.abs_row_with_wrap(end);
            if !cur_wrapped {
                break;
            }
            end += 1;
            steps += 1;
        }
        (start, end)
    }

    fn detect_implicit_link(
        &self,
        abs_line: usize,
        col: usize,
        cwd: Option<&Path>,
    ) -> Option<LinkMatch> {
        let (start_line, end_line) = self.logical_line_bounds(abs_line);
        let mut text = String::new();
        // Maps each cell's byte range `(byte_start, byte_end)` to `(abs_line, col, span)`.
        let mut cell_map: Vec<(usize, usize, usize, usize, usize)> = Vec::new();
        let mut target_byte = None;

        for line in start_line..=end_line {
            let (row, _) = self.abs_row_with_wrap(line);
            for (c, cell) in row.iter().enumerate() {
                if cell.is_non_character() {
                    continue;
                }
                let byte_start = text.len();
                text.push(cell.ch);
                text.push_str(&cell.suffix);
                let byte_end = text.len();
                if line == abs_line && c == col {
                    target_byte = Some(byte_start);
                }
                cell_map.push((byte_start, byte_end, line, c, cell.display_span()));
            }
        }

        let target_byte = target_byte?;
        if let Some((start_b, end_b, uri)) = find_uri_at(&text, target_byte) {
            let spans = byte_range_to_spans(&cell_map, start_b, end_b);
            if !spans.is_empty() {
                return Some(LinkMatch {
                    target: uri_to_target(&uri),
                    spans,
                    is_explicit: false,
                });
            }
        }

        if let Some((start_b, end_b, target)) = find_filepath_at(&text, target_byte, cwd) {
            let spans = byte_range_to_spans(&cell_map, start_b, end_b);
            if !spans.is_empty() {
                return Some(LinkMatch {
                    target,
                    spans,
                    is_explicit: false,
                });
            }
        }

        None
    }
}

fn merge_positions_to_spans(
    positions: impl IntoIterator<Item = (usize, usize)>,
) -> Vec<(usize, usize, usize)> {
    let mut spans: Vec<(usize, usize, usize)> = Vec::new();
    for (line, col) in positions {
        if let Some(last) = spans.last_mut()
            && last.0 == line
            && col <= last.2 + 1
        {
            last.2 = last.2.max(col);
        } else {
            spans.push((line, col, col));
        }
    }
    spans
}

fn byte_range_to_spans(
    cell_map: &[(usize, usize, usize, usize, usize)],
    start_b: usize,
    end_b: usize,
) -> Vec<(usize, usize, usize)> {
    let mut positions = Vec::new();
    for &(b0, b1, line, col, span) in cell_map {
        if b1 <= start_b || b0 >= end_b {
            continue;
        }
        positions.push((line, col));
        if span == 2 {
            positions.push((line, col + 1));
        }
    }
    merge_positions_to_spans(positions)
}

fn is_token_delimiter(ch: char) -> bool {
    ch.is_whitespace() || matches!(ch, '"' | '\'' | '`' | '<' | '>' | '{' | '}' | '|')
}

fn token_bounds_at(text: &str, target_byte: usize) -> Option<(usize, usize)> {
    let ch = text.get(target_byte..)?.chars().next()?;
    if is_token_delimiter(ch) {
        return None;
    }
    let mut start = target_byte;
    for (idx, c) in text[..target_byte].char_indices().rev() {
        if is_token_delimiter(c) {
            break;
        }
        start = idx;
    }
    let base = target_byte + ch.len_utf8();
    let mut end = base;
    for (rel_idx, c) in text[base..].char_indices() {
        if is_token_delimiter(c) {
            break;
        }
        end = base + rel_idx + c.len_utf8();
    }
    Some((start, end))
}

fn trim_trailing_url_punctuation(s: &str) -> &str {
    let mut end = s.len();
    loop {
        let slice = &s[..end];
        let Some(last) = slice.chars().next_back() else {
            break;
        };
        let should_strip = match last {
            '.' | ',' | ';' | ':' | '!' | '?' => true,
            ')' => slice.matches(')').count() > slice.matches('(').count(),
            ']' => slice.matches(']').count() > slice.matches('[').count(),
            _ => false,
        };
        if should_strip {
            end -= last.len_utf8();
        } else {
            break;
        }
    }
    &s[..end]
}

fn find_uri_at(text: &str, target_byte: usize) -> Option<(usize, usize, String)> {
    let (tok_start, tok_end) = token_bounds_at(text, target_byte)?;
    let token = &text[tok_start..tok_end];
    let prefixes = ["https://", "http://", "file://", "mailto:", "ftp://"];

    for prefix in prefixes {
        let mut search_from = 0;
        while let Some(rel) = token[search_from..].find(prefix) {
            let abs_start = tok_start + search_from + rel;
            let raw = &text[abs_start..tok_end];
            let trimmed = trim_trailing_url_punctuation(raw);
            let abs_end = abs_start + trimmed.len();
            if trimmed.len() > prefix.len()
                && target_byte >= abs_start
                && target_byte < abs_end
                && is_allowed_uri_scheme(trimmed)
            {
                return Some((abs_start, abs_end, trimmed.to_string()));
            }
            search_from += rel + prefix.len();
        }
    }
    None
}

fn strip_line_col_suffix(token: &str) -> (&str, Option<u32>, Option<u32>) {
    let parts: Vec<&str> = token.rsplitn(3, ':').collect();
    if parts.len() == 3
        && let (Ok(col), Ok(line)) = (parts[0].parse::<u32>(), parts[1].parse::<u32>())
        && !parts[2].is_empty()
    {
        return (parts[2], Some(line), Some(col));
    }
    if parts.len() >= 2
        && let Ok(line) = parts[0].parse::<u32>()
    {
        let base_len = token.len() - parts[0].len() - 1;
        if base_len > 0 {
            return (&token[..base_len], Some(line), None);
        }
    }
    (token, None, None)
}

fn find_filepath_at(
    text: &str,
    target_byte: usize,
    cwd: Option<&Path>,
) -> Option<(usize, usize, LinkTarget)> {
    let (mut start, mut end) = token_bounds_at(text, target_byte)?;
    let raw = &text[start..end];

    // Trim surrounding brackets/parens/punctuation commonly wrapping paths in compiler output.
    let trimmed_start = raw.trim_start_matches(['(', '[', ',']);
    start += raw.len() - trimmed_start.len();
    let trimmed = trimmed_start.trim_end_matches([')', ']', ',', ';', '.', '!', '?']);
    end = start + trimmed.len();

    if trimmed.is_empty() || target_byte < start || target_byte >= end {
        return None;
    }

    // Handle `key=path` style (e.g. `--config=./foo.toml` or `PATH=/usr/bin`).
    let (candidate_start, candidate_str) = if let Some(eq_pos) = trimmed.find('=') {
        let after_eq = &trimmed[eq_pos + 1..];
        let after_start = start + eq_pos + 1;
        if target_byte >= after_start && !after_eq.is_empty() {
            (after_start, after_eq)
        } else {
            (start, trimmed)
        }
    } else {
        (start, trimmed)
    };

    let candidate_end = candidate_start + candidate_str.len();
    let (path_part, line, col) = strip_line_col_suffix(candidate_str);
    if path_part.is_empty() || path_part.contains("://") {
        return None;
    }

    let looks_like_path = path_part.starts_with('/')
        || path_part.starts_with("~/")
        || path_part == "~"
        || path_part.starts_with("./")
        || path_part.starts_with("../")
        || path_part.contains('/');
    if !looks_like_path {
        return None;
    }

    let resolved = if path_part.starts_with('/') {
        PathBuf::from(path_part)
    } else if path_part.starts_with("~/") || path_part == "~" {
        expand_tilde(path_part)
    } else {
        cwd?.join(path_part)
    };

    if !resolved.exists() {
        return None;
    }

    Some((
        candidate_start,
        candidate_end,
        LinkTarget::FilePath {
            path: resolved,
            line,
            col,
        },
    ))
}
