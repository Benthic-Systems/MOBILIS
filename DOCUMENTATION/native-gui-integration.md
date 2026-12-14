# Native egui/eframe GUI integration — code reuse audit

> **Status:** implemented — this audit led to `src/desktop_ui.rs` inside the main binary.
> The HTTP server it discusses has since been removed (2026-12-14), so the native egui
> window is now the **only** mode of MOBILIS: there is no server/HTTP API to talk to and
> no dual-mode choice to make. The old `desktop/` prototype crate it warns about has been
> deleted. The notes below are kept as **historical design rationale**, not current usage
> instructions: references in the body to running the server, to `--server` / `--desktop`
> / `--gui` flags, or to the `desktop/` crate describe the pre-removal design. Whether
> those flag names still exist is Unverified.

Scope: read-only audit of the Rust rewrite at `C:\MOBILIS` (commit `7888d2e`, 17 modules under `src/`), plus `Cargo.toml`. Files inspected: `src/models.rs`, `src/store.rs`, `src/search.rs`, `src/paths.rs`, `src/state.rs`, `src/stats.rs`, `src/wiki_core.rs`, `src/media.rs`, `src/serve.rs`, `src/router.rs`, `src/main.rs`, `src/http.rs`, `src/normalize.rs`, and the pre-existing `desktop/` prototype crate (since deleted — see the status note above and commit `81bc079`). No source was modified and no server/app was run.

## 0. Bottom line / firm recommendation

**Add `mod desktop_ui;` to `src/main.rs` and gate it with a `--desktop` CLI flag. Do not add a second binary and do not reuse the existing `C:\MOBILIS\desktop` crate.**

Reasons (details in section 8):

