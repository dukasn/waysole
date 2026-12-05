# Changelog
All notable changes to this project will be documented in this file.

## [v0.1.0]

### Bug Fixes

- **workspace:** keep session rows single-line (b05df70)
- **terminal:** preserve viewport while scrolling history (816d354)
- **focus:** restore terminal focus after UI navigation (9cb2011)
- **session:** track active shell working directory (88477c6)
- render box-drawing chars seamlessly and center fallback symbols (1b568f3)
- dim sidebar and overlay icons on window backdrop (d402732)

### Build

- use canonical package-release subject in proposal commit (219bd98)
- add Evin-Release-Kind trailer and clean release commit message (ab3cf98)
- include rustfmt and clippy components in mise.toml (8239af8)
- track mise.toml and desktop entry for CI and packaging (bfab630)
- add Evin packaging, icon generation, and CI workflows (597a77a)

### Documentation

- center README header logo and simplify feature list (62edbeb)
- add README showcase, screenshots, and contributing guide (70312ae)

### Features

- **ui:** align sidebar chrome with GNOME window controls (fa5eebd)
- **terminal:** add optional scroll past end (17c1ca9)
- add responsive sidebar breakpoints and narrow overlay (6111d36)
- isolate dev config and state via env vars (670a7be)
- initial Waysole terminal workspace (390927a)

### Style

- **workspace:** use dashed session drop target (0a31401)
