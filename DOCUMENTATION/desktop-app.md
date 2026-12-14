# MOBILIS native desktop app

A focused guide to the native egui/eframe window. It is the **same `mobilis.exe`**
as the browser/server mode, launched with `--desktop`; there is no second binary,
no HTTP client and no duplicated data model. `src/desktop_ui.rs` is a thin view
over the real backend modules: `store::load_state`, `router::Query`,
`search::filter_items`, `models::Item` and `paths::thumb_dir`.

For the browser/server mode, the full feature docs and search syntax are in
`README.md`; the HTTP route table is in
[rust-backend-api.md](rust-backend-api.md).

## Launching

- Double-click **`mobilis.exe`** (or run **`start-desktop.bat`**) and the native
  window opens. Release builds are windowed-subsystem, so no console window is
  created at all; server mode re-attaches to the console of the cmd window that
  `start.bat` opens.
- `--desktop` / `--gui` are still accepted for compatibility, but they are no
  longer needed. Build once with `cargo build --release`
  (`target\release\mobilis.exe`); `eframe`/`egui` are already in `Cargo.toml`.
- Server mode is now explicit: **`mobilis.exe --server`** (what `start.bat`
  passes) keeps the axum/browser behavior. `src/main.rs` checks for `--server`
  **before** calling `run()`, so desktop mode never starts axum, never binds a
  port, ignores `PORT`, prints no server banner, and does **not** run the ffmpeg
  detection or `store::backfill_dimensions` that server startup does. `public/`
  is not needed. (The `#[tokio::main]` runtime is created, but the GUI uses only
  blocking/synchronous `store` helpers.)
- `eframe::run_native` opens a window titled **MOBILIS**, default 1400 × 900
  logical points, and `DesktopApp::new()` loads the archive with
  `store::load_state()`: creates `data/`, `data/wiki-images`, `data/thumbs`,
  `data/phash`, reads (or creates) `config.json`, loads `data/archive.json` or
  `data/archive.db` per `config.backend` (migrating from the other store if the
  active one is empty), and creates the resolved archive root. The status line
  then reads `Loaded N items`.