1. **Zero duplication.** Every reusable backend helper is `pub` inside its module, and a sibling `mod desktop_ui;` in the same crate root can reach all of them as `crate::store::…`, `crate::search::…`, etc. No `lib.rs` refactor, no re-export shim, no duplicated schema.
2. **`paths::root()` resolves from `current_exe()`** (`C:\MOBILIS\src\paths.rs:15`): it walks up from the exe directory to the nearest ancestor with `config.json` or `public/index.html` (the app root), falling back to the exe directory. A build in `target\release\` therefore finds the real repository root instead of an empty archive. A second binary built to an unrelated folder can still land on the wrong root (or the exe-directory fallback), so the `--desktop` path — which keeps the same executable location `start.bat` expects — remains the safe choice.
3. **The then-existing `desktop/` prototype crate (now deleted) was exactly the anti-pattern to avoid** — it was a full duplicate of the data model and search engine that had already drifted from the real one (`rating: i32` vs real `f64`; `phash: String` vs real `Option<String>`; a `Collection.name` field that does not exist in the real `Collection`; a much weaker, differently-behaving search; `CARGO_MANIFEST_DIR`-based root instead of exe-based root; a separate `Cargo.lock`). Reuse the real crate instead.
4. **One dependency graph.** Reuse the existing `tokio` (rt-multi-thread, fs, process, sync, time) and `image` (`jpeg,png,gif,bmp,tiff`) features instead of paying for a second `eframe`-only lockfile.

The only genuinely new dependency needed is `eframe`/`egui`; everything else (serde, serde_json, image, tokio, chrono, url, uuid) is already present.

---

## 1. Loading and saving state (`C:\MOBILIS\src\store.rs`)

| Function | Signature | Async? | Notes |
|---|---|---|---|
| `store::load_state` | `pub fn load_state() -> Result<Db, String>` | **No (sync/blocking)** | The single canonical load entry point. Creates `data/`, `data/wiki-images/`, `data/thumbs/`, `data/phash/`; reads/creates `config.json`; loads items/collections/wiki from the configured backend (`backend == "sqlite"` → SQLite, else `data/archive.json`); migrates JSON→SQLite or SQLite→JSON when the active store is empty; resolves and creates the archive root. Requires no `AppState` and no HTTP context. |
| `store::save_data` | `pub async fn save_data(state: &AppState) -> Result<(), String>` | **Yes** | Canonical save. Reads a clone of `db.items/collections/wiki` and `db.config.backend` under `state.db.read().await`, rotates a backup, writes the active backend, then writes config **only if** `state.config_dirty()` and clears the flag. |
| `store::save_config` | `pub fn save_config(config: &Config) -> Result<(), String>` | No | Atomic write of `config.json`. Use directly if you edited config and do not want to construct an `AppState`. |
| `store::write_json` | `pub fn write_json(path: &Path, value: &Value) -> std::io::Result<()>` | No | Atomic `.tmp` + rename, 2-space pretty JSON. |
| `store::read_json_file` | `pub fn read_json_file(path: &Path) -> Option<Value>` | No | `None` on any read/parse failure. |
| `store::state_payload` | `pub fn state_payload(items: &[Item], collections: &[Collection], wiki: &[WikiEntry]) -> Value` | No | Builds the `{items, collections, wiki}` JSON object. |
| `store::adopt_raw_state` | `pub fn adopt_raw_state(raw: &Value) -> (Vec<Item>, Vec<Collection>, Vec<WikiEntry>)` | No | Lossy conversion of legacy/bare-array JSON. |
| `store::open_database` | `pub fn open_database() -> Result<rusqlite::Connection, String>` | No | Opens/creates `data/archive.db` and the three tables. |
| `store::sqlite_read_all` | `pub fn sqlite_read_all() -> Result<(Vec<Item>, Vec<Collection>, Vec<WikiEntry>), String>` | No | Blocking SQL. |
| `store::sqlite_write_all` | `pub fn sqlite_write_all(items: &[Item], collections: &[Collection], wiki: &[WikiEntry]) -> Result<(), String>` | No | Single transaction, DELETE+INSERT of all rows; assigns UUIDs to records missing `id`. Blocking SQL. |
| `store::rotate_backup` | `pub fn rotate_backup(items: &[Item], collections: &[Collection], wiki: &[WikiEntry])` | No | Rolling `data/backups/archive-YYYYMMDD-HHMMSS.json`, 1-hour minimum gap, keep 20. Best-effort (failures ignored). |
| `store::file_stamp` | `pub fn file_stamp() -> String` | No | Local-time stamp used by backup names. |
| `store::backup_name_re` / `store::parse_backup_stamp_ms` | `pub fn backup_name_re(name: &str) -> bool` / `pub fn parse_backup_stamp_ms(name: &str) -> Option<i64>` | No | Useful for a GUI backup/restore list. |
| `store::backfill_dimensions` | `pub async fn backfill_dimensions(state: &AppState) -> Result<(), String>` | **Yes** | Header-only width/height repair; calls `save_data` if anything changed. |
| `normalize::image_dimensions` | `pub fn image_dimensions(path: &Path) -> Option<(i64, i64)>` | No | Pure header parse (PNG/GIF/BMP/WebP/JPEG/AVIF), first 64 KB. Good for a GUI details/status panel without decoding pixels. |
| `normalize::dimensions_from_bytes` | `pub fn dimensions_from_bytes(buf: &[u8]) -> Option<(i64, i64)>` | No | Same, from bytes. |

There is **no** free `save_state()` function; `save_data(&AppState)` is the one to reuse. If you want to avoid async entirely in the GUI, the equivalent sync save sequence is: `rotate_backup(...)`, then `sqlite_write_all(...)` when `config.backend == "sqlite"` else `write_json(&paths::data_file(), &state_payload(...))`, then `save_config(&config)` — all public and sync.

## 2. Data model (`C:\MOBILIS\src\models.rs`)

All structs are `Clone + Debug + Serialize + Deserialize`. Field names are camelCase Rust identifiers (allowed via `#[allow(non_snake_case)]`), so serde emits the same JSON keys as the Node backend. Unknown JSON keys round-trip through a flattened `extra: Map<String, Value>`.

### `Item` (`models.rs:73`)

