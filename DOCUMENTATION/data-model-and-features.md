# MOBILIS — Data Model & Feature Spec

> **Status (2026-12-14): native-only, all Rust.** Server mode (`mobilis.exe --server`), the
> browser dashboard (`public/`), the HTTP and Danbooru-compatible APIs, and the `.bat`
> launchers were **removed on 2026-12-14**. The native egui/eframe window — double-click
> `mobilis.exe` — is the only mode. Therefore **section 2 (browser-UI feature list) and
> section 3 (HTTP endpoint catalog) are historical**: they document the removed
> browser/server build and are kept for reference only. Section 1 (data model) and
> section 4 (paths/caches) still describe the on-disk format the native window reads and writes.

This is a reference for the data model of the native (egui/eframe) app. The schemas below were
derived from files on this machine: `config.json`, `data/archive.json` (**snapshot as of
2026-12-13**: 137 KB; 147 items, 21 wiki entries, 0 collections), the six backups in
`data/backups`, `README.md`, `DOCUMENTATION/feature-expansion-and-differentiators.md`,
`.gitignore`, plus spot-checks of `data/thumbs`, `data/phash`, and `D:\Archive`. The old
browser/server sources (`public/index.html`, `public/app.js`, `public/styles.css`, `server.js`,
`start.bat`) were also consulted before their removal; references to them below are historical.

**All item counts, hashes, field-presence counts and backup contents quoted below are a
snapshot as of 2026-12-13**, not a live measurement; verify against the current data before
relying on them. Image thumbnails are generated natively on import, and dHash fingerprints by
the native "Fingerprint missing images" action, in `src/media.rs` with the `image` crate —
`scripts/make-thumbs.ps1` and `scripts/make-phash.ps1` were removed in `7888d2e`, and there are
no transient `data/phash/<itemId>.hash` files.

`mobilis.exe` is the single self-contained app binary. Double-clicking it opens the native
window, which reads and writes the same on-disk files directly; it opens no port and needs no
browser. The Rust source lives in `src/` in this repository.

---

## 1. Exact JSON schemas (current data model)

The field definitions below are the authoritative on-disk format. Endpoint names and
`server.js` mentions in this section are **historical provenance** from the removed
browser/server build; they do not describe current behavior.

### 1.1 `data/archive.json` (root)

```jsonc
{
  "items":      [ /* ItemRecord, see 1.2 */ ],
  "collections":[ /* CollectionRecord, see 1.3 */ ],
  "wiki":       [ /* WikiEntry, see 1.4 */ ]
}
```

* All three arrays are always present (the loader defaults missing ones to `[]`; historically
  `adoptRawState` in `server.js`).
* Key order varies: the live file is `collections, items, wiki`; older backups are `items, collections, wiki`. Do not depend on order.
* Written atomically: JSON pretty-printed with 2-space indent to `<file>.tmp`, then renamed over the original.
* The same three arrays are stored in `data/archive.db` (SQLite) as three tables `items(id TEXT PRIMARY KEY, data TEXT)`, `collections(...)`, `wiki(...)`, one JSON blob per row — if `config.backend == "sqlite"`. Current config is `"json"`, so `archive.json` is authoritative.

### 1.2 Item record (`items[]`)

In the 2026-12-13 snapshot, all 25 fields below are present on all 147 items. Types are the
on-disk JSON types (ISO date strings, not numbers). Values are written by the native
import/edit paths in `src/`; any `server.js` behavior mentioned here is historical.

| Field | JSON type | Required / default | Meaning & limits |
|---|---|---|---|
| `id` | string | required; UUID v4 | Generated in Rust (`models::new_uuid()`); historically `crypto.randomUUID()`. Stable primary key. |
| `filename` | string | required | Basename only, sanitized (`safeSegment`, <=90 chars, Windows-illegal chars to `_`, reserved names prefixed `_`). |
| `path` | string | required | **Relative to archive root, forward slashes only** (e.g. `Fate_Samurai Remnant/@ym_1095/HUM6jSYbUAMY6Ai.jpg`). |
| `mime` | string | required | From extension map: `image/jpeg`, `image/png`, `image/gif`, `image/webp`, `image/bmp`, `image/avif`, `video/mp4`, `video/webm`, `video/x-matroska`, `video/quicktime`, `video/x-msvideo`, `video/x-m4v`. |
| `kind` | `"image"` or `"video"` | required | Derived from extension: images `.png .jpg .jpeg .gif .webp .bmp .avif`; video `.mp4 .webm .mkv .mov .avi .m4v`. All 147 items in the 2026-12-13 snapshot are `image`. |
| `size` | integer | required; 0 fallback | Bytes on disk. |
| `width` | integer | required; 0 fallback | Pixels; 0 for videos and unknown formats. Backfilled at startup for old images. |
| `height` | integer | required; 0 fallback | Pixels. |
| `hash` | string | required; `""` default | SHA-256 hex of the file bytes; used only for exact-duplicate detection. **Empty on all 147 items in the 2026-12-13 snapshot.** |
| `phash` | string | optional; `""` until generated | 16-char lowercase hex **dHash** (64 bits). Computed natively in `src/media.rs` by the "Fingerprint missing images" action (historically also queued after server-mode imports); present on all 147 items in the 2026-12-13 snapshot. |
| `sourcePath` | string | required; `""` default | Absolute original path when imported from a folder (dedup marker). |
| `sourceUrl` | string | required; `""` default | Original post/image URL (Link, URL, metadata import). |
| `sourceHandle` | string | required; `""` default | X/Twitter handle without `@`. |
| `sourceAuthor` | string | required; `""` default | Author display name. |
| `sourceText` | string | required; `""` default | Post text, truncated to 2,000 chars. |
| `collectionIds` | string[] | required; `[]` default | Collection UUIDs. Empty on all items in the 2026-12-13 snapshot. |
| `addedAt` | ISO-8601 string | required | UTC timestamp when archived; used for sorting and `after:`/`before:` search. |
| `title` | string | <=200; default `""` | Display title; upload defaults to filename stem. |
| `fandom` | string | <=120; default `""` | Series / copyright (UI label **Series**; the persisted wiki/category type is `copyright`). Defaults from `config.defaultFandom` on Link import. |
| `artist` | string | <=120; default `""` | Artist name/handle. |
| `tags` | string[] | required; `[]` | <=60 items, each <=60 chars. Input prefixes (`artist:`, `char:`, `series:`, `general:`, `tag:`) are **stripped** and recorded in `config.tagCategories`. |
| `rating` | integer | 0-5; default 0 | Star rating. All 147 items in the 2026-12-13 snapshot are 0. |
| `favorite` | boolean | default `false` | 18/147 true in the 2026-12-13 snapshot. |
| `note` | string | <=4,000; default `""` | Free text. |
| `date` | ISO-8601 string | default `""` | "Post/upload date" from source metadata (Twitter/FxTwitter, `date:` sidecars). Different from `addedAt`; may be empty. |
| `contentRating` | `"safe"`, `"suggestive"`, `"explicit"` | default from config | Content rating; 2026-12-13 snapshot: 131 safe, 16 suggestive. |

