use crate::terminal::{CellKind, TerminalGrid, VtParser};

fn feed(parser: &mut VtParser, grid: &mut TerminalGrid, bytes: &[u8]) {
    parser.feed(bytes, grid, &mut Vec::new());
}

fn row_text(grid: &TerminalGrid, row: usize) -> String {
    let start = row * grid.cols;
    let slice = &grid.cells[start..start + grid.cols];
    slice
        .iter()
        .filter(|cell| !cell.is_non_character())
        .map(|cell| format!("{}{}", cell.ch, cell.suffix))
        .collect::<String>()
        .trim_end()
        .to_string()
}

#[test]
fn bash_wrapped_prompt_with_check_mark_keeps_cursor_and_edits_aligned() {
    let mut grid = TerminalGrid::new(108, 24);
    let mut parser = VtParser::new();

    // Exact prompt emitted by Bash + Oh-My-Bash `font` theme (41 visible columns in wcwidth).
    let prompt = b"\x1b[34;1m01:43:39 \x1b[0;97m\x1b[0;97m\x1b[90;1mdukasn@fedora \x1b[36;1mwaysole \xc2\xb1\x1b[0;32m|main\xe2\x9c\x94\x1b[0;32m|\x1b[32;1m\xe2\x86\x92 \x1b[0m";
    feed(&mut parser, &mut grid, prompt);
    assert_eq!((grid.cursor_col(), grid.cursor_row()), (41, 0));
    assert!(!grid.cursor_pending_wrap());
    grid.assert_invariants();

    // Command (99 chars): 41 + 67 = 108 on row 0 (`...vaapidecod`), 32 on row 1 (`ebin:...`).
    let cmd = b"GST_PLUGIN_FEATURE_RANK=vah264dec:NONE,vaapih264dec:NONE,vaapidecodebin:NONE,nvcodec:NONE cargo run";
    feed(&mut parser, &mut grid, cmd);
    assert_eq!(
        row_text(&grid, 0),
        "01:43:39 dukasn@fedora waysole ±|main✔|→ GST_PLUGIN_FEATURE_RANK=vah264dec:NONE,vaapih264dec:NONE,vaapidecod"
    );
    assert_eq!(row_text(&grid, 1), "ebin:NONE,nvcodec:NONE cargo run");
    assert_eq!((grid.cursor_col(), grid.cursor_row()), (32, 1));
    grid.assert_invariants();

    // Exact Bash/Readline transcript for 50 Left arrows (moving onto 'e' in `vaapih264dec` at col 90)
    // followed by Backspace (deleting 'd'), which redraws through the wrap boundary with DCH + CUU + CUF.
    let mut seq = Vec::new();
    seq.extend(std::iter::repeat_n(0x08u8, 31));
    seq.extend_from_slice(b"\r\x1b[A");
    for _ in 0..107 {
        seq.extend_from_slice(b"\x1b[C");
    }
    seq.extend(std::iter::repeat_n(0x08u8, 17));
    feed(&mut parser, &mut grid, &seq);
    assert_eq!((grid.cursor_col(), grid.cursor_row()), (90, 0));
    assert_eq!(grid.cells[90].ch, 'e');

    let mut bs_seq = Vec::new();
    bs_seq.extend_from_slice(b"\x08ec:NONE,vaapidecodeb\x1b[1P\x1b[A");
    for _ in 0..88 {
        bs_seq.extend_from_slice(b"\x1b[C");
    }
    feed(&mut parser, &mut grid, &bs_seq);
    assert_eq!(
        row_text(&grid, 0),
        "01:43:39 dukasn@fedora waysole ±|main✔|→ GST_PLUGIN_FEATURE_RANK=vah264dec:NONE,vaapih264ec:NONE,vaapidecode"
    );
    assert_eq!(row_text(&grid, 1), "bin:NONE,nvcodec:NONE cargo run");
    assert_eq!((grid.cursor_col(), grid.cursor_row()), (89, 0));
    assert_eq!(grid.cells[89].ch, 'e');
    grid.assert_invariants();
}

