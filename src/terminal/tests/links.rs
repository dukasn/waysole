use crate::terminal::{LinkTarget, TerminalGrid, VtParser};
use std::path::Path;

fn feed(parser: &mut VtParser, grid: &mut TerminalGrid, bytes: &[u8]) {
    parser.feed(bytes, grid, &mut Vec::new());
}

#[test]
fn osc8_hyperlinks_support_bel_st_id_grouping_and_scheme_allowlist() {
    let mut grid = TerminalGrid::new(40, 6);
    let mut parser = VtParser::new();

    // BEL-terminated OSC 8 link
    feed(
        &mut parser,
        &mut grid,
        b"Click \x1b]8;;https://example.com/docs\x07here\x1b]8;;\x07 now\r\n",
    );
    assert!(grid.link_at(0, 0, None).is_none());
    let link = grid.link_at(0, 7, None).expect("OSC 8 link should match");
    assert!(link.is_explicit);
    assert_eq!(
        link.target,
        LinkTarget::Uri("https://example.com/docs".to_string())
    );
    assert_eq!(link.spans, vec![(0, 6, 9)]);
    assert!(grid.link_at(0, 10, None).is_none());

    // ST-terminated OSC 8 with `id=` grouping two separate spans on the same line
    feed(
        &mut parser,
        &mut grid,
        b"\x1b]8;id=g1;https://rust-lang.org\x1b\\part1\x1b]8;;\x1b\\   \x1b]8;id=g1;https://rust-lang.org\x1b\\part2\x1b]8;;\x1b\\\r\n",
    );
    let grouped = grid.link_at(1, 1, None).expect("grouped OSC 8 link");
    assert_eq!(grouped.spans, vec![(1, 0, 4), (1, 8, 12)]);

    // Disallowed schemes (javascript:, data:) are ignored
    feed(
        &mut parser,
        &mut grid,
        b"\x1b]8;;javascript:alert(1)\x07bad\x1b]8;;\x07",
    );
    assert!(grid.link_at(2, 1, None).is_none());
    grid.assert_invariants();
}

#[test]
fn implicit_urls_wrap_across_rows_and_trim_trailing_punctuation() {
    let mut grid = TerminalGrid::new(24, 6);
    let mut parser = VtParser::new();

    // Wraps across row 0 -> row 1 with trailing period and balanced parens
    feed(
        &mut parser,
        &mut grid,
        b"See (https://en.wikipedia.org/wiki/Rust_(lang)).",
    );
    let m0 = grid.link_at(0, 10, None).expect("URL on row 0");
    let m1 = grid.link_at(1, 4, None).expect("same URL on wrapped row 1");
    assert!(!m0.is_explicit);
    assert_eq!(m0, m1);
    assert_eq!(
        m0.target,
        LinkTarget::Uri("https://en.wikipedia.org/wiki/Rust_(lang)".to_string())
    );
    assert_eq!(m0.spans, vec![(0, 5, 23), (1, 0, 21)]);
    assert_eq!(m0.row_highlight_ranges(0, 0, 24), vec![(5, 23)]);
    assert_eq!(m0.row_highlight_ranges(1, 0, 24), vec![(0, 21)]);

    // Wide emoji before URL does not skew column mapping
    let mut grid = TerminalGrid::new(40, 4);
    feed(
        &mut parser,
        &mut grid,
        "🚀 https://waysole.dev, ok".as_bytes(),
    );
    let m = grid.link_at(0, 5, None).expect("URL after wide emoji");
    assert_eq!(m.target, LinkTarget::Uri("https://waysole.dev".to_string()));
    assert_eq!(m.spans, vec![(0, 3, 21)]);
}

#[test]
fn implicit_filepaths_resolve_against_cwd_strip_line_col_and_reject_missing() {
    let mut grid = TerminalGrid::new(60, 6);
    let mut parser = VtParser::new();
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"));

    feed(
        &mut parser,
        &mut grid,
        b"error at src/terminal/links.rs:12:4 and no/such/file.rs:9\r\n",
    );
    let found = grid
        .link_at(0, 15, Some(repo_root))
        .expect("existing relative path with :line:col should match");
    assert_eq!(
        found.target,
        LinkTarget::FilePath {
            path: repo_root.join("src/terminal/links.rs"),
            line: Some(12),
            col: Some(4),
        }
    );
    assert_eq!(found.spans, vec![(0, 9, 34)]);

    // Non-existent path must NOT be treated as a clickable link
    assert!(grid.link_at(0, 45, Some(repo_root)).is_none());
}
