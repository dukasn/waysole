# Configuring Waysole (`config.toml`)

Waysole stores user preferences in a plain TOML file (`config.toml`), separate from your open workspaces and terminal scrollback history. You can copy, version-control, and tweak `config.toml` directly alongside configuring options from **Preferences**.

## File Locations

| Purpose | Default Path | Environment Override |
| --- | --- | --- |
| Configuration (`config.toml`) | `$XDG_CONFIG_HOME/waysole/config.toml` (usually `~/.config/waysole/config.toml`) | `WAYSOLE_CONFIG_DIR` |
| Workspace state & scrollback | `$XDG_STATE_HOME/waysole/` (falls back to `~/.local/share/waysole/`) | `WAYSOLE_STATE_DIR` |

You can also view and copy both exact paths inside the app under **Preferences → Workspace → Configuration & Persistence**.

Because workspace layouts (`workspace.toml`) and compressed scrollback snapshots live in the state directory, sharing your `config.toml` does not expose open sessions, working directories, or terminal output.

---

## Quick Start: Creating or Sharing a Config

1. **Close Waysole first** before editing `config.toml` in a text editor.
2. Create `~/.config/waysole/config.toml` (or edit the existing file). You only need to include the settings you want to customize—any omitted keys fall back to their defaults.
3. Launch Waysole to apply the changes.

> **Important caveats when editing by hand**
> - **Edit while Waysole is closed:** Waysole reads `config.toml` once at startup and re-writes it atomically on preference changes and window close. Edits made while Waysole is running will be overwritten when the window closes, and any TOML `#` comments are stripped when Waysole saves.
> - **Validate TOML syntax:** If `config.toml` contains a syntax or type error, Waysole falls back to built-in defaults on launch (and saving on exit would overwrite the invalid file). Double-check quotes, numbers, and brackets before starting the app.
> - **Sharing dotfiles:** When sharing your config with others, you can omit `window_width`, `window_height`, and `sidebar_expanded` so recipients keep default sizing on first launch.

### Testing a Config Safely

Use `WAYSOLE_CONFIG_DIR` and `WAYSOLE_STATE_DIR` to try a new configuration without touching your main setup:

```sh
WAYSOLE_CONFIG_DIR=/tmp/waysole-test-cfg \
WAYSOLE_STATE_DIR=/tmp/waysole-test-state \
waysole
```

---

## Example `config.toml`

A clean, shareable starter configuration:

```toml
color_scheme = "dark"
palette = "dracula"
zoom_percent = 100

use_system_font = false
custom_font = "JetBrains Mono 11"
line_spacing = 1.1
column_spacing = 1.0
blinking_text = "focused"

cursor_shape = "beam"
cursor_blinking = "on"
cursor_thickness = 2
cursor_color = [139, 233, 253]

sync_header_bg = true
sidebar_contrast = true
smooth_sidebar = true
overlay_titlebar = false
wrap_on_resize = true

default_cwd = "~/Projects"
restore_on_startup = true
restore_scrollback = true
scrollback_lines = 10000
scroll_past_end = false
```

---

## Full Configuration Reference

All fields are top-level TOML keys in `config.toml`.

### Appearance & Theme

| Key | Type | Default | Allowed Values / Notes |
| --- | --- | --- | --- |
| `color_scheme` | string | `"system"` | `"system"`, `"light"`, `"dark"` (controls GTK/libadwaita window chrome) |
| `palette` | string | `"gnome"` | Built-in palette ID (see [Built-in Palettes](#built-in-palettes)) |
| `zoom_percent` | integer | `100` | Clamped to `50`–`200` |
| `sync_header_bg` | boolean | `true` | Match titlebar/header background to the active session's background |
| `sidebar_contrast` | boolean | `true` | Tint the sidebar slightly for visual separation from the terminal |
| `smooth_sidebar` | boolean | `true` | Animate expanded/compact sidebar transitions |
| `overlay_titlebar` | boolean | `false` | Float window controls over the terminal (`Ctrl+Shift+H`) |

#### Built-in Palettes

- **Dark:** `"gnome"`, `"campbell"`, `"dracula"`, `"high-contrast"`, `"horizon"`, `"linux"`, `"nord"`, `"solarized"`, `"tango"`, `"vscode"`, `"xterm"`
- **Light:** `"catppuccin-latte"`, `"gruvbox-light"`, `"tokyo-night-day"`, `"solarized-light"`

### Font & Text

| Key | Type | Default | Allowed Values / Notes |
| --- | --- | --- | --- |
| `use_system_font` | boolean | `true` | Use system monospace font (`Monospace 11`); ignores `custom_font` when `true` |
| `custom_font` | string | `"Monospace 11"` | Pango font description (e.g. `"Fira Code 11"`, `"JetBrains Mono Medium 10"`) |
| `line_spacing` | float | `1.0` | Line height multiplier (`0.8`–`2.0` in Preferences) |
| `column_spacing` | float | `1.0` | Cell width multiplier (`0.8`–`2.0` in Preferences) |
| `blinking_text` | string | `"always"` | `"always"`, `"focused"`, `"never"` |

### Cursor

| Key | Type | Default | Allowed Values / Notes |
| --- | --- | --- | --- |
| `cursor_shape` | string | `"block"` | `"block"`, `"beam"`, `"underline"` |
| `cursor_blinking` | string | `"system"` | `"system"`, `"on"`, `"off"` |
| `cursor_thickness` | integer | `2` | Clamped to `1`–`6` pixels (applies to `"beam"` and `"underline"`) |
| `cursor_color` | `[r, g, b]` or omitted | omitted (`None`) | Custom RGB tuple `0`–`255`, e.g. `[255, 184, 108]`. Omit to follow the session foreground |

### Terminal & Workspace Behavior

| Key | Type | Default | Allowed Values / Notes |
| --- | --- | --- | --- |
| `wrap_on_resize` | boolean | `true` | Reflow wrapped lines when the terminal width changes |
| `default_cwd` | string | `"~/Projects/waysole"` | Starting directory for new sessions (`~` expands to your home directory) |
| `restore_on_startup` | boolean | `true` | Restore workspaces, tabs, pinned tiles, and active session on launch |
| `restore_scrollback` | boolean | `true` | Persist and restore compressed terminal scrollback across restarts |
| `scrollback_lines` | integer | `10000` | Lines retained per session (`500`–`50000` in Preferences) |
| `scroll_past_end` | boolean | `false` | Allow scrolling past the last line of terminal output |

### Window State (Managed Automatically)

These keys are updated automatically by the UI when toggling the sidebar or closing the window:

| Key | Type | Default | Notes |
| --- | --- | --- | --- |
| `sidebar_expanded` | boolean | `true` | Expanded (`true`) vs. compact icon rail (`false`) |
| `window_width` | integer | `1100` | Restored window width (minimum `480`) |
| `window_height` | integer | `720` | Restored window height (minimum `360`) |