| Field | Type | `#[serde(default)]`? |
|---|---|---|
| `id` | `String` | no |
| `filename` | `String` | no |
| `path` | `String` (archive-root-relative, forward slashes) | no |
| `title` | `String` | no |
| `fandom` | `String` | no |
| `artist` | `String` | no |
| `tags` | `Vec<String>` | yes |
| `rating` | `f64` | yes — custom serializer emits whole numbers as JSON ints |
| `favorite` | `bool` | yes |
| `contentRating` | `String` | no |
| `date` | `String` | yes |
| `addedAt` | `String` | yes |
| `size` | `i64` | yes |
| `width` | `i64` | yes |
| `height` | `i64` | yes |
| `mime` | `String` | yes |
| `kind` | `String` (`"image"` / `"video"`) | yes |
| `hash` | `String` | yes |
| `sourcePath` | `String` | yes |
| `sourceUrl` | `String` | yes |
| `sourceHandle` | `String` | yes |
| `sourceAuthor` | `String` | yes |
| `sourceText` | `String` | yes |
| `note` | `String` | yes |
| `collectionIds` | `Vec<String>` | yes |
| `phash` | `Option<String>` | yes, `skip_serializing_if = "Option::is_none"` |
| `extra` | `Map<String, Value>` | `#[serde(flatten)]` |

`Item::from_lossy(value: Value) -> Item` never fails (coerces known fields, keeps the rest in `extra`). `store::record_to_item` uses strict deserialize first and falls back to `from_lossy`. **GUI should load through `store::load_state()` rather than calling `serde_json::from_str::<Item>` directly**, because the seven non-default fields would reject older records.

### `Collection` (`models.rs:169`)

```rust
pub struct Collection {
    pub id: String,
    #[serde(flatten)] pub extra: Map<String, Value>,
}
```
`Collection::from_lossy(value: Value) -> Collection`. **There is no `name` field** — the display name lives at `collection.extra["name"]` (see `search.rs:594-600` and `stats.rs:94-109`). Any GUI code that needs a name must read `extra`; this is where the now-deleted `desktop/` prototype's model was wrong.

### `WikiEntry` / `WikiLink` (`models.rs:190`, `models.rs:199`)

`WikiLink { pub url: String, pub label: String }` (both defaulted).

`WikiEntry` fields: `id: String` (required), `name: String`, `r#type: String` (serializes/deserializes as JSON key `"type"`), `aliases: Vec<String>`, `links: Vec<WikiLink>`, `implications: Vec<String>`, `notes: String`, `auto: bool`, `image: String`, `imageSource: String`, `avatarUrl: String`, `createdAt: String`, `updatedAt: String`, `#[serde(flatten)] extra: Map<String, Value>`. All except `id` are `#[serde(default)]`. `WikiEntry::from_lossy(value: Value) -> WikiEntry`.

### `Config` (`models.rs:275`)

`archiveRoot: String`, `organizeTemplate: String`, `defaultFandom: String`, `defaultArtist: String` (required), `sourceFolders: Vec<Value>`, `duplicateHandling: Value` (default `"skip"`), `backend: String` (default `"json"`), `tagCategories: Map<String, Value>`, `defaultContentRating: String` (default `"safe"`), `saucenaoApiKey: String`, `extra: Map<String, Value>` flattened. Helpers: `Config::default()`, `config_from_raw(&Value) -> Config`, `Config::apply_raw(&Map<String, Value>)`.

### `Db` (`state.rs:12`)

```rust
#[derive(Debug, Default)]
pub struct Db {
    pub items: Vec<Item>,
    pub collections: Vec<Collection>,
    pub wiki: Vec<WikiEntry>,
    pub config: Config,
}
```
No `Clone` derive — clone individual vectors or fields.

Other useful constants in `models.rs`: `CATEGORIES`, `WIKI_TYPES`, `CONTENT_RATINGS`, `VIDEO_EXT`, `MEDIA_EXT`, `THUMB_SUPPORTED_EXT`, `mime_for_ext(&str) -> Option<&'static str>`, `new_uuid() -> String`, `CSV_COLUMNS`.

## 3. Search / filtering (`C:\MOBILIS\src\search.rs` + `router.rs`)

