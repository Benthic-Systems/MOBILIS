# Changelog

All notable changes to MOBILIS. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[semantic versioning](https://semver.org/).

## [Unreleased]

### Added

- Native egui desktop window: browser-mirroring layout (sidebar, top bar,
  toolbar, cards/list, details panel) with search, facets, sort and filter chips.
- Native imports: drag & drop / folder scan and Link (Twitter/X) import;
  downloader-based URL import (`gallery-dl` / `yt-dlp`).
- Native editing: details editor, bulk mode, collection CRUD, wiki entry
  editing, Settings window, backup/export/import, Files window
  (Reorganize, bulk rename with preview) and duplicate fingerprint scan.
- Autocomplete and tag suggestions in the native search box and editors.
- Full-size image preview, ffmpeg video stills and SauceNAO "Find source"
  (with a privacy confirmation).
- `MOBILIS_HOST` bind-address override; `--server` mode flag.
- MIT license, CONTRIBUTING, CHANGELOG and a troubleshooting guide.
- GitHub Actions CI (test, release build, clippy, advisory rustfmt), a
  tag-driven Windows release with SHA-256 checksums, Dependabot and
  `SECURITY.md` with issue/PR templates.

### Changed

- Renamed from Art Archive to MOBILIS (binary, UI, exports and repository).
- `mobilis.exe` opens the native window by default; the browser dashboard is
  now `--server` mode.

### Fixed

- Security hardening: loopback-only default bind, Host/Origin validation,
  DNS-resolved SSRF checks with redirect re-validation, streaming response
  caps, image decode limits, path containment/ADS/reserved-name handling and
  canonicalized `/media` serving.
- Data safety: crash-safe serialized saves (unique temp file + fsync), corrupt
  archives quarantined instead of overwritten, no resurrection from an empty
  store, reversible moves and staged deletes.

### Removed

- The Node HTTP server (replaced by the Rust axum port).
- The superseded standalone `desktop/` prototype crate.

## [1.0.0] - 2026-12-13

- First Rust release: complete axum port of the Node server, JSON and SQLite
  backends, tag-first search, Danbooru-compatible API, rolling backups and the
  browser dashboard served from `public/`.
