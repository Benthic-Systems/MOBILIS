# Contributing to MOBILIS

## Prerequisites

- **Windows 10/11.** The native window and the file operations target Windows
  (Explorer reveal, console handling, path rules); only Windows is tested.
- **Rust stable, 1.89 or newer.** Declared as `rust-version` in `Cargo.toml`;
  the floor comes from the dependency tree (verified with 1.100.1).
- **MSVC C++ build tools** (Visual Studio Build Tools, "Desktop development
  with C++"). `rusqlite` builds bundled SQLite from C source, so a C compiler
  is required on Windows.
- **Optional: ffmpeg on `PATH`** for video thumbnails. Without it, videos keep
  a placeholder and play in the OS player.

## Build and run

```bat
cargo build --release
```

Double-click `target\release\mobilis.exe` to open the native egui window. There
is no flag to pass and no second launcher. You can also run it from a terminal:

```bat
cargo run --release
cargo test
```

**Data safety:** the app resolves `config.json`, `data/` and `archive/` from the
app root next to the executable. Never point a development build at your real
archive -- run it from a scratch folder or set a scratch `archiveRoot` in that
copy's `config.json`.

## Module map

The native window is one view over a shared backend; the source tree is grouped
by role rather than by mode:

| Area | Role |
|---|---|
| Entry point | Process startup, window/console handling and archive loading |
| Native UI | egui/eframe window, panels, editors, settings dialogs and background network tasks |
| Persistence & paths | Archive load/save for JSON and SQLite, backup rotation, app-root/path rules, schema/models and metadata normalization |
| Search & derived data | Query parsing and filtering, facets/stats, wiki logic and metadata helpers |
| Media & imports | Thumbnails, duplicate fingerprints, Link/URL imports and file operations |
| `build.rs` | Build-time script: embeds the Windows executable icon from `assets/branding/icon/` |
| `assets/branding/` | Design assets (guide, palette, logo, fonts, icon). Source assets compiled into the binary, not data files read or downloaded at runtime |
| `DOCUMENTATION/` | Design notes and companions to the audit reports |

## Conventions

- 4-space indent, doc comments on modules and non-obvious functions; keep notes
  that explain non-obvious behavior and the reason for a workaround.
- Every UI path uses the same schema and helpers (persistence, search, paths,
  models). Do not fork or redefine the on-disk format for one feature.
- Rotate backups, then persist; never delete media before the metadata write
  is durable.
- Add a unit test for search/parse/normalization changes.
- Brand assets are embedded at build time: fonts via `include_bytes!` in the UI
  code, the icon via `build.rs`. The binary does not download or read brand
  assets at runtime, so new assets belong under `assets/branding/` and must be
  embedded the same way.
- When a feature ships, update `README.md` and `CHANGELOG.md`.

## Dependency updates

Dependabot opens Cargo update PRs weekly. Review each PR as it arrives and merge
it once CI is green. For an urgent security patch, update only the affected crate
with `cargo update -p <crate>`, then run `cargo test` before committing. Keep
`Cargo.lock` committed -- commit lockfile changes alongside any manifest change so
builds stay reproducible.

Duplicated crate versions in `cargo tree --duplicates` are expected in the GUI
stack (egui/eframe/winit and their Windows support crates). Only collapse them
when a direct dependency upgrade makes it possible; do not add a new dependency
just to deduplicate the tree.

## Developer tooling

No new dependencies are added for developer tooling. Use `cargo-llvm-cov` for
coverage, and `proptest` plus `cargo-fuzz` for the query parser and the template
renderer. None of these are wired into CI yet -- run them locally when changing
those paths.

## Data files are never committed

`config.json`, `data/`, `archive/`, `target/`, `*.exe` and `audit-reports/` are
gitignored. Keep it that way.

## Releases

Windows releases are built by the tag-driven `.github/workflows/release.yml`,
which produces a per-user Inno Setup installer, a portable ZIP and
`SHA256SUMS.txt`. A stable version is preceded by release candidates
(`2.0.0-rc.1`, ...). The version is `[package].version` in `Cargo.toml`; the tag
must be exactly `v` plus that string, suffix included. The install guide and
the full pre-release / stable release checklists are in
[DOCUMENTATION/installer.md](DOCUMENTATION/installer.md).
