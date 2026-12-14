# MOBILIS native desktop app

A focused guide to the native egui/eframe window. It is the **same `mobilis.exe`**
as the browser/server mode, launched with `--desktop`; there is no second binary,
no HTTP client and no duplicated data model. `src/desktop_ui.rs` is a thin view
over the real backend modules: `store::load_state`, `router::Query`,
`search::filter_items`, `models::Item` and `paths::thumb_dir`.

For the browser/server mode, the full feature docs and search syntax are in
`README.md`; the HTTP route table is in
[rust-backend-api.md](rust-backend-api.md).

## Launching and the `--desktop` flag

- Double-click **`start-desktop.bat`** (the native-GUI launcher). It runs
  `mobilis.exe --desktop`.
- Or run **`mobilis.exe --desktop`** / **`mobilis.exe --gui`** directly; `--gui` is
  an alias for the same flag. Build once with `cargo build --release`
  (`target\release\mobilis.exe`); `eframe`/`egui` are already in `Cargo.toml`.
- `src/main.rs` checks `std::env::args().skip(1).any(|arg| matches!(arg.as_str(), "--desktop" | "--gui"))`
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

| Region | Contents |
|---|---|
| Top bar | `MOBILIS` heading; **Search** single-line box (the "manifest", hint `artist:name tag:foo -fav:no`); live `matches / total items` count; **Rescan** button; **Sort** combo box. Second line shows a red error, a green status (`Loaded/Saved/Rescanned …`), or — when neither is set — `Files: <resolved archive root> • backend: json|sqlite`. |
| Left sidebar | **Browse**, **Clear filter**, and two collapsible facet lists: **Series / Fandom (n)** and **Artists (n)**. Names come from distinct non-empty `item.fandom` / `item.artist` values, sorted alphabetically with occurrence counts. Clicking a facet selects it; clicking the same one again toggles it off. |
| Center grid | Vertical scroll area with 144-point thumbnail cells, 1–8 columns depending on width, 12-point spacing. Each cell is an image button (or a `No thumbnail` + short-id placeholder), the title (falling back to the filename) and the artist. Clicking selects an item; the selected cell is highlighted. `No matching items.` when empty. |
| Right details panel | Scrollable editor for the selected item: title heading; **Title**, **Artist**, **Fandom** text fields; **Content rating** combo (`safe` / `suggestive` / `explicit`); **Star rating** numeric field (commits only if it parses); **Favorite** checkbox; **Tags (comma separated)** multiline; **Note** multiline; **Source** fields URL, Handle, Author, Text, Path; the item id; and **Save**. These edits live in memory until Save. |

## Search: how it maps to the real `search::filter_items`

`effective_query()` builds a URL-query-shaped string and feeds it to
`Query::parse` (URLSearchParams semantics: percent-decoding, `+` → space, first
value wins). Because `Query::parse` decodes, the free text is form-encoded with
`url::form_urlencoded::byte_serialize`, so `%`, `&`, `=` and `+` cannot corrupt
the query. `filtered()` then calls `filter_items(&self.db, &query)` — the same
pipeline the axum server uses — on every frame.

| GUI control | Query key | Handling in `filter_items` |
|---|---|---|
| Search box | `q` | Tokenized by `tokenize_search`; tokens are ANDed (`tokens.iter().all`) |
| Series facet | `fandom` | Exact `item.fandom` match (wiki alias expansion via `search_names`) |
| Artist facet | `artist` | Exact `item.artist` match (same alias expansion) |
| Sort combo | `sort` | Stable sort at the tail of `filter_items` |

The facet filter is ANDed with the `q` expression and the other parameter
filters. `filter_items` also understands `tag`, `character`, `collection`,
`fav=1`, `minRating`, `kind` and `contentRating`, but the native GUI does not
expose widgets for those.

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

## Feature parity (browser UI only — future work)

The native window can browse, facet-filter, search, sort, edit the selected
item's fields, Save and Rescan. The following browser/server features are **not
yet** in the native GUI:

- [ ] **Imports** — Add media / drag & drop, folder scan, Link (Twitter/X), URL
      / downloader imports
- [ ] **Settings** — archive root, folder template, tag categories, duplicate
      handling, JSON ↔ SQLite backend, SauceNAO key
- [ ] **Bulk ops** — bulk mode: add/remove tags, set ratings, add to
      collections, delete entries
- [ ] **Duplicates** — exact/near-duplicate groups and fingerprint scanning
- [ ] **SauceNAO** — "Find source" reverse-image search
- [ ] **Danbooru API** — the read-only `/danbooru/v1/posts.json` HTTP API exists
      only in server mode; desktop mode opens no port
- [ ] **Collections / wiki editing** — collection CRUD and membership, wiki
      pages with aliases, implications, links and galleries
- [ ] **Media & file ops** — full-size image/video playback, Show in folder,
      reorganize/rename, backup download and JSON/CSV export/import
- [ ] **UI polish** — autocomplete/typeahead, star and content-rating/kind
      filters, active-filter chips, grid/list toggle, keyboard navigation