Real example, abbreviated/redacted from the first record in `data/archive.json`:

```json
{
  "addedAt": "2026-12-11T13:00:00.623Z",
  "artist": "@ym_1095",
  "collectionIds": [],
  "contentRating": "safe",
  "date": "2026-12-11T13:00:00.623Z",
  "fandom": "Fate/Samurai Remnant",
  "favorite": true,
  "filename": "HUM6jSYbUAMY6Ai.jpg",
  "hash": "",
  "height": 2008,
  "id": "e50ac0e6-…-558f817a7954",
  "kind": "image",
  "mime": "image/jpeg",
  "note": "",
  "path": "Fate_Samurai Remnant/@ym_1095/HUM6jSYbUAMY6Ai.jpg",
  "phash": "70ec969ecebf5c1d",
  "rating": 0,
  "size": 247434,
  "sourceAuthor": "", "sourceHandle": "", "sourcePath": "",
  "sourceText": "", "sourceUrl": "",
  "tags": [],
  "title": "<redacted title> (1/4)",
  "width": 1299
}
```

Other observed values: `tags` such as `["Takeru Yamato", "Iori Miyamoto"]` (plain tag strings,
no category prefix stored); `fandom` appears both as `Fate/Samurai Remnant` and
`Fate_Samurai Remnant` (duplicate series names — normalization is loose, see section 4).

### 1.3 Collection record (`collections[]`)

```jsonc
{
  "id": "uuid-v4",          // string, crypto.randomUUID()
  "name": "string",         // <=100 chars, trimmed; required on create
  "description": "string",  // <=400 chars; default ""
  "createdAt": "ISO-8601"   // UTC timestamp
}
```

* Created and managed in the native Collections window; only `name`/`description` are editable.
  (Historically these operations were `POST /api/collections` and `PATCH /api/collections/<id>`;
  those endpoints were removed with server mode.)
* Deleting a collection removes its id from every item's `collectionIds`; it never deletes media.
* List responses add a computed `total` field (number of items in the collection) to a copy of
  each record; historically via `GET /api/state` / `GET /api/wiki` (removed).
* In the 2026-12-13 snapshot, all backups and the live file have `collections: []`.

### 1.4 Wiki entry (`wiki[]`)

```jsonc
{
  "id": "uuid-v4",
  "name": "string",             // <=120 chars, canonical tag name
  "type": "artist" | "copyright" | "character" | "general",
  "aliases": ["string"],        // <=30, each <=80, leading '@' stripped, dedup case-insensitively
  "links": [ { "url": "https://…", "label": "string" } ],  // <=20; http(s) only; url <=500, label <=80
  "implications": ["string"],   // <=30, each <=80; "when item has this tag, suggest these tags"
  "notes": "string",            // <=8,000 chars on UI save; <=4,000 on metadata import
  "auto": boolean,              // true = auto-created stub; set false on any user edit
  "image": "string",            // basename of cached artwork; "" in all entries in the 2026-12-13 snapshot
  "imageSource": "string",      // provenance tag: "" | "url" | "manual" | "artwork" | "avatar"
  "avatarUrl": "string",        // <=500; artist avatar URL
  "createdAt": "ISO-8601",
  "updatedAt": "ISO-8601"
}
```

* List responses add computed `total` (number of items whose artist, fandom or tags match the
  entry **or any alias**); a single-entry view also returns the matching `items` (full item
  records). Historically these were `GET /api/wiki` / `GET /api/wiki/<id>` / `GET /api/state`
  (endpoints removed with server mode).
