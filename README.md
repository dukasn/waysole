# Waysole

Waysole is a fast, local-first Wayland terminal workspace built with Rust, GTK4, and libadwaita.

![Waysole compact sidebar and Titlebar Overlay Mode](assets/waysole-compact-overlay.png)

## Why Waysole?

- **Workspaces & Dual Sidebar Modes**: Group terminal sessions by project or task, and switch seamlessly between an expanded session list and a compact icon rail (`Ctrl+Shift+B`).
- **Workspace Overview**: Press `Ctrl+Shift+O` to see live, palette-colored previews of your active sessions and drag cards between workspaces.
- **Pinned Sessions**: Drag any session into the pinned area to keep your most-used shells one click away.
- **Titlebar Overlay Mode**: Press `Ctrl+Shift+H` to extend the terminal all the way to the top edge of the window with floating window controls.
- **Independent Terminal Palettes**: Pick from built-in dark and light palettes—including Solarized Dark/Light, [Catppuccin Latte](https://github.com/catppuccin/alacritty), [Gruvbox Light](https://github.com/morhetz/gruvbox-contrib), and [Tokyo Night Day](https://github.com/folke/tokyonight.nvim)—globally or per session, independent of your desktop's light or dark theme.
- **Built for Everyday Work**: Custom Rust VT/PTY engine, virtualized scrollback with optional zstd-compressed session restoration, customizable cursor shapes and blinking, desktop bell alerts, drag/double/triple-click selection, and full IME input support.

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
