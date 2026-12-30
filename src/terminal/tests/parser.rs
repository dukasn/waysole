use super::*;

fn parse_text(text: &str, grid: &mut TerminalGrid) {
    let mut parser = VtParser::new();
    parser.feed(text.as_bytes(), grid, &mut Vec::new());
}

fn preview_text(grid: &TerminalGrid, rows: usize, cols: usize) -> Vec<String> {
    grid.preview_rows(rows, cols)
        .iter()
        .map(|row| {
            row.iter()
                .filter(|cell| !cell.is_non_character())
                .map(|cell| format!("{}{}", cell.ch, cell.suffix))
                .collect::<String>()
                .trim_end()
                .to_string()
        })
        .collect()
}

#[test]
fn charset_designations_do_not_print_or_move_the_cursor() {
    let mut grid = TerminalGrid::new(40, 4);
    let mut parser = VtParser::new();
    let mut events = Vec::new();

    parser.feed(b"\x1b[?1049h\x1b(", &mut grid, &mut events);
    parser.feed(b"B\x1b[mNano", &mut grid, &mut events);
    assert_eq!(preview_text(&grid, 1, 40), vec!["Nano"]);
    assert_eq!((grid.cursor_col(), grid.cursor_row()), (4, 0));

    for sequence in [b"\x1b(B", b"\x1b)0", b"\x1b*A", b"\x1b+B"] {
        parser.feed(sequence, &mut grid, &mut events);
    }
    parser.feed(b"!", &mut grid, &mut events);
    assert_eq!(preview_text(&grid, 1, 40), vec!["Nano!"]);
    assert_eq!((grid.cursor_col(), grid.cursor_row()), (5, 0));
}

#[test]
fn nano_style_redraw_keeps_text_aligned_with_the_cursor() {
    let mut grid = TerminalGrid::new(80, 24);
    parse_text(
        "\x1b[?1049h\x1b[1;24r\x1b(B\x1b[m\x1b[H\x1b[2J\
             \x1b(B\x1b[0;7m  GNU nano 8.7.1  \x1b(B\x1b[m\
             \x1b[2;1H\x1b(B\x1b[0;36m# example\x1b(B\x1b[m\x1b[2;1H",
        &mut grid,
    );
    assert_eq!(grid.cells[0].ch, ' ');
    assert_eq!(grid.cells[2].ch, 'G');
    assert_eq!(grid.cells[grid.cols].ch, '#');
    assert_eq!((grid.cursor_col(), grid.cursor_row()), (0, 1));
}

#[test]
fn escape_intermediates_handle_controls_and_interrupted_sequences() {
    let mut grid = TerminalGrid::new(40, 4);
    let mut parser = VtParser::new();
    let mut events = Vec::new();

    parser.feed(b"\x1b(\x07B", &mut grid, &mut events);
    assert!(matches!(events.as_slice(), [TerminalEvent::Bell]));
    assert_eq!(grid.cursor_col(), 0);

    parser.feed(b"\x1b(\x1b[2;3HX", &mut grid, &mut events);
    assert_eq!(grid.cells[grid.cols + 2].ch, 'X');
    assert_eq!((grid.cursor_col(), grid.cursor_row()), (3, 1));

    parser.feed(b"\x1b(\x18Y\x1b#8Z", &mut grid, &mut events);
    assert_eq!(grid.cells[grid.cols + 3].ch, 'Y');
    assert_eq!(grid.cells[grid.cols + 4].ch, 'Z');
    assert_eq!((grid.cursor_col(), grid.cursor_row()), (5, 1));
}

#[test]
fn preview_uses_latest_populated_rows_and_scrollback() {
    let mut grid = TerminalGrid::new(20, 6);
    assert!(grid.preview_rows(7, 54).is_empty());
    parse_text("$ first\r\noutput\r\n$ second", &mut grid);
    assert_eq!(preview_text(&grid, 2, 54), vec!["output", "$ second"]);
    assert_eq!(preview_text(&grid, 1, 4), vec!["$ se"]);
    parse_text("\r\n4\r\n5\r\n6\r\n7\r\n8", &mut grid);
    assert_eq!(
        preview_text(&grid, 7, 54),
        vec!["output", "$ second", "4", "5", "6", "7", "8"]
    );
}

#[test]
fn preview_does_not_mix_alternate_screen_and_scrollback() {
    let mut grid = TerminalGrid::new(20, 4);
    parse_text("one\r\ntwo\r\nthree\r\nfour\r\nfive", &mut grid);
    assert!(!grid.scrollback.is_empty());
    parse_text("\x1b[?1049h", &mut grid);
    assert!(grid.preview_rows(7, 54).is_empty());
    parse_text("alternate", &mut grid);
    assert_eq!(preview_text(&grid, 7, 54), vec!["alternate"]);
    parse_text("\x1b[?1049l", &mut grid);
    assert_eq!(preview_text(&grid, 2, 54), vec!["four", "five"]);
}