* Matching key (`wikiKey`): lowercase, trim, strip one leading `@`, collapse whitespace to `_`. So `usagi`, `@Usagi`, `Usagi Sailor` are distinct except for the `@`/case/underscore normalization.
* Renaming a wiki entry rewrites matching `artist`, `fandom`, tags, `config.tagCategories` keys and other entries' `implications` across the archive.
* Stubs are auto-created on import for artist/fandom/tags except `unknown` and `unsorted`; Link import also stores handle/author as aliases and the source URL as a labelled link.
* **Wiki images are not editable.** Historically the Node server contained helper functions
  (`writeWikiImage`, `wikiImageFromUrl`, `refreshWikiAvatar`, `clearWikiImage`,
  `autoFillWikiImages`) but no HTTP endpoint called them; those helpers are not surfaced in the
  native window. `data/wiki-images/` existed and was empty in the 2026-12-13 snapshot; do not
  build UI around these fields.

> The persisted wiki type is `copyright` (one of `artist`, `copyright`, `character`,
> `general` — `src/models.rs:17-18`); the UI labels it **Series**. README's older
> "artist, series, character or general" wording means `copyright`, not a stored `series` token.

### 1.5 Root `config.json`

File lives at the **app root** (`C:\MOBILIS\config.json`), not under `data/`, and is gitignored.
The loader merges file contents over `DEFAULT_CONFIG`, preserving unknown keys; the native
Settings window writes individual fields via `desktop_settings::save`
(`src/desktop_settings.rs`). Historically `PUT /api/config` spread the request body over the
current config and then coerced defaults; that endpoint was removed with server mode.

| Key | Type | Default (`DEFAULT_CONFIG`) | Value (2026-12-13 snapshot) | Notes |
|---|---|---|---|---|
| `archiveRoot` | string | `"archive"` | `"D:\\Archive"` | Absolute or relative to app directory. |
| `organizeTemplate` | string | `"{fandom}/{artist}/{filename}"` | same | Folder layout; tokens below. |
| `defaultFandom` | string | `"Unsorted"` | `"Unsorted"` | Fallback series. |
| `defaultArtist` | string | `"Unknown"` | `"Unknown"` | Fallback artist. |
| `defaultContentRating` | `"safe"`, `"suggestive"`, `"explicit"` | `"safe"` | `"safe"` | Invalid values coerced to `safe`. |
| `duplicateHandling` | `"skip"`, `"rename"` | `"skip"` | `"skip"` | `skip` dedupes by SHA-256; anything else keeps both. |
| `backend` | `"json"`, `"sqlite"` | `"json"` | `"json"` | SQLite stores the same three arrays in `data/archive.db` (see 1.1); the old server needed Node 22.5+ `node:sqlite`, but the current app is all Rust. |
| `tagCategories` | object: `{ tagName: "artist"/"copyright"/"character"/"general" }` | `{}` | `{}` | Set by Tag Manager or by typed tag prefixes. |
| `sourceFolders` | string[] | `[]` | `[]` | Legacy field, formerly shown in the removed browser Settings modal; not editable in the native Settings window, where it round-trips untouched (`src/desktop_settings.rs:36-43,101-102`). |
| `saucenaoApiKey` | string | `""` | `""` | Optional reverse-image API key. |

Folder-layout tokens (historically from `tokensFor`): `{filename}`, `{name}`, `{ext}`, `{fandom}`, `{artist}`,
`{title}`, `{tag}` (first tag), `{tags}` (all joined with `-`), `{rating}`, `{contentRating}`,
`{year}`, `{month}`, `{day}`, `{date}`, `{type}` (`Images`/`Videos`), plus `{id}` for the
**rename-file** endpoint only. Each substituted value is sanitized with `safeSegment`.

---

## 2. Feature / UI surface checklist (HISTORICAL — browser UI, removed 2026-12-14)

> **Historical.** This was the feature checklist for the removed browser dashboard and its
> original native-port target. The current native window's feature set is summarized in
> [desktop-app.md](desktop-app.md). Notes labeled "Native window" below were port notes;
> they have been updated where a feature has since landed — notably autocomplete and tag
> suggestions in editors, which now exist (`src/desktop_suggest.rs`, `src/desktop_ui.rs`).

### 2.1 Shell & views
- [ ] Sidebar nav with counts: **All media**, **Favorites**, **Images**, **Videos**, **Wiki** (counts derived from stats / wiki length).
- [ ] Sidebar filter sections: **Collections** (＋ new), **Series / Copyright**, **Characters**, **Artists**, **General Tags** (⚙ manage categories). Each entry shows a colored dot, a 📖 wiki button (except collections), and a count; only the first 25 are rendered.
- [ ] Sidebar footer: **⧉ Duplicates**, **⚙ Settings**, and archive-folder line.
- [ ] Top bar: search box (with clear × and autocomplete dropdown), **📁 Folder**, **🔗 Link**, **⬇ URL**, **＋ Add media**.
- [ ] Toolbar: page title, result count, **? syntax**, star filter (Any/★+…★★★★★), content-rating filter (Any/Safe/Suggestive/Explicit), sort (newest, oldest, title A-Z, rating, series, largest file), grid/list toggle (persisted in `localStorage aa-layout`), **☑ Select** with running selection count.
- [ ] Active-filter chips (removable individually: collection, fandom, character, artist, tag, contentRating, minRating, search).
- [ ] Bulk action bar (visible only in select mode with at least 1 selected), grid/list content area, modal dialogs, toast notifications.
- [ ] Mobile menu toggle (☰) — low priority for a desktop port.

