//! Shared layout and styling tokens for the sidebar and workspace overview.

/// Gap between session cards within each workspace overview section.
pub(crate) const WORKSPACE_OVERVIEW_TILE_GAP: u32 = 14;
/// Padding around each workspace section, including its drag target.
pub(crate) const WORKSPACE_OVERVIEW_SECTION_PADDING: i32 = 12;
/// Minimum height of a session preview card in the workspace overview.
pub(crate) const WORKSPACE_OVERVIEW_SESSION_CARD_HEIGHT: i32 = 174;
/// Preferred width of every overview tile, independent of workspace session count.
pub(crate) const WORKSPACE_OVERVIEW_SESSION_CARD_WIDTH: i32 = 230;
/// Minimum height of the session title row inside an overview card.
pub(crate) const WORKSPACE_OVERVIEW_SESSION_HEADER_HEIGHT: i32 = 38;
/// Side inset between the terminal preview and its card edges.
pub(crate) const WORKSPACE_OVERVIEW_PREVIEW_MARGIN_HORIZONTAL: i32 = 12;
/// Top inset between the session title and terminal preview.
pub(crate) const WORKSPACE_OVERVIEW_PREVIEW_MARGIN_TOP: i32 = 8;
/// Bottom inset below the terminal preview.
pub(crate) const WORKSPACE_OVERVIEW_PREVIEW_MARGIN_BOTTOM: i32 = 10;
/// Outer hover highlight spread around an overview session card, applied by CSS.
pub(crate) const WORKSPACE_OVERVIEW_HOVER_HIGHLIGHT_SPREAD: i32 = 8;
/// Accent ring width around the active overview session, applied by CSS.
pub(crate) const WORKSPACE_OVERVIEW_ACTIVE_RING_WIDTH: i32 = 3;

/// Expanded sidebar minimum width, used by the split view and expanded header/content.
pub(crate) const SIDEBAR_EXPANDED_MIN_WIDTH: i32 = 220;
/// Expanded sidebar maximum width, used while resizing and animating the split view.
pub(crate) const SIDEBAR_EXPANDED_MAX_WIDTH: i32 = 320;
/// Fallback expanded width when the window has no usable measured width yet.
pub(crate) const SIDEBAR_EXPANDED_FALLBACK_WIDTH: f64 = 240.0;
/// Compact split-view minimum width, allowing for the rail border and GTK insets.
pub(crate) const SIDEBAR_COMPACT_MIN_WIDTH: i32 = 38;
/// Compact rail width, used by the rail, its header, and compact workspace/session stacks.
pub(crate) const SIDEBAR_COMPACT_WIDTH: i32 = 40;
/// Expanded sidebar share of the window, used by the overlay split view.
pub(crate) const SIDEBAR_EXPANDED_WIDTH_FRACTION: f64 = 0.25;
/// Compact rail share of the window, used by the overlay split view.
pub(crate) const SIDEBAR_COMPACT_WIDTH_FRACTION: f64 = 0.035;

/// Square size for sidebar controls, applied in Rust sizing and generated GTK CSS.
pub(crate) const SIDEBAR_CONTROL_SIZE: i32 = 31;
/// Close-session control size in expanded session rows, applied by GTK CSS.
pub(crate) const SIDEBAR_SESSION_CLOSE_SIZE: i32 = 25;
/// Corner radius shared by session rows and sidebar buttons, applied by GTK CSS.
pub(crate) const SIDEBAR_CONTROL_RADIUS: u32 = 7;
/// Corner radius for boxed-list tab group cards in the expanded sidebar.
pub(crate) const SIDEBAR_TAB_GROUP_RADIUS: u32 = 11;
/// Minimum height of expanded session rows and their content box, applied by GTK CSS.
pub(crate) const SIDEBAR_SESSION_ROW_HEIGHT: i32 = 29;
/// Minimum height of session rows inside a boxed-list tab group.
pub(crate) const SIDEBAR_TAB_GROUP_ROW_HEIGHT: i32 = 32;
/// Vertical margin around each expanded session row, applied by GTK CSS.
pub(crate) const SIDEBAR_SESSION_ROW_VERTICAL_MARGIN: i32 = 2;
/// Horizontal inset of expanded session row backgrounds, applied by GTK CSS.
pub(crate) const SIDEBAR_SESSION_ROW_HORIZONTAL_INSET: i32 = 6;
/// Start-side inset between an expanded row background and its icon/text content.
pub(crate) const SIDEBAR_SESSION_CONTENT_START_INSET: i32 = 7;
/// End-side inset between expanded row content and the row's trailing edge.
pub(crate) const SIDEBAR_SESSION_CONTENT_END_INSET: i32 = 4;

/// Gap between compact rail controls, compact sessions, and footer actions.
pub(crate) const SIDEBAR_CONTROL_GAP: i32 = 4;
/// Gap around the expanded workspace footer section and its divider.
pub(crate) const SIDEBAR_SECTION_GAP: i32 = 8;
/// Horizontal inset for sidebar workspace controls and pinned-session content.
pub(crate) const SIDEBAR_CONTENT_INSET: i32 = 6;
/// Top inset before sidebar content below the header.
pub(crate) const SIDEBAR_TOP_CONTENT_INSET: i32 = 6;
/// Top/bottom padding around the compact rail header and footer.
pub(crate) const SIDEBAR_RAIL_VERTICAL_INSET: i32 = 8;
/// Space separating the native window control from compact sidebar actions.
pub(crate) const SIDEBAR_RAIL_WINDOW_CONTROL_GAP: i32 = 10;
/// Gap between pinned-session tiles in the expanded workspace page.
pub(crate) const SIDEBAR_PINNED_TILE_GAP: u32 = 6;
/// Top inset before the expanded pinned-session tile area.
pub(crate) const SIDEBAR_PINNED_TOP_INSET: i32 = 4;
/// Bottom inset below the expanded pinned-session tile area.
pub(crate) const SIDEBAR_PINNED_BOTTOM_INSET: i32 = 6;
/// Square size of each pinned-session button in the expanded sidebar.
pub(crate) const SIDEBAR_PINNED_TILE_SIZE: i32 = 64;
/// Logical size requested from the icon theme for pinned-session symbols.
pub(crate) const SIDEBAR_PINNED_ICON_SIZE: i32 = 24;
/// Pinned tile corner radius in the expanded sidebar.
pub(crate) const SIDEBAR_PINNED_TILE_RADIUS: u32 = 8;
/// Fade duration for sidebar stacks when switching their visible page.
pub(crate) const SIDEBAR_STACK_TRANSITION_DURATION_MS: u32 = 150;
/// Duration for the sidebar toggle's width and content transitions.
pub(crate) const SIDEBAR_TOGGLE_TRANSITION_DURATION_MS: u32 = 120;
/// Duration for sidebar group-page and color transitions.
pub(crate) const SIDEBAR_TRANSITION_DURATION_MS: u32 = 180;
/// Duration for session-row and pinned-tile hover/selection transitions.
pub(crate) const SIDEBAR_ROW_TRANSITION_DURATION_MS: u32 = 140;
/// Duration for showing and hiding the expanded session close button.
pub(crate) const SIDEBAR_CLOSE_TRANSITION_DURATION_MS: u32 = 120;
