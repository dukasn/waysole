<div align="center">
  <img src="artwork/waysole-osc11.svg" width="128" alt="Waysole logo">
  <h1>Waysole</h1>
  <p>A fast, local-first Wayland terminal workspace built with Rust, GTK4, and libadwaita.</p>
</div>

![Waysole expanded sidebar with boxed tiled tabs](assets/waysole-expanded-tiled-tabs.png)

## Why Waysole?

- **Workspaces & Dual Sidebars** — Switch between an expanded session list and a compact icon rail (`Ctrl+Shift+B`).
- **Workspace Overview** — Live, palette-colored session previews with drag-and-drop across workspaces (`Ctrl+Shift+O`).
- **Tiled Tabs** — Split a tab side by side or top to bottom, drag a session onto a pane edge, and resize the dividers. Grouped sessions stay connected in boxed sidebar cards and compact rail pills.
- **Pinned Tabs** — Drag a session into the pinned area for one-click access; splits created inside a pinned session stay grouped under its single pinned button.
- **Titlebar Overlay Mode** — Full-height terminal viewport with floating window controls (`Ctrl+Shift+H`).
- **Per-Session Palettes** — Built-in light and dark themes (Solarized, [Catppuccin Latte](https://github.com/catppuccin/alacritty), [Gruvbox Light](https://github.com/morhetz/gruvbox-contrib), [Tokyo Night Day](https://github.com/folke/tokyonight.nvim)) independent of your desktop theme.
- **Fast & Local-First** — Custom Rust VT/PTY engine, virtualized scrollback, optional session restore, customizable cursors, and IME support.

## Showcase

| Compact Sidebar & Tiled Rail | Workspace Overview |
| :---: | :---: |
| ![Compact Sidebar and Tiled Rail](assets/waysole-compact-tiled-overlay.png) | ![Workspace Overview](assets/waysole-workspace-overview.png) |

| Pinned Sessions | Appearance & Palette Preferences |
| :---: | :---: |
| ![Pinned Session Tile and Context Menu](assets/waysole-pinned-session.png) | ![Preferences Appearance and Palettes](assets/waysole-preferences-appearance.png) |

| Tiled Session Menu | Session Pin & Workspace Actions |
| :---: | :---: |
| ![Tiled Session Context Menu](assets/waysole-tiled-context-menu.png) | ![Session Context Menu](assets/waysole-session-context-menu.png) |

| Workspace Icon Picker |
| :---: |
| ![Workspace Icon Picker](assets/waysole-workspace-icon-picker.png) |

## Keyboard Shortcuts & Tips

| Shortcut | Action |
| --- | --- |
| `Ctrl+Shift+T` | New session |
| `Ctrl+Shift+W` | Close active session |
| `Ctrl+Shift+D` / `Ctrl+Shift+E` | Split side by side / above and below |
| `Ctrl+Shift+Arrow` | Focus the nearest pane in that direction |
| `Ctrl+Shift+B` | Toggle compact / expanded sidebar |
| `Ctrl+Shift+H` | Toggle Titlebar Overlay Mode |
| `Ctrl+Shift+O` | Toggle Workspace Overview |
| `Ctrl+Shift+C` / `Ctrl+Shift+V` | Copy / Paste |

- **Right-click anywhere**: Right-click the terminal for Copy/Paste, zoom, and split actions; right-click a session in the sidebar for **Session Palette…**, pinning, moving between workspaces, or ungrouping/moving a tiled tab without closing its sessions.
- **Preferences & Config**: Open **Preferences → Appearance → Chrome & Layout** to toggle **Sidebar Contrast** (match the sidebar to your terminal palette or keep it separated), customize fonts and cursor style, or configure scrollback history. For direct TOML configuration, see [docs/configuration.md](docs/configuration.md).

## Getting Started

Waysole requires **GTK4 (>= 4.10)**, **libadwaita (>= 1.7)**, and an emoji font such as Noto Color Emoji (on Fedora: `sudo dnf install google-noto-color-emoji-fonts`).

If you have Rust and the GTK4/libadwaita development libraries installed:

```sh
cargo run --release
```

Or using [mise](https://mise.jdx.dev/) for the pinned toolchain:

```sh
mise trust
mise install
mise exec -- cargo run
```

## Contributing

Contributions are welcome! Whether you want to report a bug, polish the GNOME/Adwaita UI, or add terminal features, see [CONTRIBUTING.md](CONTRIBUTING.md) to get set up quickly.

## License

Waysole is licensed under the terms in [LICENSE](LICENSE).
