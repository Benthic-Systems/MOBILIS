# Changelog

All notable changes to MOBILIS. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[semantic versioning](https://semver.org/).

## [Unreleased]

### Added

- Native egui desktop window: dashboard-style layout (sidebar, top bar,
  toolbar, cards/list, details panel) with search, facets, sort and filter chips.
- Native imports: drag & drop / folder scan and Link (Twitter/X) import;
  downloader-based URL import (`gallery-dl` / `yt-dlp`).
- Native editing: details editor, bulk mode, collection CRUD, wiki entry
  editing, Settings window, backup/export/import, Files window
  (Reorganize, bulk rename with preview) and duplicate fingerprint scan.
- Autocomplete and tag suggestions in the native search box and editors.
- Full-size image preview, ffmpeg video stills and SauceNAO "Find source"
  (with a privacy confirmation).
- MIT license, CONTRIBUTING, CHANGELOG and a troubleshooting guide.
- GitHub Actions CI (test, release build, clippy, advisory rustfmt), a
  tag-driven Windows release with SHA-256 checksums, Dependabot and
  `SECURITY.md` with issue/PR templates.

### Changed

- Renamed from Art Archive to MOBILIS (binary, UI, exports and repository).
- `mobilis.exe` opens the native window; MOBILIS is now native-only.

### Fixed

- Security hardening: loopback-only default bind, Host/Origin validation,
  DNS-resolved SSRF checks with redirect re-validation, streaming response
  caps, image decode limits, path containment/ADS/reserved-name handling and
  canonicalized `/media` serving.
- Data safety: crash-safe serialized saves (unique temp file + fsync), corrupt
  archives quarantined instead of overwritten, no resurrection from an empty
  store, reversible moves and staged deletes.

### Removed

- The browser dashboard (`public/`) and server mode (`--server`), including the
  `PORT` and `MOBILIS_HOST` overrides and the `start.bat` / `start-desktop.bat`
  launchers.
- The Danbooru-compatible HTTP API.
- The Node HTTP server (replaced by the Rust axum port).
- The superseded standalone `desktop/` prototype crate.

## [2.0.0-rc.2] - 2026-12-14

Brand integration: Inter and Fraunces embedded in the binary, the app icon
embedded in the exe, 73 microcopy rewrites, and the README/design documentation
updates. The detailed list stays in [Unreleased] above.

## [2.0.0-rc.1] - 2026-12-14

First release candidate of the native-only MOBILIS: the egui desktop window is
the whole app (browser dashboard, server mode and the Danbooru-compatible API
are removed), with a per-user Windows installer and a portable ZIP. The
detailed list of changes since 1.0.0 is in [Unreleased] above.

## [1.0.0] - 2026-12-13

- First Rust release: complete axum port of the Node server, JSON and SQLite
  backends, tag-first search, Danbooru-compatible API, rolling backups and the
  browser dashboard served from `public/`.