| Function | Signature | Async? |
|---|---|---|
| `search::filter_items` | `pub fn filter_items(db: &Db, query: &Query) -> Vec<Item>` | No — the main one to reuse |
| `search::category_context` | `pub fn category_context(db: &Db) -> CategoryContext` | No |
| `search::tag_category` | `pub fn tag_category(db: &Db, ctx: &CategoryContext, tag: &str) -> String` | No |
| `search::locale_cmp` | `pub fn locale_cmp(a: &str, b: &str) -> Ordering` | No |
| `search::js_is_space` / `js_trim` / `js_number` | `pub fn js_is_space(char) -> bool`, `pub fn js_trim(&str) -> &str`, `pub fn js_number(&str) -> f64` | No |

Private helpers (not callable from the GUI): `tokenize_search`, `search_names`, `token_matches`, `normalize_search_date`, `parse_size_predicate`, `SizePredicate`, `SearchToken`, `CategoryContext`'s fields.

`Query` lives in `C:\MOBILIS\src\router.rs:22`:
```rust
#[derive(Debug, Clone, Default)]
pub struct Query(Vec<(String, String)>);   // tuple field is PRIVATE
impl Query {
    pub fn parse(query: Option<&str>) -> Self;
    pub fn get(&self, key: &str) -> Option<&str>;
    pub fn get_str(&self, key: &str) -> String;
    pub fn has(&self, key: &str) -> bool;
    pub fn pairs(&self) -> &[(String, String)];
}
```
`Query::parse` takes a URL query string (`k=v&k2=v2`), percent-decodes keys/values, converts `+` to space, and `get` returns the first value. Because the tuple field is private, the GUI must build one with `Query::parse(Some("q=..."))` — see the encoding gotcha in section 9.

### Query parameters read by `filter_items`

`q` (free-text search expression), `tag`, `fandom`, `artist`, `character`, `collection`, `fav` (`"1"` only), `minRating` (number, default 0), `kind`, `contentRating`, `sort`.

### `q` token syntax (`tokenize_search` / `token_matches`)

- Whitespace-separated tokens; leading `-` negates a token; `"quoted values"` keep spaces; `key:value` recognized only when the colon is not at position 0; otherwise the token becomes `text:` (bare words). Keys and values are lowercased.
- Bare text: case-insensitive substring over title, fandom, artist, note, filename, sourceUrl, sourceHandle, sourceText and all tags (joined with spaces).
- Keys supported: `artist` / `artisttag`; `copyright` / `series` / `fandom` / `copy`; `character` / `char` (tag category based); `general` / `tag` / `tags`; `rating` / `contentrating` with values `s|safe`, `q|suggestive`, `e|explicit`; `fav` / `favorite` with `yes|true|1` (anything else asserts *not* favorite); `collection` / `pool` (collection id or lowercased name from `extra`); `source` / `src` / `handle` (substring of sourceUrl/sourceHandle/sourceAuthor); `type` (exact `kind` or substring of `mime`); `after` / `since` and `before` / `until` (dates `YYYY-MM-DD`, `YYYY/MM/DD`, `YYYY.MM.DD`, `YYYYMMDD`, compared to first 10 chars of `addedAt`); `size` / `filesize` / `bytes` with optional `>=`, `<=`, `=`, `>`, `<` and optional `kb|mb|gb|tb` (1024-based).
- Wiki aliases are honored: a value matching a `WikiEntry` name/alias expands to that entry's name + aliases.
- Note the real ratings are `safe|suggestive|explicit` (no `questionable`), and `fav:no` is **not** a special token in the real engine (it means "not favorite" only because the value is not `yes/true/1`). This differed from the now-deleted `desktop/` prototype.

### Sort values (`filter_items` tail)

`""`/anything unknown = newest first (`addedAt` desc, byte order via `locale_cmp`); `oldest`; `title` (title or filename fallback); `rating` (desc, NaN → 0); `fandom` (then `addedAt`); `size` (desc). Sorting is stable.

## 4. Path helpers (`C:\MOBILIS\src\paths.rs`)