### 2.2 Search syntax and filters
- [ ] Free text matches a case-insensitive concatenation of title, fandom, artist, note, filename, sourceUrl, sourceHandle, sourceText and tags.
- [ ] Quoted phrases `"blue dress"`; `-term` negation on any token.
- [ ] Operators (aliases in parentheses): `artist:` (`artisttag:`), `series:` (`copyright:`, `fandom:`, `copy:`), `char:` (`character:`), `tag:` (`general:`, `tags:`), `rating:s|q|e` (`contentrating:` also accepts full names), `fav:yes` (`favorite:`, also `true`/`1`), `collection:<id-or-name>` (`pool:`), `source:` (`src:`, `handle:` — substring of URL/handle/author), `type:image|video` (also MIME substring), `after:` (`since:`), `before:` (`until:`), `size:` (`filesize:`, `bytes:`).
- [ ] Dates: `YYYY-MM-DD`, `YYYY/MM/DD`, `YYYYMMDD`; `after`/`before` compare against the first 10 chars of `addedAt`.
- [ ] Sizes: `>5mb`, `>=2mb`, `<1gb`, `<=500kb`, `=1024`, bare number = `>=`; units kb/mb/gb/tb are 1024-based; no suffix = bytes.
- [ ] `char:`/`series:`/`artist:` respect tag categories from wiki entries and `config.tagCategories`; aliases resolve to the canonical name.
- [ ] Query params used by the frontend: `q`, `tag`, `fandom`, `artist`, `character`, `collection`, `fav=1`, `minRating`, `kind=image|video`, `contentRating`, `sort`.
- [ ] Sidebar filters are mutually exclusive with each other (clicking one clears the others); collection toggles off when re-clicked; chips clear one filter.
- [ ] Search debounce 250 ms; typeahead for the search box and all tag/series/artist fields, with category label, count and alias; up/down/Enter/Tab/Esc navigation; picking a suggestion inserts `character:`, `series:`, `artist:` prefixes as appropriate. Search-box autocomplete rewrites the token to a canonical `key:value` (quoted if spaces).
  - **Native status (2026-12-14):** the browser typeahead described here is gone with the
    browser UI, but autocomplete **exists** in the native window: search-box suggestions
    (`desktop_suggest::suggest_search`) and tag/series/artist editor suggestions
    (`desktop_suggest::suggest`), with category colors and counts (`src/desktop_ui.rs`).
    Keyboard details (Enter/Tab/Esc navigation) are Unverified natively.

### 2.3 Item detail modal
- [ ] Full-size `<img>` or `<video controls>` from `/media/<path>`; Previous/Next buttons that walk the **currently filtered** result list.
- [ ] Editable fields: **Title**, **Series/copyright** (datalist), **Artist** (datalist + 📖 wiki button), **Tags** (comma separated, autocomplete, clickable colored chips that search `tag:"…"`), **Content rating** (3 buttons), **Rating** (5 stars), **Favorite** checkbox, **Notes**, **Collection** checkboxes.
- [ ] "SUGGESTED BY WIKI RULES" chips from `implications` of the item's artist/fandom/tags; clicking a chip PATCHes the tag list immediately (never auto-applied).
- [ ] Read-only sections: **SOURCE** (link, handle, author), **FILE INFO** (filename, size, WxH, added date), **LOCATION ON DISK** (`archiveRoot\path\with\backslash`).
- [ ] Actions: **Save changes** (PATCH; may move the file if the folder template changes -> toast "Saved — file moved to its new folder"), **Delete entry** + **Delete file too** checkbox (DELETE), **📂 Show in folder** (`POST /api/reveal` -> Explorer), **🔎 Find source** (only for images).
- [ ] Keyboard: left/right arrows previous/next, `F` favorite, `E` reveal, `Del` delete, `Esc` close.

### 2.4 Import flows
- [ ] **Add media**: drag & drop or file picker (multi), metadata fields (series, artist, tags, content rating), one `POST /api/import` per file with raw bytes, progress bar, duplicate count toast. Max upload 200 MB.
- [ ] **Folder**: browse dialog (drive list when path blank, parent/dirs/media files), path field, "Include subfolders" (default on), "Move files instead of copying" (default off), series/artist overrides, tags. Subfolder names infer `fandom` (first segment) and `artist` (second). Exact duplicates and previously imported `sourcePath`s are skipped.
- [ ] **Link (X/Twitter or direct image)**: paste URL -> **Fetch** -> preview with platform badge, handle, author, post text, source link and checkable full-resolution media thumbnails -> metadata fields (artist prefilled with `@handle`, title prefilled from post text) -> **Import**. Resolver: FxTwitter API with meta-tag fallback; direct `pbs.twimg.com` URLs supported. Requires internet; Link, URL import and SauceNAO are the only features that leave the PC.
- [ ] **URL (gallery-dl / yt-dlp)**: dialog detects both tools on PATH and shows versions; pick tool and URL; download runs in a temp dir, sidecar JSON metadata is merged, files ingested normally; warning if tool exited non-zero.
- [ ] All imports auto-create wiki stubs, generate thumbnails and phashes in the background, and save data.

### 2.5 Wiki
- [ ] Wiki view with local search over name/aliases/notes; pages grouped by type (artist, copyright, character, general), sorted by count; cards show count, alias count, "stub" marker.
- [ ] Create page; edit canonical name, type, aliases, implications, links (`URL | label`, one per line), notes; delete page (artwork stays).
- [ ] Gallery of related items (first 24 thumbnails), open item, "View all artwork" applies a search token built from type/name.
- [ ] Open from sidebar 📖 buttons, from detail-panel Artist 📖, or from wiki index; alias search works; rename cascades through all items.