- **Paths are exe-relative.** `paths::root()` is the executable's parent
  directory (not the working directory), so `config.json`, `data/...` and the
  default `archive/` root resolve next to the exe. Keep `mobilis.exe` at the app
  root beside `config.json` and `data/`; running the copy inside
  `target\release\` makes that folder the app root and shows an empty archive.

## What's in the window

The window mirrors the browser dashboard's layout and palette: a 250-point
sidebar, a top bar with search + toolbar, active-filter chips, a card grid (or
list), and a right-hand details panel.

| Region | Contents |
|---|---|
| Left sidebar | Brand block (**✦ MOBILIS**, "tag-first, local-only"); browser nav rows **All media / Favorites / Images / Videos / Wiki** with live counts; then **Collections**, **Series / Copyright**, **Characters**, **Artists** and **General tags** filter lists with occurrence counts; footer **Duplicates** and **Settings** buttons plus the resolved archive folder. In the Wiki view the sidebar shows the wiki index (name, type, aliases, notes) and the selected entry's details/image instead. |
| Top bar, first line | Search box (hint `char:sailor_moon artist:yume -rating:e "blue dress"`), a clear **×** button, **⟳ Rescan**, and the keyboard-shortcut hint. |
| Top bar, toolbar line | Page title (`All media`, `Favorites`, `Images`, `Videos`, `Wiki · name`, or the collection name), `N items`, and on the right: star filter, content-rating filter, sort combo and the grid/list toggle. |
| Active filters | Removable chips for every sidebar/quick filter (series, artist, collection, wiki, tag, favorite, rating, content, type, stars), like the browser's `.active-filters`. |
| Center | Scrollable card grid (190-point cards: thumbnail, favorite/video/rating badges, title, artist • series, up to three mini tags, stars, quick-favorite) or a compact list view. Empty results show a centered empty state. |
| Right details panel | Selected item's title and file line; content-rating pills; clickable 5-star rating + numeric field; Favorite checkbox; Title/Artist/Fandom fields; comma-separated tag editor with live colored category chips; Note; Source URL/Handle/Author/Text/Path; the stored file path; the item id; **📂 Show in folder** and a primary **Save** button. The **×** in the header closes it. |
| Windows | **Duplicates** lists exact and near-duplicate groups from `media::find_duplicate_groups` (click a name to select it); **Settings** shows the archive root, backend and counts, and points at the browser dashboard for editing. |

## Search: how it maps to the real `search::filter_items`

`effective_query()` builds a URL-query-shaped string and feeds it to
`Query::parse` (URLSearchParams semantics: percent-decoding, `+` → space, first
value wins). Because `Query::parse` decodes, the free text is form-encoded with
`url::form_urlencoded::byte_serialize`, so `%`, `&`, `=` and `+` cannot corrupt
the query. `compute_matches()` then calls `filter_items(&self.db, &query)` — the
same pipeline the axum server uses — and the result is **cached**: it is only
recomputed when the query fingerprint (or the archive revision) changes, not on
every frame.

| GUI control | Query key | Handling in `filter_items` |
|---|---|---|
| Search box | `q` | Tokenized by `tokenize_search`; tokens are ANDed (`tokens.iter().all`) |
| Series facet | `fandom` | Exact `item.fandom` match (wiki alias expansion via `search_names`) |
| Artist facet | `artist` | Exact `item.artist` match (same alias expansion) |
| Collection | `collection` | Collection id membership |
| Character / general tag | `q` (`char:` / `tag:` token) | Tag-category match / any-tag match |
| Favorites / Images / Videos | `q` (`fav:yes`, `type:image`, `type:video`) | Same tokens as the browser's quick views |
| Content rating | `contentRating` | Exact content rating |
| Star filter | `minRating` | Minimum star rating |
| Sort combo | `sort` | Stable sort at the tail of `filter_items` |

### `q` token syntax (from `src/search.rs`)

- Whitespace-separated; a leading `-` negates a token; keys and values are
  lowercased; `key:value` is recognized only when the colon is not at position 0,
  otherwise the token is free text.
- **Bare words** are case-insensitive substrings over title, fandom, artist, note,
  filename, `sourceUrl`, `sourceHandle`, `sourceText` and all tags.
- Keys and aliases: `artist` / `artisttag`; `series` / `copyright` / `fandom` /
  `copy`; `char` / `character` (tag-category based); `tag` / `general` / `tags`;
  `rating` / `contentrating` with `s|safe`, `q|suggestive`, `e|explicit`;
  `fav` / `favorite` with `yes|true|1` (any other value asserts *not* favorite —
  `-fav:no` therefore means "favorites"); `collection` / `pool` (collection id
  or lowercased name); `source` / `src` / `handle` (substring of URL/handle/
  author); `type` (exact `kind` or substring of `mime`); `after` / `since` and
  `before` / `until` (dates `YYYY-MM-DD`, `YYYY/MM/DD`, `YYYY.MM.DD`,
  `YYYYMMDD`, compared with the first 10 chars of `addedAt`); `size` /
  `filesize` / `bytes` with optional `>=`, `<=`, `=`, `>`, `<`, default `>=`,
  and 1024-based `kb|mb|gb|tb` suffixes.
- Values matching a wiki entry name/alias expand to that entry's name plus its
  aliases (`search_names`). Tag categories come from `config.tagCategories`,
  wiki entries, and the artist/series sets built by `category_context`.
- **Quoted values:** a token beginning with `"` keeps spaces
  (`"blue dress"`). Tokenization splits on whitespace *before* looking for the
  colon, so a `key:"two words"` token cannot work as written; the README's
  `tag:"blue dress"` example is not a valid phrase query in the Rust engine.

### Sort modes

| Label | `sort` value | Behavior |
|---|---|---|
| Newest | `newest` | Default branch: `addedAt` descending |
| Oldest | `oldest` | `addedAt` ascending |
| Title | `title` | Title (or filename fallback), locale-style comparison |
| Rating | `rating` | `rating` descending, NaN → 0 |
| Fandom | `fandom` | Fandom, then `addedAt` |
| Size | `size` | File size descending |

Sorting is stable; `newest` is not a special branch, it just lands in the
`filter_items` default, which is also newest-first.

## Save and Rescan

**Save** applies the comma-separated tag editor to the selected item (split on
`,`, trim, drop empties), then persists the **whole** archive:

1. `store::rotate_backup(items, collections, wiki)` writes a rolling JSON
   snapshot to `data/backups/archive-YYYYMMDD-HHMMSS.json`: at most **one per
   hour**, **newest 20 kept**, best-effort (failures never break a save). This
   happens with either storage backend.
2. If `config.backend == "sqlite"`: `store::sqlite_write_all(...)` — one
   transaction, DELETE + INSERT of all rows. Otherwise
   `store::state_payload(...)` + `store::write_json(&paths::data_file(), ...)`:
   2-space pretty JSON written to `<file>.tmp` and **atomically renamed** over
   `data/archive.json`.

These are the same synchronous primitives `store::save_data` uses, so the
on-disk schema is identical. `config.json` is not rewritten (the GUI has no
settings editor). The result is `Saved N items` or `Could not save archive: …`
in the top bar. Note that Save writes only metadata — no media files are moved,
deleted or rewritten.

**Rescan** calls `store::load_state()` again (re-reading config + archive),
prunes cached textures for ids no longer present, clears the selection if it is
gone, and reports `Rescanned: N items`. **Anything edited in the details panel
but not Saved is discarded.** Textures for items that remain are reused, so a
thumbnail file regenerated on disk is not re-decoded until the window restarts.