#[test]
fn pending_wrap_xenl_matrix_keeps_cursor_in_bounds() {
    // 1. Writing the final column sets pending_wrap without advancing past cols - 1.
    let mut grid = TerminalGrid::new(10, 4);
    let mut parser = VtParser::new();
    feed(&mut parser, &mut grid, b"0123456789");
    assert_eq!((grid.cursor_col(), grid.cursor_row()), (9, 0));
    assert!(grid.cursor_pending_wrap());
    assert!(!grid.row_wrapped[0]);
    grid.assert_invariants();

    // Next printable char wraps onto row 1 col 0.
    feed(&mut parser, &mut grid, b"A");
    assert_eq!((grid.cursor_col(), grid.cursor_row()), (1, 1));
    assert!(!grid.cursor_pending_wrap());
    assert!(grid.row_wrapped[0]);
    assert_eq!(row_text(&grid, 0), "0123456789");
    assert_eq!(row_text(&grid, 1), "A");

    // 2. BS and CUB from pending_wrap clear pending_wrap and step from cols - 1 to cols - 2.
    let mut grid = TerminalGrid::new(10, 4);
    feed(&mut parser, &mut grid, b"0123456789\x08X");
    assert_eq!(row_text(&grid, 0), "01234567X9");
    assert_eq!((grid.cursor_col(), grid.cursor_row()), (9, 0));
    assert!(!grid.cursor_pending_wrap());

    let mut grid = TerminalGrid::new(10, 4);
    feed(&mut parser, &mut grid, b"0123456789\x1b[DY");
    assert_eq!(row_text(&grid, 0), "01234567Y9");
    assert_eq!((grid.cursor_col(), grid.cursor_row()), (9, 0));

    // 3. EL 1 and ED 1 at pending_wrap must NOT spill into row 1 col 0.
    let mut grid = TerminalGrid::new(10, 4);
    feed(&mut parser, &mut grid, b"aaaaaaaaaaBBBB");
    feed(&mut parser, &mut grid, b"\x1b[1;10H9"); // puts cursor at (9, 0) with pending_wrap
    assert!(grid.cursor_pending_wrap());
    feed(&mut parser, &mut grid, b"\x1b[1K");
    assert_eq!(row_text(&grid, 0), "");
    assert_eq!(row_text(&grid, 1), "BBBB");
    grid.assert_invariants();

    // 4. DCH and ICH at pending_wrap operate on the last column instead of being no-ops.
    let mut grid = TerminalGrid::new(10, 4);
    feed(&mut parser, &mut grid, b"0123456789\x1b[1P");
    assert_eq!(row_text(&grid, 0), "012345678");
    assert!(!grid.cursor_pending_wrap());
    grid.assert_invariants();

    // 5. DECSC / DECRC preserves pending_wrap.
    let mut grid = TerminalGrid::new(10, 4);
    feed(&mut parser, &mut grid, b"0123456789\x1b7\x1b[2;1HZ\x1b8W");
    assert_eq!(row_text(&grid, 0), "0123456789");
    assert_eq!(row_text(&grid, 1), "W");
    grid.assert_invariants();

    // 6. DECAWM off (?7l) overwrites the last column instead of wrapping.
    let mut grid = TerminalGrid::new(10, 4);
    feed(&mut parser, &mut grid, b"\x1b[?7l0123456789XYZ\x1b[?7h");
    assert_eq!(row_text(&grid, 0), "012345678Z");
    assert_eq!(row_text(&grid, 1), "");
    assert_eq!((grid.cursor_col(), grid.cursor_row()), (9, 0));
    grid.assert_invariants();
}