#[test]
fn select_all_includes_scrollback_and_preserves_graphemes() {
    let mut grid = TerminalGrid::new(20, 4);
    parse_text("👍🏽 first\r\ntwo\r\nthree\r\nfour\r\nfive", &mut grid);
    assert!(!grid.scrollback.is_empty());
    grid.scroll_view(1);
    grid.select_all();
    assert_eq!(
        grid.selected_text().as_deref(),
        Some("👍🏽 first\ntwo\nthree\nfour\nfive")
    );

    parse_text("\x1b[?1049h", &mut grid);
    parse_text("alternate", &mut grid);
    grid.select_all();
    let selected = grid.selected_text().unwrap();
    assert!(selected.starts_with("alternate"));
    assert!(!selected.contains("first"));
    assert_eq!(grid.selection.unwrap().1.0, grid.rows - 1);
}

#[test]
fn emoji_graphemes_occupy_the_expected_terminal_cells() {
    let mut grid = TerminalGrid::new(20, 4);
    parse_text("👨‍👩‍👧‍👦", &mut grid);
    assert_eq!(grid.cells[0].ch, '👨');
    assert_eq!(grid.cells[0].suffix, "‍👩‍👧‍👦");
    assert!(grid.cells[0].is_wide_lead());
    assert!(grid.cells[1].is_wide_trail());
    assert_eq!(grid.cursor_col(), 2);

    let mut grid = TerminalGrid::new(20, 4);
    parse_text("👍🏽", &mut grid);
    assert_eq!(grid.cells[0].ch, '👍');
    assert_eq!(grid.cells[0].suffix, "🏽");
    assert!(grid.cells[0].is_wide_lead());
    assert!(grid.cells[1].is_wide_trail());
    assert_eq!(grid.cursor_col(), 2);

    let mut grid = TerminalGrid::new(20, 4);
    parse_text("🇺🇸", &mut grid);
    assert_eq!(grid.cells[0].suffix, "🇸");
    assert!(grid.cells[0].is_wide_lead());
    assert!(grid.cells[1].is_wide_trail());
    assert_eq!(grid.cursor_col(), 2);
}

#[test]
fn keycap_emoji_expands_to_two_cells() {
    let mut grid = TerminalGrid::new(20, 4);
    parse_text("1️⃣", &mut grid);
    assert_eq!(grid.cells[0].ch, '1');
    assert_eq!(grid.cells[0].suffix, "️⃣");
    assert!(grid.cells[0].is_wide_lead());
    assert!(grid.cells[1].is_wide_trail());
    assert_eq!(grid.cursor_col(), 2);
}

#[test]
fn snapshots_preserve_emoji_and_read_legacy_cells() {
    let mut grid = TerminalGrid::new(20, 4);
    parse_text("👨‍👩‍👧‍👦\r\n", &mut grid);
    let snapshot = grid.encode_snapshot();

    let mut restored = TerminalGrid::new(20, 4);
    restored.restore_snapshot(&snapshot);
    assert_eq!(restored.cells[0].ch, '👨');
    assert_eq!(restored.cells[0].suffix, "‍👩‍👧‍👦");
    assert!(restored.cells[0].is_wide_lead());
    assert!(restored.cells[1].is_wide_trail());
    restored.assert_invariants();

    let legacy = [
        b'W', b'S', b'B', b'1', 1, 0, 0, 0, 0, 1, 0, b'A', 0, 0, 0, 0, 0, 1,
    ];
    restored.restore_snapshot(&legacy);
    assert_eq!(restored.cells[0].ch, 'A');
    assert!(restored.cells[0].suffix.is_empty());
}

#[test]
fn decckm_and_bracketed_paste_modes_toggle_and_restore_across_alt_screen() {
    let mut grid = TerminalGrid::new(40, 6);
    assert!(!grid.application_cursor_keys());
    assert!(!grid.bracketed_paste());

    parse_text("\x1b[?1h\x1b[?2004h", &mut grid);
    assert!(grid.application_cursor_keys());
    assert!(grid.bracketed_paste());

    parse_text("\x1b[?1049h", &mut grid);
    assert!(!grid.application_cursor_keys());
    assert!(!grid.bracketed_paste());

    parse_text("\x1b[?1049l", &mut grid);
    assert!(grid.application_cursor_keys());
    assert!(grid.bracketed_paste());

    parse_text("\x1b[?1l\x1b[?2004l", &mut grid);
    assert!(!grid.application_cursor_keys());
    assert!(!grid.bracketed_paste());

    parse_text("\x1b[?1h\x1b[?2004h\x1bc", &mut grid);
    assert!(!grid.application_cursor_keys());
    assert!(!grid.bracketed_paste());
}