## Where thumbnails come from

`load_thumbnail` reads `<paths::thumb_dir()>/<id>.jpg`, i.e.
`<app root>/data/thumbs/<item id>.jpg`. Those JPEGs are produced by the **server**
on import (`media::queue_thumbs` / `write_image_thumb`, ffmpeg frame extraction
for videos) or on the first `/thumb/<id>` request, or by the thumbnail scripts —
see `README.md` → *Thumbnails & video previews* and
[rust-backend-api.md](rust-backend-api.md) §4.3. The GUI **only decodes cached
files**; it does not generate them, does not probe for ffmpeg, and does not call
`/thumb/<id>`. (The comments in `src/desktop_ui.rs` say
`<archive root>/data/thumbs/<id>.jpg`, but `paths::thumb_dir()` is actually
app-root-relative.)

Decoding uses `image::load_from_memory(...).to_rgba8()` → `egui::ColorImage` →
`ctx.load_texture("thumb/<id>", ..., LINEAR)`; results are cached once per id in
`HashMap<String, Option<TextureHandle>>`. The `image` crate is built with
jpeg/png/gif/bmp/tiff (no WebP/AVIF), which is fine because cached thumbs are
always JPEG. A missing or undecodable file gives the `No thumbnail` + short-id
placeholder button, including for formats the server could not thumbnail.
Deleting `data/thumbs` forces a rebuild in server mode.

## Data safety

- **Do not run the GUI and the server at the same time.** Both call
  `load_state()` at startup and both write `data/archive.json` /
  `data/archive.db`; there is no cross-process file lock, so last-writer-wins can
  silently lose edits. Close the minimized server window before launching the
  desktop app, and vice versa.
- The native GUI has **no delete action**; deleting an entry is only possible in
  the browser UI, where `DELETE /api/items/{id}` (rust-backend-api.md §4.1)
  removes the metadata record and **keeps the file** unless the optional
  `{"deleteFile":true}` / *Delete file too* is used — the README's *Data safety*
  rule. Save and Rescan never touch media files.
- Unsaved detail edits are lost on Rescan or window close; Save on explicit user
  action. Every Save invokes the rolling backup rotation (hourly gap, 20 kept)
  into `data/backups` before writing metadata.

## Internal vocabulary

Project docs use these names for the app's concepts; the window itself currently
uses plain labels (Browse, Search, Details).

| Term | Means |
|---|---|
| chambers | Folders / the archive's folder tree |
| the log | Notes and wiki pages |
| specimens | Item records |
| surfacing | Search results |
| the manifest | The operator query bar (the Search box) |

## Performance

The window is a native Rust loop with no HTTP and no browser, and the hot paths
are cached:

- **Result list** (`matches`) is recomputed only when a fingerprint of the query
  inputs (search text, facets, collection, wiki scope, quick filters, sort,
  archive revision) changes. Typing in the search box re-runs the backend
  pipeline once per change; scrolling and hovering do not.
- **Facets** (series, artists, character/general tags, collections, wiki rows,
  tag categories and nav counts) are rebuilt only when the archive changes
  (load, Rescan, Save), not per frame.
- **Thumbnails and wiki images** are decoded once per id into GPU textures and
  reused; the caches are pruned on Rescan.
- The grid takes the cached list out for the frame (`std::mem::take`) and puts
  it back, so rendering can mutate the selected item without cloning every
  record.

## Feature parity (browser UI only — future work)

The native window can browse, facet-filter, search, sort, switch grid/list,
edit the selected item's fields, Save, Rescan, show a file in Explorer, and
inspect duplicates. The following browser/server features are **not yet** in
the native GUI:

- [ ] **Imports** — Add media / drag & drop, folder scan, Link (Twitter/X), URL
      / downloader imports
- [ ] **Settings editing** — archive root, folder template, tag categories,
      duplicate handling, JSON ↔ SQLite backend, SauceNAO key (the window shows
      them read-only)
- [ ] **Bulk ops** — bulk mode: add/remove tags, set ratings, add to
      collections, delete entries
- [ ] **Duplicates scanning** — the report is shown, but "Fingerprint missing
      images" is not wired up
- [ ] **SauceNAO** — "Find source" reverse-image search
- [ ] **Danbooru API** — the read-only `/danbooru/v1/posts.json` HTTP API exists
      only in server mode; desktop mode opens no port
- [ ] **Collections / wiki editing** — collection CRUD and membership, wiki
      page editing (aliases, implications, links)
- [ ] **Media & file ops** — full-size image/video playback, reorganize/rename,
      backup download and JSON/CSV export/import
- [ ] **UI polish** — autocomplete/typeahead, tag suggestions in editors