#[test]
fn wide_characters_repair_halves_and_wrap_spacers_cleanly() {
    let mut grid = TerminalGrid::new(10, 4);
    let mut parser = VtParser::new();

    // Bare ✔ is 1 cell text; ✔️ (with VS16) is 2 cells emoji; ✅ is 2 cells; ✅\u{FE0E} shrinks to 1 cell.
    feed(&mut parser, &mut grid, "✔".as_bytes());
    assert_eq!(grid.cursor_col(), 1);
    assert_eq!(grid.cells[0].kind, CellKind::Single);
    assert!(!grid.cells[0].emoji_presentation());

    feed(&mut parser, &mut grid, "✔\u{fe0f}".as_bytes());
    assert_eq!(grid.cursor_col(), 3);
    assert!(grid.cells[1].is_wide_lead());
    assert!(grid.cells[2].is_wide_trail());
    assert!(grid.cells[1].emoji_presentation());

    feed(&mut parser, &mut grid, "✅\u{fe0e}".as_bytes());
    assert_eq!(grid.cursor_col(), 4);
    assert_eq!(grid.cells[3].kind, CellKind::Single);
    assert!(!grid.cells[3].emoji_presentation());
    grid.assert_invariants();

    // Overwriting either half of a wide char repairs its partner.
    let mut grid = TerminalGrid::new(10, 4);
    feed(&mut parser, &mut grid, "a中文b".as_bytes());
    feed(&mut parser, &mut grid, b"\x1b[1;3HX"); // overwrite trail of '中' at col 2
    assert_eq!(grid.cells[1].ch, ' ');
    assert_eq!(grid.cells[1].kind, CellKind::Single);
    assert_eq!(grid.cells[2].ch, 'X');
    assert!(grid.cells[3].is_wide_lead());
    feed(&mut parser, &mut grid, b"\x1b[1;4HY"); // overwrite lead of '文' at col 3
    assert_eq!(grid.cells[3].ch, 'Y');
    assert_eq!(grid.cells[4].ch, ' ');
    assert_eq!(grid.cells[4].kind, CellKind::Single);
    grid.assert_invariants();

    // Wide char at cols - 1 inserts a WrapSpacer and moves intact to row 1 col 0..=1.
    let mut grid = TerminalGrid::new(10, 4);
    feed(&mut parser, &mut grid, "123456789中a".as_bytes());
    assert!(grid.row_wrapped[0]);
    assert!(grid.cells[9].is_wrap_spacer());
    assert_eq!(grid.cells[10].ch, '中');
    assert!(grid.cells[10].is_wide_lead());
    assert!(grid.cells[11].is_wide_trail());
    assert_eq!(grid.cells[12].ch, 'a');
    assert_eq!((grid.cursor_col(), grid.cursor_row()), (3, 1));
    grid.assert_invariants();

    // Keycap expanding from 1 to 2 cells at cols - 1 wraps intact with a WrapSpacer.
    let mut grid = TerminalGrid::new(10, 4);
    feed(
        &mut parser,
        &mut grid,
        "abcdefghi1\u{fe0f}\u{20e3}Z".as_bytes(),
    );
    assert!(grid.row_wrapped[0]);
    assert!(grid.cells[9].is_wrap_spacer());
    assert_eq!(grid.cells[10].ch, '1');
    assert!(grid.cells[10].is_wide_lead());
    assert!(grid.cells[11].is_wide_trail());
    assert_eq!(grid.cells[12].ch, 'Z');
    grid.assert_invariants();

    // Moving cursor away prevents combining marks from mutating an unrelated cell.
    let mut grid = TerminalGrid::new(10, 4);
    feed(&mut parser, &mut grid, "ab\x1b[1;2H\u{0301}".as_bytes());
    assert!(grid.cells[0].suffix.is_empty());
    assert!(grid.cells[1].suffix.is_empty());
    grid.assert_invariants();
}

#[test]
fn reflow_preserves_wide_characters_wrap_spacers_and_pending_wrap_cursor() {
    let mut grid = TerminalGrid::new(10, 4);
    let mut parser = VtParser::new();
    feed(&mut parser, &mut grid, "123456789中文end".as_bytes());
    assert!(grid.cells[9].is_wrap_spacer());
    grid.assert_invariants();

    // Widening removes the WrapSpacer and rejoins the logical line intact.
    grid.resize(20, 4, true);
    assert_eq!(row_text(&grid, 0), "123456789中文end");
    assert_eq!((grid.cursor_col(), grid.cursor_row()), (16, 0));
    assert!(!grid.row_wrapped[0]);
    grid.assert_invariants();

    // Narrowing to 11 puts '中' at cols 9..=10, then '文' wraps to row 1 col 0..=1.
    grid.resize(11, 4, true);
    assert_eq!(row_text(&grid, 0), "123456789中");
    assert_eq!(row_text(&grid, 1), "文end");
    assert_eq!((grid.cursor_col(), grid.cursor_row()), (5, 1));
    grid.assert_invariants();

    // Selection across wrapped wide characters skips WrapSpacer and WideTrail cleanly.
    grid.select_all();
    assert_eq!(
        grid.selected_text().as_deref(),
        Some("123456789中文end\n\n")
    );

    // Pending-wrap cursor at end of row widens cleanly to col 10 without sticking on col 9.
    let mut grid = TerminalGrid::new(10, 4);
    feed(&mut parser, &mut grid, b"0123456789");
    assert!(grid.cursor_pending_wrap());
    grid.resize(15, 4, true);
    assert_eq!((grid.cursor_col(), grid.cursor_row()), (10, 0));
    assert!(!grid.cursor_pending_wrap());
    grid.assert_invariants();
}