### 2.6 Collections & tags
- [ ] Collections manager: create (name), inline rename, delete; collection filter in sidebar; checkboxes in detail panel; bulk add.
- [ ] Tag category manager: per-tag category dropdown (artist/copyright/character/general), Save -> `PUT /api/tags/category`, which also updates a matching wiki entry's type.

### 2.7 Duplicates
- [ ] Report with two sections: **Identical files** (SHA-256) and **Near duplicates** (dHash <=8 bits Hamming, union-find groups).
- [ ] Each group shows a "keep · reason" marker (`largest file`, `highest resolution`, `oldest copy`, `only copy`) — suggestion only, no delete action in the UI.
- [ ] "Fingerprint missing images" button (shown only when `missing > 0`) -> `POST /api/duplicates/scan`; reports scanned count.

### 2.8 Settings
- [ ] Archive folder (text + browse), folder layout + token help, default series, default artist, default content rating, duplicate handling (skip / keep both), storage backend (JSON / SQLite, SQLite disabled when unavailable), SauceNAO API key. **Source folders (one per line) were browser-only** (the browser Settings modal was removed): the native Settings window deliberately excludes `sourceFolders` (and `tagCategories`) and round-trips them unchanged (`src/desktop_settings.rs:36-43,101-102`).
- [ ] Buttons: Tag categories, Collections, Reorganize files (confirm), Download backup, Export JSON, Export CSV, Import metadata (file picker + confirm).
- [ ] Backup-count line from `GET /api/backups`.
- [ ] **Save settings** sends all fields at once; reorganize is a separate explicit action.

### 2.9 Bulk operations (select mode)
- [ ] Add Tags / Remove Tags (comma list), content-rating Apply, collection Add, Favorite, Rename (template modal with Preview/dry-run then Apply), Delete (confirm; files kept), Clear.
- [ ] The old server bulk action `setRating` (star rating) was not exposed in the browser UI;
      the native window has the equivalent (`BulkAction::SetRating` in `src/desktop_bulk.rs`).

### 2.10 Reverse image search

Browser UI (removed 2026-12-14 — historical):
- [ ] Privacy confirmation modal listing filename/size and optional "Search by original link instead (no upload)".
- [ ] Results modal: similarity %, title, artist, source, index name, thumbnail, "Open source" link, matches-found count and remaining-search count.

Native window (current): **Find source** opens a "Send to SauceNAO?" confirmation listing the
filename and the third-party service before anything is uploaded
(`sauce_confirm_window` in `src/desktop_ui.rs`). The "search by original link instead"
choice existed only in the removed browser UI; it is not available natively (Unverified
whether it will be reimplemented).

### 2.11 Keyboard shortcuts

Browser UI (removed 2026-12-14 — historical; global, ignored while typing or with modifiers):
- [ ] `/` focus+select search box; `Esc` close any dialog (also closes autocomplete); in detail view left/right navigate, `F` toggle favorite, `E` show in folder, `Delete` delete.
- [ ] In suggestion lists: up/down, `Enter`/`Tab` pick, `Esc` close.

Native window (verified 2026-12-14):
- [ ] `/` (when not typing) or Ctrl/Cmd+F focuses the search box.
- [ ] `Esc` clears all active filters — it does **not** close a dialog.
- [ ] J/K or the arrow keys move the grid selection. The detail-view `F`/`E`/`Delete` keys
      existed only in the removed browser UI; they are not available natively.

### 2.12 Backend-only features (historical)
- The Danbooru-compatible read-only API of section 3.8 was **removed with server mode on
  2026-12-14**. It is not an open item and there is no port for a native client to call.
- `setRating` is a bulk action that the browser UI never exposed; the native window has an
  equivalent in `src/desktop_bulk.rs` (`BulkAction::SetRating`). The old `PUT`/`POST
  /api/items/<id>` endpoints are removed.

---

## 3. HTTP endpoint catalog (HISTORICAL — removed with server mode on 2026-12-14)

> **Historical.** Every endpoint below belonged to the removed axum/browser build. The
> native-only app opens no port, so these routes no longer exist — do not implement against
> them. They are kept only as a reference for reading older data, code comments and exports.

Conventions (historical): all `/api/*` JSON responses use `Cache-Control: no-store`; errors are JSON
`{ "error": "message" }` with status 400/404/409/413/500/502. `public/app.js` wraps `fetch` in
`api(url, options)`: it parses JSON, and throws on `!res.ok` using `error`. The one exception is
`POST /api/import`, which is called with raw `fetch` and a binary body.

### 3.1 State & statistics

| Method | Path | Query / body | Response |
|---|---|---|---|
| GET | `/api/state` | Same params as 2.2 (`q`, `tag`, `fandom`, `artist`, `character`, `collection`, `fav`, `minRating`, `kind`, `contentRating`, `sort`). | `{ config, items: Item[], stats: Stats, collections: Collection[], wiki: (WikiEntry & {total})[], sqliteAvailable: boolean }` |

`Stats` (from `statsFrom()`): `{ total, favorites, videos, contentRatings: {safe,suggestive,explicit}, fandoms: [{name,total}], artists: [{name,total}], tags: [{name,total,category}], artistTags, copyrightTags, characterTags, generalTags (same shape as tags), collections: [(Collection & {total})] }`.
`items` is already filtered and sorted by the server; `wiki` entries carry computed `total`.

