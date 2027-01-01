# Changelog
All notable changes to this project will be documented in this file.

## [v0.1.1]

### Bug Fixes

- **terminal:** enforce cursor, width, and rendering invariants (5acabfd)

### CI

- use evin check --workspace to avoid release-lock deadlock (7afe7b6)

### Features

- **workspace:** add configurable working directory memory (ec3821e)
- **terminal:** add modified keys, decckm, and bracketed paste (afc4b84)
- **terminal:** add osc 8 and ctrl-click link support (eb01b1f)

### Maintenance

- **deps:** update yanked field-offset and serde crates (451f1cf)

## [v0.1.0]

### Bug Fixes

- **terminal:** preserve prompt visibility when clearing screen (aa8c3b7)
- **workspace:** keep session rows single-line (b05df70)
- **terminal:** preserve viewport while scrolling history (816d354)
- **focus:** restore terminal focus after UI navigation (9cb2011)
- **session:** track active shell working directory (88477c6)
- render box-drawing chars seamlessly and center fallback symbols (1b568f3)
- dim sidebar and overlay icons on window backdrop (d402732)

### Build

- **evin:** run dev task inside dev toolbox container (b4253d8)
- use canonical package-release subject in proposal commit (219bd98)
- add Evin-Release-Kind trailer and clean release commit message (ab3cf98)
- include rustfmt and clippy components in mise.toml (8239af8)
- track mise.toml and desktop entry for CI and packaging (bfab630)
- add Evin packaging, icon generation, and CI workflows (597a77a)

### Documentation

- add configuration guide and refresh README screenshots (47fcc12)
- center README header logo and simplify feature list (62edbeb)
- add README showcase, screenshots, and contributing guide (70312ae)

### Features

- **workspace:** add tiled tabs, boxed sidebar groups, and overview fixes (3132314)
- **ui:** align sidebar chrome with GNOME window controls (fa5eebd)
- **terminal:** add optional scroll past end (17c1ca9)
- add responsive sidebar breakpoints and narrow overlay (6111d36)
- isolate dev config and state via env vars (670a7be)
- initial Waysole terminal workspace (390927a)

### Refactoring

- **ui:** simplify primary menu to minimal GNOME layout (0725e09)

### Style

- **workspace:** use dashed session drop target (0a31401)