#[test]
fn alt_screen_resize_restores_main_screen_without_skew() {
    let mut grid = TerminalGrid::new(12, 4);
    let mut parser = VtParser::new();
    feed(&mut parser, &mut grid, "row0\r\nrow1中文".as_bytes());
    feed(&mut parser, &mut grid, b"\x1b[?1049halt");
    grid.resize(16, 5, true);
    feed(&mut parser, &mut grid, b"\x1b[?1049l");
    assert_eq!(row_text(&grid, 0), "row0");
    assert_eq!(row_text(&grid, 1), "row1中文");
    grid.assert_invariants();
}

#[test]
fn deterministic_fuzz_preserves_grid_invariants() {
    let mut grid = TerminalGrid::new(14, 6);
    let mut parser = VtParser::new();
    let mut seed: u64 = 0x5EED_CAFE_1234_5678;
    let mut next_u32 = || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 32) as u32
    };

    let tokens: &[&[u8]] = &[
        b"a",
        b"Z",
        b" ",
        "✔".as_bytes(),
        "✔\u{fe0f}".as_bytes(),
        "✅".as_bytes(),
        "✅\u{fe0e}".as_bytes(),
        "中".as_bytes(),
        "👨‍👩‍👧‍👦".as_bytes(),
        "1\u{fe0f}\u{20e3}".as_bytes(),
        "🇺🇸".as_bytes(),
        "\u{0301}".as_bytes(),
        b"\x08",
        b"\r",
        b"\n",
        b"\t",
        b"\x1b[A",
        b"\x1b[B",
        b"\x1b[C",
        b"\x1b[D",
        b"\x1b[1P",
        b"\x1b[2P",
        b"\x1b[1@",
        b"\x1b[2@",
        b"\x1b[1X",
        b"\x1b[0K",
        b"\x1b[1K",
        b"\x1b[2K",
        b"\x1b[0J",
        b"\x1b[1J",
        b"\x1b[2J",
        b"\x1b[1L",
        b"\x1b[1M",
        b"\x1b[1S",
        b"\x1b[1T",
        b"\x1b7",
        b"\x1b8",
        b"\x1b[?7l",
        b"\x1b[?7h",
    ];

    for step in 0..2000 {
        let r = next_u32();
        if r % 97 == 0 {
            let new_cols = 10 + (next_u32() as usize % 20);
            let new_rows = 4 + (next_u32() as usize % 8);
            let reflow = (next_u32() & 1) == 0;
            grid.resize(new_cols, new_rows, reflow);
        } else if r % 131 == 0 {
            let row = 1 + (next_u32() as usize % (grid.rows + 2));
            let col = 1 + (next_u32() as usize % (grid.cols + 2));
            let seq = format!("\x1b[{row};{col}H");
            feed(&mut parser, &mut grid, seq.as_bytes());
        } else if r % 173 == 0 {
            let seq: &[u8] = if (next_u32() & 1) == 0 {
                b"\x1b[?1049h"
            } else {
                b"\x1b[?1049l"
            };
            feed(&mut parser, &mut grid, seq);
        } else {
            let token = tokens[(r as usize) % tokens.len()];
            feed(&mut parser, &mut grid, token);
        }
        grid.assert_invariants();
        if step % 250 == 0 {
            let snap = grid.encode_snapshot();
            let mut restored = TerminalGrid::new(grid.cols, grid.rows);
            restored.restore_snapshot(&snap);
            restored.assert_invariants();
        }
    }
}
