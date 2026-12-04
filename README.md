<div align="center">
  <img src="artwork/waysole-osc11.svg" width="128" alt="Waysole logo">
  <h1>Waysole</h1>
  <p>A fast, local-first Wayland terminal workspace built with Rust, GTK4, and libadwaita.</p>
</div>

![Waysole compact sidebar and Titlebar Overlay Mode](assets/waysole-compact-overlay.png)

## Why Waysole?

- **Workspaces & Dual Sidebars** — Switch between an expanded session list and a compact icon rail (`Ctrl+Shift+B`).
- **Workspace Overview** — Live, palette-colored session previews with drag-and-drop across workspaces (`Ctrl+Shift+O`).
- **Pinned Sessions** — Drag sessions into the pinned area for one-click access.
- **Titlebar Overlay Mode** — Full-height terminal viewport with floating window controls (`Ctrl+Shift+H`).
- **Per-Session Palettes** — Built-in light and dark themes (Solarized, [Catppuccin Latte](https://github.com/catppuccin/alacritty), [Gruvbox Light](https://github.com/morhetz/gruvbox-contrib), [Tokyo Night Day](https://github.com/folke/tokyonight.nvim)) independent of your desktop theme.
- **Fast & Local-First** — Custom Rust VT/PTY engine, virtualized scrollback, optional session restore, customizable cursors, and IME support.

## Showcase

| Workspace Overview | Light Palette & Pinned Sessions |
| :---: | :---: |
| ![Workspace Overview](assets/waysole-workspace-overview.png) | ![Light Palette with Expanded Sidebar and Pinned Session](assets/waysole-light-expanded.png) |

| Per-Session Palettes | Appearance & Palette Preferences |
| :---: | :---: |
| ![Session Palette Picker](assets/waysole-session-palette.png) | ![Preferences Appearance](assets/waysole-preferences-appearance.png) |

| Workspace & Scrollback Preferences |
| :---: |
| ![Preferences Workspace](assets/waysole-preferences-workspace.png) |

## Keyboard Shortcuts & Tips

| Shortcut | Action |
| --- | --- |
| `Ctrl+Shift+T` | New session |
| `Ctrl+Shift+W` | Close active session |
| `Ctrl+Shift+B` | Toggle compact / expanded sidebar |
| `Ctrl+Shift+H` | Toggle Titlebar Overlay Mode |
| `Ctrl+Shift+O` | Toggle Workspace Overview |
| `Ctrl+Shift+C` / `Ctrl+Shift+V` | Copy / Paste |

- **Right-click anywhere**: Right-click the terminal for Copy/Paste, zoom, and session actions; right-click a session in the sidebar for **Session Palette…**, pinning, or moving between workspaces.
- **Preferences**: Open **Preferences → Appearance → Chrome & Layout** to toggle **Sidebar Contrast** (match the sidebar to your terminal palette or keep it separated), customize fonts and cursor style, or configure scrollback history.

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