### 3.2 Media serving (no JSON)

| Method | Path | Response |
|---|---|---|
| GET/HEAD | `/thumb/<itemId>` | `image/jpeg` from `data/thumbs/<id>.jpg`, or JSON 404 `{error:'No thumbnail'}` / `{error:'Not found'}`. Generates on first request if supported. |
| GET/HEAD | `/media/<encoded stored path>` | Raw bytes from the archive root with `Accept-Ranges: bytes` and 206 range support; 403 if path escapes root, 404 if missing. |
| GET/HEAD | `/`, `/app.js`, `/styles.css` | Static files from `public/`. |

`app.js` builds media URLs as `'/media/' + storedPath.split('/').map(encodeURIComponent).join('/')`.

### 3.3 Import

| Method | Path | Request | Response |
|---|---|---|---|
| POST | `/api/import` | Query params `filename` (required), `title`, `fandom`, `artist`, `tags` (comma string), `rating`, `favorite=1`, `note`, `contentRating`. Body = **raw file bytes**. | `{ok:true, duplicate:false, item: Item}` or `{ok:true, duplicate:true, filename}`; 400 on empty file, 413 if >200 MB. |
| POST | `/api/import-folder` | JSON `{ path, recursive?:boolean(true), move?:boolean(false), fandom?, artist?, tags?:string[] }` | `{ok, imported, skipped, duplicates, errors:[{file,error}]}`; 400 if folder missing. |
| GET | `/api/downloader` | — | `{ok:true, galleryDl:{found, version?}, ytDlp:{found, version?}}` |
| POST | `/api/import-url` | JSON `{ url, tool: "gallery-dl" or "yt-dlp" }` | `{ok, imported, duplicates, errors:[{file,error}], tool, warning?}`; 400 invalid URL/tool/not found, 409 busy, 502 tool failed. |
| POST | `/api/link/preview` | JSON `{ url }` | `{ok, platform:"twitter"/"image"/"web", sourceUrl, handle, authorName, text, postedAt, images:[{url, kind:"image"/"video", thumb?, width?, height?, alt?}], resolver:"fxtwitter"/"page"/"direct"}` |
| POST | `/api/link/import` | JSON `{ url, images?: string[] (selected image URLs), title?, fandom?, artist?, tags?: string[] or string, rating?, favorite?, note?, contentRating? }` | `{ok, imported, duplicates, errors:[{url,error}], items: Item[], sourceUrl, handle}`; 400 if no images. |
| GET | `/api/browse` | Query `path` (blank -> drive letters) | `{ current, parent: string or null, dirs:[{name,path}], files:[{name,path}] }` |

### 3.4 Items

| Method | Path | Request | Response |
|---|---|---|---|
| PATCH or PUT | `/api/items/<id>` | Partial item metadata: `title`, `fandom`, `artist`, `tags`, `rating`, `favorite`, `note`, `date`, `contentRating` (all passed through `normalizeMeta`). | `{ok, item: Item, moved: boolean}` — `moved` true if the file had to be relocated to match `organizeTemplate`. 404 if item missing. |
| DELETE | `/api/items/<id>` | JSON `{ deleteFile?:boolean }` (default `false`). Deletes thumbnail too. | `{ok:true}` |
| POST | `/api/favorite` | JSON `{ id, value?:boolean }` (omit `value` -> toggle). | `{ok, item: Item}` |
| POST | `/api/reorganize` | — | `{ok, moved:number, errors:[{id,error}]}` — moves every item whose stored path differs from the current template. |
| POST | `/api/rename` | JSON `{ ids: string[], template, dryRun?:boolean }` (max 5,000 ids). | `{ok, dryRun, renamed, unchanged, failed, plans:[{id, from, to, full?, error?}]}`. Clashes get `-1`, `-2` suffixes. |
| POST | `/api/reveal` | JSON `{ id }` | `{ok}` — launches `explorer /select,"<abs path>"`; 404 if file missing. |

### 3.5 Tags, wiki & collections

| Method | Path | Request | Response |
|---|---|---|---|
| PUT | `/api/tags/category` | JSON `{ tag, category: "artist"/"copyright"/"character"/"general" }` | `{ok, category}`; also updates wiki type. |
| GET | `/api/wiki` | — | `{ wiki: (WikiEntry & {total})[] }` |
| POST | `/api/wiki` | JSON `{ name, type?, aliases?:string[] or string, links?: array or "url|label\n…", implications?: string[] or string, notes? }` | `{ok, entry: WikiEntry & {total}}`; 409 if name/alias already exists. |
| GET | `/api/wiki/<id>` | — | `{ entry: WikiEntry & {total}, items: Item[] }` (related items by name/aliases). |
| PUT | `/api/wiki/<id>` | Same fields as POST; rename cascades through items/tags. | `{ok, entry: WikiEntry & {total}}`; 409 on name collision. |
| DELETE | `/api/wiki/<id>` | — | `{ok}` (media untouched). |
| POST | `/api/collections` | JSON `{ name, description? }` | `{ok, collection: Collection}` |
| PATCH | `/api/collections/<id>` | JSON `{ name?, description? }` | `{ok, collection}` |
| DELETE | `/api/collections/<id>` | — | `{ok}`; strips id from all items. |
| POST | `/api/collection-items` | JSON `{ itemId, collectionId, add?:boolean }` (`add:false` removes). | `{ok, collectionIds: string[]}` |
| POST | `/api/bulk` | JSON `{ ids: string[], action, value? }` where action is `addTags`, `removeTags`, `setContentRating`, `setFavorite`, `setRating` (UI does not expose), `addToCollection`; `value` is a comma string / rating name / boolean / 0-5 / collection id. | `{ok, changed:number}` |

