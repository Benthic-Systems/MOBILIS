# Contributing to MOBILIS

## Prerequisites

- **Windows 10/11.** The native window and the file operations target Windows
  (Explorer reveal, console handling, path rules); server mode is otherwise
  portable but only Windows is tested.
- **Rust stable, 1.89 or newer.** Declared as `rust-version` in `Cargo.toml`;
  the floor comes from the dependency tree (verified with 1.100.1).
- **MSVC C++ build tools** (Visual Studio Build Tools, "Desktop development
  with C++"). `rusqlite` builds bundled SQLite from C source, so a C compiler
  is required on Windows.
- **Optional: ffmpeg on `PATH`** for video thumbnails. Without it, videos keep
  a placeholder and play externally.

## Build and run

```bat
cargo build --release
```

The binary is `target\release\mobilis.exe`:

- double-click / no flag -> the native egui window
- `mobilis.exe --server` -> the browser dashboard on <http://localhost:8787>
  (`PORT` overrides the port, `MOBILIS_HOST` the bind address; it is loopback
  by default)

```bat
cargo test
cargo run --release -- --server
```

**Data safety:** the app resolves `config.json`, `data/` and `archive/` from
the app root next to the executable. Never point a development build at your
real archive -- run it from a scratch folder or set a scratch `archiveRoot` in
that copy's `config.json`.

## Layout

| Path | What lives there |
|---|---|
| `src/main.rs` | Entry point, mode selection (`--server`), console handling |
| `src/router.rs`, `src/serve.rs` | axum dispatch, static files, `/media`, `/thumb` |
| `src/routes_misc.rs`, `src/remote.rs`, `src/danbooru.rs`, `src/media.rs`, `src/http.rs` | API handlers, imports, Danbooru API, thumbnails/dedup, HTTP helpers |
| `src/store.rs`, `src/paths.rs`, `src/models.rs`, `src/state.rs`, `src/normalize.rs` | Persistence, path rules, schema, shared state, metadata normalization |
| `src/search.rs`, `src/stats.rs`, `src/wiki_core.rs`, `src/jsutil.rs` | Query engine and derived data |
| `src/desktop_ui.rs`, `src/desktop_*.rs` | The native egui window and its feature cores |
| `public/` | Browser dashboard (HTML/CSS/JS), served only in `--server` mode |
| `DOCUMENTATION/` | Design notes and audit reports' companions |

## Conventions

- 4-space indent, doc comments on modules and non-obvious functions; keep the
  "mirrors server.js L..." notes when porting legacy behavior.
- Desktop and server share the same schema and helpers (`store`, `search`,
  `paths`, `models`). Do not fork or redefine the on-disk format for one mode.
- Rotate backups, then persist; never delete media before the metadata write
  is durable.
- Add a unit test in `src/tests.rs` for search/parse/normalization changes.
- When a feature ships, update `README.md` and the parity list in
  `DOCUMENTATION/desktop-app.md`.

## Dependency updates

Dependabot opens Cargo update PRs weekly. Review each PR as it arrives and merge
it once CI is green. For an urgent security patch, update only the affected crate
with `cargo update -p <crate>`, then run `cargo test` before committing. Keep
`Cargo.lock` committed — commit lockfile changes alongside any manifest change so
builds stay reproducible.

Duplicated crate versions in `cargo tree --duplicates` are expected in the GUI
stack (egui/eframe/winit and their Windows support crates). Only collapse them
when a direct dependency upgrade makes it possible; do not add a new dependency
just to deduplicate the tree.

## Developer tooling

No new dependencies are added for developer tooling. Use `cargo-llvm-cov` for
coverage, and `proptest` plus `cargo-fuzz` for the query parser and the template
renderer. None of these are wired into CI yet — run them locally when changing
those paths.

## Data files are never committed

`config.json`, `data/`, `archive/`, `target/`, `*.exe` and `audit-reports/` are
gitignored. Keep it that way.
