# Contributing to Waysole

Thanks for your interest in Waysole! Whether you are fixing a bug, improving the GTK4/libadwaita UI, or adding terminal features, this guide will help you get running and oriented quickly.

## Ways to Contribute

- **Bug reports & feedback**: Open an issue with your compositor/desktop (e.g., GNOME, Hyprland, Sway, KDE), steps to reproduce, and screenshots if relevant.
- **UI & UX polish**: Help keep Waysole feeling native to GNOME/libadwaita—clean spacing, keyboard accessibility, and responsive layouts.
- **Code & tests**: Tackle open issues, improve VT compatibility, or add unit tests for terminal parsing and workspace behavior.

## Getting Set Up

### 1. System Dependencies

You will need:
- **GTK4** (`>= 4.10`) and development headers
- **libadwaita** (`>= 1.7`) and development headers
- `glib-compile-resources`, `pkg-config`, and a C toolchain
- An emoji font such as Noto Color Emoji for runtime glyph testing (on Fedora: `sudo dnf install google-noto-color-emoji-fonts`)

### 2. Toolchain (`mise`)

The Rust toolchain, `evin` task runner, and `resvg` are pinned in `mise.toml`:

```sh
mise trust
mise install
mise exec -- cargo run
```

You can also use your system `cargo` directly if it meets the Rust version in `mise.toml`.

## Where to Look in the Codebase

Waysole is a single binary crate (`src/main.rs`) organized into focused modules:

- `src/app/` — Application lifecycle (`mod.rs`), sidebar, CSS/theming (`theme.rs`), menus, dialogs, and preferences.
- `src/terminal/` — Custom VT parser, cell grid, scrollback, snapshot encoding, color resolution, and `portable-pty` management.
- `src/session/` — GTK4 `TerminalSessionPane`, Pango/Snapshot rendering, keyboard/IME/mouse input, selection, cursor, and scrollbar sync.
- `src/workspace/` — Workspace & session controllers, `AdwTabView` integration, Workspace Overview cards, drag-and-drop, and context menus.
- `src/persistence/` — App config (`config.toml`), workspace state (`workspace.toml`), zstd-compressed scrollback snapshots, and atomic writes.
- `src/color.rs`, `src/palette.rs`, `src/palette_picker.rs`, `src/ui_tokens.rs`, `src/context_menu.rs` — Shared color types, built-in palettes, UI tokens, and context menus.

## Running Checks & Tests

Use Evin through `mise` (or `cargo` directly) before opening a pull request:

```sh
mise exec -- evin run check   # Formatting + compilation
mise exec -- evin run test    # Formatting + compilation + Rust test suite
mise exec -- evin run build   # Full check + test + binary build
```

For the graphical context-menu interaction test (requires a Wayland/X11 display):

```sh
mise exec -- evin run context-menu-test
```

To install local Git hooks for pre-commit formatting and pre-push tests:

```sh
mise exec -- evin sync
```

## Pull Request Guidelines

- **Keep changes focused**: Small, well-scoped PRs are easiest to review.
- **Follow GNOME/Adwaita patterns**: Prefer standard libadwaita widgets and styles, and ensure labels wrap or ellipsize cleanly on narrower windows.
- **Keep tests clean**: Put pure VT/grid/config tests in headless unit tests, and gate GTK widget tests behind display availability.
- **Commit messages**: Use clear [Conventional Commits](https://www.conventionalcommits.org/) subjects (e.g., `feat: ...`, `fix: ...`, `docs: ...`), as automated changelogs and releases are generated from commit history.

## Icons & Local Packaging (Optional)

- Build hicolor icons from `artwork/waysole-osc11.svg` into `dist/package-assets/icons/`:
  ```sh
  mise exec -- evin run icons:build
  ```
- Build local `.deb`, `.rpm`, Arch, or Alpine packages into `dist/packages/`:
  ```sh
  mise exec -- evin run package-build
  ```
  *(Note: local package builds wrap the binary compiled on your current machine and are intended for local testing unless built on the target distribution.)*