### 3.6 Duplicates

| Method | Path | Request | Response |
|---|---|---|---|
| GET | `/api/duplicates` | — | `{ exact: Group[], near: Group[], missing: number }`, where `Group = { items: BriefItem[], keepId, keepReason }` and `BriefItem = { id, filename, path, title, kind, size, width, height, addedAt }`. |
| POST | `/api/duplicates/scan` | — | `{ok, scanned, failed, missing}`; 409 if already running. |

### 3.7 Settings, backup & metadata

| Method | Path | Request | Response |
|---|---|---|---|
| PUT | `/api/config` | Partial config JSON (see 1.5). | `{ok, config}`; switching backend copies all data; 400 if SQLite unavailable. |
| GET | `/api/backup` | — | Attachment `archive-backup-<stamp>.json`, body `{items, collections, wiki}` (from memory). |
| GET | `/api/backups` | — | `{ backups:[{ name, size, createdAt: ISO or null }] }` (newest first). |
| GET | `/api/backups/<name>` | Name must match `archive-YYYYMMDD-HHMMSS.json`. | Attachment file; 400 invalid name, 404 missing. |
| GET | `/api/export` | Query `format=json` (default) or `csv`. | JSON attachment `{app:"mobilis", version:1, exportedAt, items, collections, wiki}` or CSV with columns `id,filename,path,title,fandom,artist,tags,rating,favorite,contentRating,date,addedAt,size,width,height,mime,kind,sourceUrl,sourceHandle,sourceAuthor,sourceText,note,collectionIds`. |
| POST | `/api/import-metadata` | JSON export file (up to 64 MB): `{items?, collections?, wiki?}` or a bare items array. Merges by id/path; adopts files that exist on disk. | `{ok, itemsAdded, itemsUpdated, itemsSkipped, collectionsAdded, collectionsUpdated, wikiAdded, wikiUpdated}`. |
| POST | `/api/find-source` | JSON `{ id, useUrl?:boolean }` | `{ok, resultsFound, shortRemaining, longRemaining, results:[{similarity, thumbnail, index, title, artist, source, character, extUrl}]}`; 400 for videos, 502 upstream message. Uploads the image to saucenao.com unless `useUrl` with a stored `sourceUrl`. |

### 3.8 Danbooru-compatible read-only API (HISTORICAL — removed 2026-12-14; not an open item)

| Method | Path | Query | Response |
|---|---|---|---|
| GET | `/danbooru/v1/posts.json` | `tags` (same search syntax, mapped to `q`), `limit` (default 20, max 100), `page` (1-based). | `Post[]` newest first; 400 on invalid limit/page. |
| GET | `/danbooru/v1/posts/<numericId>.json` | — | One `Post`; 400 non-numeric, 404 unknown. Other methods -> 405. |

`Post = { id, tags (space-separated, artist -> copyright -> character -> general, spaces -> underscores), created_at (= addedAt), rating: "s"/"q"/"e", score: 0, source (= sourceUrl), is_favorited, status: "active", change_seq: 0, file_url: "/media/<encoded path>", file: {url,width,height,ext,size} }`.
`id` is the first 48 bits of SHA-256 of the item UUID (stable numeric stand-in).

### 3.9 SauceNAO / downloader notes

* `POST /api/find-source` posts multipart `file` or `url`, `output_type=2`, `numres=6`, optional `api_key` to `https://saucenao.com/search.php` with a 30-second timeout.
* X resolution uses `https://api.fxtwitter.com/<handle>/status/<id>`, falling back to HTML meta tags; both need internet. Private/local URLs are rejected by `assertPublicUrl` (no localhost, 127/10/192.168/169.254/172.16-31, `.local`, `.localhost`).

---

## 4. Path, cache & data gotchas for the native client

1. **Archive root.** An absolute `config.archiveRoot` is used as-is; a relative one is resolved
   against the app root discovered by `paths::root()` (walking up from the exe). In the
   2026-12-13 snapshot the configured value was `D:\Archive`, which existed and contained
   `Fate_Grand Order`, `Fate_Samurai Remnant`, `Unsorted`. The app creates the root at startup.
   Never store absolute paths in `item.path` — it is always root-relative with `/` separators.
   (Historically the resolver was `resolveArchiveRoot()` in `server.js`.)
2. **Path safety.** `fromStoredPath` converts `/` or `\` to the platform separator, resolves against root and throws if the result escapes root. `safeSegment` strips `<>:"/\|?*` and control chars, collapses whitespace, removes trailing dots, prefixes Windows device names (`con`, `nul`, `com1`, …) with `_`, and truncates to 90 chars. Collisions are avoided with `-1`, `-2` suffixes (`uniqueDestination`).
3. **Template vs. files.** Changing `organizeTemplate` only affects new imports; existing files
   move via the native **Reorganize** action (`desktop_files::reorganize`, confirmed with a
   dialog in `src/desktop_ui.rs`; historically `POST /api/reorganize`). Native detail-panel
   **Save** writes metadata only — it does not move media files (see
   [desktop-app.md](desktop-app.md) → *Save and Rescan*); the "Save moves the file" behavior was
   browser-only and is historical. A path-box in the detail panel displays
   `archiveRoot\path\with\backslash` for Windows users.