| Function | Signature | Purpose |
|---|---|---|
| `paths::root` | `pub fn root() -> &'static Path` | Walks up from the exe directory to the nearest ancestor containing `config.json` or `public/index.html` (the app root), falling back to the exe directory; cached in `OnceLock`. Mirrors Node `__dirname`. |
| `public_dir` / `data_dir` / `data_file` / `db_file` / `wiki_image_dir` / `backup_dir` / `thumb_dir` / `phash_dir` / `download_dir` / `config_file` | `pub fn …() -> PathBuf` | `<root>/public`, `<root>/data`, `<root>/data/archive.json`, `<root>/data/archive.db`, `<root>/data/wiki-images`, `<root>/data/backups`, `<root>/data/thumbs`, `<root>/data/phash`, `<root>/downloads`, `<root>/config.json`. |
| `resolve_archive_root` | `pub fn resolve_archive_root(config: &Config) -> PathBuf` | `resolve_path(root(), &config.archiveRoot)`; absolute `archiveRoot` wins, relative resolves under root. |
| `resolve_path` | `pub fn resolve_path(base: &Path, target: &str) -> PathBuf` | Lexical `path.resolve`. |
| `normalize_lexical` | `pub fn normalize_lexical(path: &Path) -> PathBuf` | Drops `.`, resolves `..`. |
| `from_stored_path` | `pub fn from_stored_path(root: &Path, stored: &str) -> Result<PathBuf, String>` | **Stored → absolute.** Collapses `/` and `\`, resolves under root, and refuses paths that escape the root (`Err("Path escapes archive root")`). Always use this for `item.path`. |
| `to_stored_path` | `pub fn to_stored_path(root: &Path, absolute: &Path) -> String` | Absolute → root-relative with forward slashes. |
| `js_extname` | `pub fn js_extname(name: &str) -> String` | JS `path.extname` semantics. |
| `safe_segment` | `pub fn safe_segment(input: &str, fallback: &str) -> String` | Filename sanitizer (Windows-reserved names, 90-char cap). |
| `tokens_for` | `pub fn tokens_for(meta: &Value, filename: &str, config: &Config) -> Tokens` | Template tokens (`Tokens` struct has public fields). |
| `relative_path_for` | `pub fn relative_path_for(meta: &Value, filename: &str, config: &Config) -> String` | Organize-template expansion for imports/reorganize. |
| `unique_destination` | `pub fn unique_destination(root: &Path, relative: &str) -> Result<PathBuf, String>` | Appends `-1`, `-2`, … until free. |

Thumbnail path: `serve::thumb_path_for(id: &str) -> PathBuf` (`C:\MOBILIS\src\serve.rs:213`) is **public** and returns `thumb_dir()/<id>.jpg`. (`media.rs:154` has a private duplicate.) `serve::thumb_supported(item: &Item, ffmpeg_available: bool) -> bool` is also public and reusable. Wiki images: `wiki_core::wiki_image_file(entry: &WikiEntry) -> Option<PathBuf>` validates the filename and returns `<root>/data/wiki-images/<basename>`; `wiki_core::image_ext_from(url, mime) -> &'static str`; `wiki_core::profile_image_url(raw) -> String`.

## 5. Stats helpers worth reusing for the sidebar (`C:\MOBILIS\src\stats.rs`)

- **`stats::stats_from(db: &Db) -> serde_json::Value`** — sync, pure. One call gives the whole dashboard object:
  - `total`, `favorites`, `videos` (counts),
  - `contentRatings`: `{safe, suggestive, explicit}` counts,
  - `fandoms`, `artists`: `[{name, total}]` sorted by count desc then `locale_cmp`,
  - `tags`: `[{name, total, category}]`,
  - `artistTags`, `copyrightTags`, `characterTags`, `generalTags`: category-filtered slices of `tags`,
  - `collections`: each collection object plus an injected `"total"` = number of items referencing `c.id`.
- `search::category_context(&Db) -> CategoryContext` + `search::tag_category(&Db, &CategoryContext, &str) -> String` for coloring tag chips the same way the web UI does.
- `wiki_core::wiki_with_counts(db: &Db) -> Vec<Value>` (each wiki entry plus `"total"`), `wiki_core::wiki_item_count`, `wiki_core::find_wiki(&[WikiEntry], &str) -> Option<usize>`, `wiki_core::wiki_key(&str) -> String`, `wiki_core::wiki_related_items`, `wiki_core::pick_wiki_artwork`.
- `media::find_duplicate_groups(db: &Db) -> Value` — pure; returns `{exact: [...], near: [...], missing: n}` with `keepId`/`keepReason` per group.
- `http::items_to_csv(&[Item]) -> String` — pure CSV export (despite living in `http.rs`).

