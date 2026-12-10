use super::*;
use crate::terminal::VtParser;

fn feed(grid: &mut TerminalGrid, text: &str) {
    VtParser::new().feed(text.as_bytes(), grid, &mut Vec::new());
}

fn first_row(grid: &TerminalGrid) -> String {
    grid.row_slice(0)
        .iter()
        .map(|cell| cell.ch)
        .collect::<String>()
        .trim_end()
        .to_string()
}

fn fill_history(grid: &mut TerminalGrid, count: usize) {
    for index in 0..count {
        feed(grid, &format!("line {index:04}\r\n"));
    }
}

#[test]
fn scrolling_up_stays_at_the_selected_history_row_when_output_arrives() {
    let mut grid = TerminalGrid::new(20, 4);
    fill_history(&mut grid, 150);
    assert_eq!(grid.viewport_top(), grid.scrollback.len());

    grid.scroll_view(75);
    let selected_top = grid.viewport_top();
    let selected_row = first_row(&grid);
    feed(&mut grid, "more text");
    assert_eq!(grid.viewport_top(), selected_top);
    assert_eq!(first_row(&grid), selected_row);

    feed(&mut grid, "\r\nnew line");
    assert_eq!(grid.viewport_top(), selected_top);
    assert_eq!(first_row(&grid), selected_row);

    grid.scroll_view(i32::MAX);
    assert_eq!(grid.viewport_top(), 0);
    assert_eq!(first_row(&grid), "line 0000");
}

#[test]
fn scroll_past_end_has_one_bounded_range_and_keeps_its_anchor() {
    let mut grid = TerminalGrid::new(20, 4);
    fill_history(&mut grid, 15);
    grid.set_scroll_past_end(true);
    let bottom = grid.scrollback.len();
    grid.set_viewport_top(usize::MAX);
    assert_eq!(grid.viewport_top(), bottom + 3);
    assert_eq!(grid.past_end_rows(), 3);
    assert!(grid.row_slice(3).is_empty());

    feed(&mut grid, "typed");
    assert_eq!(grid.viewport_top(), bottom + 3);
    feed(&mut grid, "\r\nnext line");
    assert_eq!(grid.viewport_top(), bottom + 3);

    grid.scroll_view(i32::MAX);
    assert_eq!(grid.viewport_top(), 0);
    grid.scroll_view(i32::MIN);
    assert_eq!(grid.viewport_top(), grid.max_viewport_top());
    grid.set_scroll_past_end(false);
    assert_eq!(grid.viewport_top(), grid.scrollback.len());
    assert_eq!(grid.past_end_rows(), 0);
}

#[test]
fn clearing_a_past_end_view_reveals_the_next_prompt() {
    let mut grid = TerminalGrid::new(20, 4);
    fill_history(&mut grid, 15);
    grid.set_scroll_past_end(true);
    grid.set_viewport_top(grid.max_viewport_top());
    assert_eq!(grid.past_end_rows(), 3);

    // A shell clear may send 2J followed by 3J. Both must leave the live
    // screen visible, including a prompt written at the home position.
    feed(&mut grid, "\x1b[H\x1b[2Jprompt");
    assert_eq!(grid.viewport_top(), grid.scrollback.len());
    assert_eq!(first_row(&grid), "prompt");

    grid.set_viewport_top(grid.max_viewport_top());
    feed(&mut grid, "\x1b[3J\x1b[Hprompt");
    assert!(grid.scrollback.is_empty());
    assert_eq!(grid.viewport_top(), 0);
    assert_eq!(grid.past_end_rows(), 0);
    assert_eq!(first_row(&grid), "prompt");
}

#[test]
fn clearing_live_screen_does_not_move_a_history_reader() {
    let mut grid = TerminalGrid::new(20, 4);
    fill_history(&mut grid, 15);
    grid.set_viewport_top(2);
    let selected_row = first_row(&grid);

    feed(&mut grid, "\x1b[H\x1b[2Jnew prompt");
    assert_eq!(grid.viewport_top(), 2);
    assert_eq!(first_row(&grid), selected_row);
}

#[test]
fn dropping_old_history_keeps_the_viewport_in_range() {
    let mut grid = TerminalGrid::new(20, 4);
    grid.set_max_scrollback(500);
    fill_history(&mut grid, 504);
    assert_eq!(grid.scrollback.len(), 500);
    grid.set_viewport_top(0);
    let previous_first_row = first_row(&grid);
    feed(&mut grid, "one more\r\n");
    assert_eq!(grid.scrollback.len(), 500);
    assert_eq!(grid.viewport_top(), 0);
    assert_ne!(first_row(&grid), previous_first_row);
}

#[test]
fn resize_and_restore_preserve_a_valid_viewport() {
    let mut grid = TerminalGrid::new(20, 4);
    fill_history(&mut grid, 60);
    grid.scroll_view(20);
    let selected_row = first_row(&grid);
    grid.resize(24, 4, true);
    assert!(grid.viewport_top() < grid.scrollback.len());
    assert_eq!(first_row(&grid), selected_row);

    grid.resize(24, 6, false);
    assert!(grid.viewport_top() < grid.scrollback.len());
    let snapshot = grid.encode_snapshot();
    let mut restored = TerminalGrid::new(24, 6);
    restored.restore_snapshot(&snapshot);
    assert_eq!(restored.viewport_top(), restored.scrollback.len());
}

#[test]
fn reflow_keeps_the_selected_logical_line_visible() {
    let mut grid = TerminalGrid::new(10, 4);
    for index in 0..30 {
        feed(&mut grid, &format!("marker-{index:02}:abcdefghij\r\n"));
    }
    let marker_row = grid
        .scrollback
        .iter()
        .position(|(row, _)| row.iter().map(|cell| cell.ch).collect::<String>() == "marker-10:")
        .expect("marker should be in scrollback");
    grid.set_viewport_top(marker_row);
    assert_eq!(first_row(&grid), "marker-10:");

    grid.resize(14, 4, true);
    assert!(grid.viewport_top() < grid.scrollback.len());
    assert!(first_row(&grid).starts_with("marker-10:"));
}

#[test]
fn alternate_screen_hides_history_and_restores_the_live_view() {
    let mut grid = TerminalGrid::new(20, 4);
    fill_history(&mut grid, 30);
    grid.scroll_view(10);
    assert!(grid.viewport_top() < grid.scrollback.len());

    feed(&mut grid, "\x1b[?1049hfull screen");
    assert_eq!(grid.visible_history_len(), 0);
    assert_eq!(grid.max_viewport_top(), 0);
    assert_eq!(grid.viewport_top(), 0);
    feed(&mut grid, "\x1b[?1049l");
    assert_eq!(grid.viewport_top(), grid.scrollback.len());
}