4. **Thumbnails.** `data/thumbs/<itemId>.jpg`, max 400 px on the longest side, JPEG quality 82.
   Image thumbnails are generated **natively on import** by `desktop_import.rs` calling
   `src/media.rs::write_image_thumb` with the `image` crate (CatmullRom resize composited onto
   white); the old `scripts/make-thumbs.ps1` (Windows GDI+) was removed in `7888d2e`. Formats
   supported: jpg/jpeg/png/gif/bmp/tif/tiff; **WebP/AVIF get no thumbnail**. Video stills need
   `ffmpeg` on PATH, extracted at ~1 s (fallback 0 s) by `src/desktop_video.rs`; otherwise a
   placeholder is shown. The native grid and preview only **decode cached JPEGs**. Deleting
   `data/thumbs` removes previews for existing items; a native bulk thumbnail-rebuild action
   was not found (Unverified). The HTTP `/thumb/<id>` fallback, "known bad" session list and
   "deleting `data/thumbs` forces a rebuild" behavior were browser/server-mode only.
5. **Perceptual hashes.** The dHash is computed **natively** in `src/media.rs::compute_phash` with the `image` crate: resize to 9x8 grayscale, compare each pixel with its right neighbour (8 rows x 8 comparisons = 64 gradient bits), and store the result directly in `item.phash` as 16 lowercase hex digits. The old `scripts/make-phash.ps1` and transient `data/phash/<itemId>.hash` files were removed in `7888d2e` — **there are no `.hash` files**; `data/phash/` is still created for legacy compatibility but is otherwise unused. The native window's **Fingerprint missing images** action (`media::compute_phash_for`) scans
images with a thumb-supported extension and no existing phash. Hamming distance <=8 = near
duplicate; union-find groups them. Byte-identical pairs are excluded from near groups.
6. **Exact duplicates.** `item.hash` is SHA-256 of file bytes; created at import when `duplicateHandling == "skip"`. It was **empty for every item in the 2026-12-13 snapshot of `data/archive.json`**, so exact-duplicate detection was inert for that archive even though phash works. A corrupt state file is now moved aside as `<name>.corrupt-<stamp>` on load rather than silently overwritten (`src/store.rs:86-118`).
7. **Backups.** On every save (native Save calls `store::rotate_backup`; historically
   `saveData()` in the server) a snapshot of the **pre-save in-memory** `{items, collections,
   wiki}` is written to `data/backups/archive-YYYYMMDD-HHMMSS.json`; at most one per hour
   (based on filename stamp, not mtime), newest 20 kept. Backups stay JSON even when the live
   backend is SQLite. In the 2026-12-13 snapshot there were six backups, one of which had
   `wiki: []` — restoring blindly would lose wiki data.
8. **Other data directories.** In the 2026-12-13 snapshot `data/wiki-images/` was empty and unreachable from the API (dead helper code). `data/downloads/` holds temporary work dirs/logs for URL import. `data/archive.db` was present (28 KB) but unused while `backend: "json"`. `data/phash/` is still created but unused (hashes live in `item.phash`). `config.json` is at the app root and gitignored together with `data/` and `archive/`.
9. **Dates.** `addedAt` is always an ISO UTC timestamp (historically from
   `new Date().toISOString()`; generated in Rust now). `date` is the source/post date and may
   be `""`; `normalizeDate` accepts ISO strings, epoch seconds/ms, `YYYYMMDD`, and Twitter's
   `Thu Jul 27 11:20:43 +0000 2023` format. Sorting and date search use `addedAt`, not `date`.
10. **Tag identity is loose.** `wikiKey` lowercases, strips one leading `@` and converts whitespace to `_`. Search and alias resolution use that key; therefore series names differing only by `_` vs `/` (e.g. `Fate/Samurai Remnant` vs `Fate_Samurai Remnant`) are **not** considered equal. Tag category comes from `config.tagCategories[tag]`, then the wiki entry type, then membership in known artists/fandoms, else `general`.
11. **Wiki images are unavailable.** The wiki record's `image`/`imageSource`/`avatarUrl` fields exist and appear in API objects, but no endpoint can set them; all 21 entries had empty values in the 2026-12-13 snapshot. Do not promise avatar/artwork editing in the port unless you implement it natively.
12. **SQLite portability.** If you choose to read `data/archive.db` directly, its schema is
    `items`/`collections`/`wiki` (`id TEXT PRIMARY KEY, data TEXT NOT NULL`) with whole JSON
    records in `data`; no migrations needed. Switching backend historically copied current data
    across (Unverified for the native Settings path), and automatic backups remain JSON.
13. **Historical — server mode (removed 2026-12-14).** `start.bat` used to run
    `mobilis.exe --server` minimized as an HTTP server on 8787 (`PORT` override, `127.0.0.1`
    bind by default, `MOBILIS_HOST` override); the axum routes lived in `src/serve.rs` /
    `src/router.rs` / `src/routes_misc.rs`. The `.bat` launchers, `public/` and that server path
    were removed with the native-only decision; the native window opens no port. The data model
    is shared, so preserve `config.json`, `data/archive.json`, `data/thumbs`, `data/phash`
    (legacy directory; hashes live in `item.phash`) and `data/backups` regardless. App-root
    resolution walks up from the exe to the nearest ancestor with `config.json` (the old
    `public/index.html` fallback is historical; `src/paths.rs`). See
    [rust-backend-api.md](rust-backend-api.md) §9 for the historical server configuration.