## 6. AppState / Db locking, and offline safety (`C:\MOBILIS\src\state.rs`)

```rust
#[derive(Clone)]
pub struct AppState {
    pub db: Arc<RwLock<Db>>,                    // tokio::sync::RwLock -> async .read().await / .write().await
    pub ffmpeg_available: bool,                  // plain bool
    pub thumb_known_bad: Arc<Mutex<HashSet<String>>>,   // std::sync::Mutex
    pub thumb_generating: Arc<Mutex<HashSet<String>>>,  // std::sync::Mutex
    pub config_dirty: Arc<AtomicBool>,
}
impl AppState {
    pub fn new(db: Db, ffmpeg_available: bool) -> Self;
    pub fn mark_config_dirty(&self);
    pub fn mark_config_clean(&self);
    pub fn config_dirty(&self) -> bool;
}
```

**Yes — the GUI can safely load and save with no server running.** `store::load_state()` has no `AppState`, no HTTP types and no runtime requirement. `store::save_data(&AppState)` also touches no HTTP state; it only needs an `AppState` you constructed yourself with `AppState::new(load_state()?, media::detect_ffmpeg())` **and a tokio runtime**, because it awaits `state.db.read().await`. All the domain modules used by the GUI (`search`, `stats`, `wiki_core`, `paths`, `models`, `normalize`) are pure functions over `&Db`/`&[Item]`; `media::detect_ffmpeg` is a plain sync subprocess probe. Nothing requires an incoming request.

Caveats:
- `AppState.db` is a **tokio** `RwLock`, not `std::sync::RwLock`: every access must be `.read().await` / `.write().await` and therefore must happen on/with a tokio runtime. Do not hold a guard across egui frames — take it briefly, clone what you need, drop it.
- `config_dirty` starts `false`. If the GUI edits `Config`, call `mark_config_dirty()` before `save_data`, or call `store::save_config(&config)` directly; otherwise config edits silently do not persist. In the web app the router flushes this after every `/api/*` request (`router.rs:211-219`) — in desktop mode there is no such request.
- `thumb_known_bad` / `thumb_generating` are only consulted by `serve::serve_thumb`; a GUI that decodes existing thumbnail files directly does not need them (but `AppState` still owns them).
- **Do not run the server and the GUI as two processes at once.** There is no cross-process file lock; both call `load_state()` at startup and both write `archive.json`/`archive.db`, so last-writer-wins can lose edits. Make `--desktop` exclusive, or share one `AppState` inside one process.
- Rapid repeated `save_data` calls within one hour will not produce a new backup because of `rotate_backup`'s hourly gap.

## 7. Media helpers (`C:\MOBILIS\src\media.rs`)

Reusable without HTTP: `detect_ffmpeg() -> bool` (sync), `extract_video_thumb(src: &Path, dst: &Path)` (async), `spawn_thumb_batch(jobs: &[(PathBuf, PathBuf)])` (async, uses `spawn_blocking`), `queue_thumbs(&AppState, &[Item])` (sync wrapper that needs a live tokio runtime), `queue_phashes(&AppState, &[Item])` (same), `find_duplicate_groups(&Db) -> Value` (sync/pure). `scan_all_phashes` and `compute_phash_batch` are private. HTTP-bound: `handle_duplicates`, `handle_duplicates_scan`.

## 8. Integration pattern — implementation sketch (NOT applied)

Recommended shape in `C:\MOBILIS\src\main.rs`:

```rust
mod desktop_ui;   // add alongside the existing `mod …;` declarations

fn main() {                       // prefer a plain main over #[tokio::main]
    if std::env::args().skip(1).any(|a| a == "--desktop") {
        desktop_ui::run();        // creates its own multi-thread tokio Runtime
        return;
    }
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all().build().expect("tokio runtime");
    if let Err(e) = rt.block_on(run()) {
        eprintln!("Failed to start: {}", e);
        std::process::exit(1);
    }
}
```

Inside `desktop_ui::run()`:
1. Build a multi-thread `tokio::runtime::Runtime` and keep its `Handle`.
2. `let db = crate::store::load_state()?;` (sync), `let ffmpeg = crate::media::detect_ffmpeg();`, `let state = crate::state::AppState::new(db, ffmpeg);`.
3. Optionally `handle.block_on(crate::store::backfill_dimensions(&state))`.
4. Call `eframe::run_native(...)` on the main thread; store the `Handle` on the app struct for saves.
5. On "Save": mutate a clone of `Db` taken briefly via `handle.block_on(state.db.write())`, then `handle.block_on(crate::store::save_data(&state))`. For read-only screens (grid/search/stats/wiki), clone `Db`/`Vec<Item>` once under a short read lock and use the pure sync functions; no locks on every frame.
6. Decode thumbnails from `crate::serve::thumb_path_for(&item.id)` directly (see section 9).

Why not a second binary:
- A `[[bin]]` target in the same package is a **separate crate root**; it cannot see `mod store;` etc. declared privately in `main.rs`. You would need to introduce `src/lib.rs` with `pub mod …` and convert `main.rs` to use it — more churn than one `mod` line, and it changes the shape of a just-landed rewrite.
- A separate crate (the now-deleted `desktop/` prototype) would have to redefine every struct and reimplement search/stats — guaranteed drift (already observed).
- `paths::root()` discovers the app root by walking up from the exe (falling back to the exe directory), so a differently located binary can still read/write the wrong data directory — keep a single binary at the app root.
- Duplicate `Cargo.lock` / feature sets (the deleted `desktop/Cargo.toml` enabled only `image/jpeg`, which was insufficient for the crate's `media.rs` code paths that call `image::open` on TIFF/GIF/BMP/PNG).
- A `--desktop` flag keeps one artifact, one install location, one lockfile, and lets the server remain the default mode.

Future-proofing: if you later want a separate binary, the incremental path is to add a thin `src/lib.rs` that publicly re-exports the existing modules (`pub mod models; pub mod store; …`) and have both binaries depend on it — but that is not needed for this change.

## 9. Risks and gotchas

1. **Async vs blocking IO.** `load_state`, `write_json`, `sqlite_read_all`/`write_all`, `rotate_backup`, `save_config`, `file_stamp` and `image_dimensions` are all **blocking**. `save_data` and `backfill_dimensions` are `async` but their file IO is still synchronous inside the future. On a large archive a save/reload can freeze an egui frame. Load once at startup; save on explicit user action; consider `spawn_blocking` for the actual write if you add progress UI.
2. **Tokio runtime / eframe.** `AppState.db` is a `tokio::sync::RwLock`, and `queue_thumbs`/`queue_phashes` call `tokio::runtime::Handle::try_current()` and **silently no-op when no runtime exists** (`media.rs:229-235`, `351-357`). `eframe::run_native` is blocking and must run on the main thread on some platforms. Avoid `#[tokio::main]` + `run_native` on a `current_thread` runtime (would starve/deadlock background tasks); prefer the plain-`main` + dedicated runtime + `Handle::block_on` sketch above. Never call `Handle::block_on` from inside an async task, and never hold a `RwLock` guard while awaiting a save.
3. **Thumbnail decoding / image features.** Root `Cargo.toml:16` has `image = 0.25, default-features = false, features = ["jpeg", "png", "gif", "bmp", "tiff"]`. There is **no WebP or AVIF decoder**. Thumbnails on disk are always `<id>.jpg` (`serve::thumb_path_for`), and `THUMB_SUPPORTED_EXT = .jpg/.jpeg/.png/.gif/.bmp/.tif/.tiff` — all of those decode fine. Full-size WebP/AVIF source images therefore cannot be turned into egui textures with the current features; use `normalize::dimensions_from_bytes` for their size, or (separately, with care) add `image` features. egui upload recipe: `let img = image::load_from_memory(&bytes).ok()?.to_rgba8(); let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_flat_samples().as_slice()); let tex = ctx.load_texture(format!("thumb/{id}"), ci, egui::TextureOptions::LINEAR);` Cache `TextureHandle`s by id and prune them after a rescans (the deleted `desktop/src/main.rs:409-421` showed this pattern — copy the *pattern*, not its `model.rs`). `media::write_image_thumb` / `compute_phash` use `image::open` on source files; reuse via `spawn_thumb_batch` if you need generated thumbs, rather than reimplementing.
4. **Constructing `Query` for `filter_items`.** `Query::parse` percent-decodes, so a raw search string containing `%`, `&`, `=` or `+` would be mangled. Build a minimal encoder in the GUI: `q=` + percent-encode those four characters (and leave `:` `"`, `-`, spaces as-is or encode spaces to `+`), then `Query::parse(Some(&s))`. Alternatively map GUI filter widgets to the separate params (`tag`, `fandom`, `artist`, `character`, `collection`, `fav=1`, `minRating`, `kind`, `contentRating`, `sort`) and put only the free-text box in `q`.
5. **HTTP-coupled modules to avoid calling from the GUI.** `router::handle_request` / `handle_api`, everything in `http.rs` except `csv_cell`/`items_to_csv` (they return `axum::http::Response<Body>` / `AppError` and read request bodies), all of `serve.rs` except `thumb_path_for`/`thumb_supported` (they stream `Response<Body>` with Range/HEAD semantics), `routes_misc.rs`, `remote.rs`, `danbooru.rs` (handlers take `Request<Body>`), `media::handle_duplicates` / `handle_duplicates_scan`. `router::Query` itself is plain data and safe to use.
6. **Stored paths are sandbox-relative.** Always resolve `item.path` with `paths::from_stored_path(root, …)`; it refuses `..` escapes. `sourcePath` is likewise stored data, not a path you should blindly display/open without the same check. On Windows, `to_stored_path`'s `path_relative` compares components case-insensitively.
7. **Deserialization strictness.** `Item`, `Collection`, `WikiEntry`, `Config` each have a few required (non-defaulted) fields; older hand-edited archives can fail strict serde. Go through `store::load_state()` / `adopt_raw_state` / `*_from_lossy`, not direct `serde_json::from_str`.
8. **Single source of truth for config.** `config.backend` chooses JSON vs SQLite at both load and save time. Changing it in the GUI must go through `Config` + `save_config` and ideally a reload; `save_data` reads the backend from `Db.config`, and `load_state` performs the cross-backend migration only when the active store is empty.
9. **No shared in-memory state between processes.** See section 6 — exclusive `--desktop` mode avoids lost updates; if you ever want both, run the server's axum app on a background task in the same process with the same `AppState`.

## 10. Reuse checklist

| GUI need | Reuse this (absolute file) |
|---|---|
| Load archive + config, backend migration | `store::load_state` — `C:\MOBILIS\src\store.rs` |
| Save everything | `store::save_data(&AppState)` / sync `save_config` + `sqlite_write_all`/`write_json` — same file |
| Grid / search / filters | `search::filter_items(&Db, &router::Query)` — `C:\MOBILIS\src\search.rs`, `C:\MOBILIS\src\router.rs` |
| Sidebar counts / dashboard | `stats::stats_from(&Db)`, `wiki_core::wiki_with_counts(&Db)` — `C:\MOBILIS\src\stats.rs`, `C:\MOBILIS\src\wiki_core.rs` |
| Wiki CRUD helpers, aliases, images | `wiki_core::*` — `C:\MOBILIS\src\wiki_core.rs` |
| Data dirs, archive root, media/stored path conversion | `paths::*` — `C:\MOBILIS\src\paths.rs`; `serve::thumb_path_for` — `C:\MOBILIS\src\serve.rs` |
| Details: width/height without pixel decode | `normalize::image_dimensions` — `C:\MOBILIS\src\normalize.rs` |
| Thumbnail generation, duplicates, ffmpeg probe | `media::*` (non-handler functions) — `C:\MOBILIS\src\media.rs` |
| Shared state / config-dirty flag | `state::AppState` / `state::Db` — `C:\MOBILIS\src\state.rs` |
| Types / constants | `models::*` — `C:\MOBILIS\src\models.rs` |
| CSV export | `http::items_to_csv` — `C:\MOBILIS\src\http.rs` |
