# MOBILIS desktop app

MOBILIS is a native-only, all-Rust application. `mobilis.exe` is the whole app:
double-click it, and one egui/eframe window opens. Browsing, search, import,
editing and settings all happen in that window. There are no modes and no
command-line flags.

For solutions to common problems, see [Troubleshooting](troubleshooting.md).

## Launching

- Double-click **`mobilis.exe`**. Release builds use the Windows windowed
  subsystem, so no console window appears.
- After `cargo build --release` the executable is at
  `target\release\mobilis.exe`. Keeping it beside `config.json` and `data/` is
  the simplest layout.
- On startup the app creates `data/`, `data/wiki-images`, `data/thumbs` and
  `data/phash`, reads (or creates) `config.json`, loads the configured archive
  (`data/archive.json` or `data/archive.db`), and shows `Loaded N items` in the
  status line. It then opens a resizable window titled **MOBILIS**.

### Where paths come from

Paths resolve from an **app root** discovered by walking up from the executable
to the nearest folder that looks like an install (it contains `config.json`);
if no ancestor matches, the executable's own folder is used. A freshly built
binary in `target\release\` therefore still resolves to the project root rather
than an empty archive.

## Look and feel

The window uses the dark abyss palette with a teal accent; those values are set
in `src/desktop_ui.rs`. Inter is the UI face and Fraunces the display face for
headings; both are embedded in the binary, and the app icon from
`assets/branding/icon/` is embedded in the exe. How they render in the running
window is still Unverified (the window has not been visually checked since the
theme pass). Settings also offers a Pearl light theme next to the default
Abyss dark one; the choice is stored in `config.json` and applies when settings
are saved. The identity itself is documented in
[BRAND.md](../assets/branding/BRAND.md).

## The window

| Region | Contents |
|---|---|
| Left sidebar | Brand block (**✦ MOBILIS**, "tag-first, local-only"); nav rows **All media / Favorites / Images / Videos / Wiki** with live counts; filter lists for **Collections**, **Series / Copyright**, **Characters**, **Artists** and **General tags** with occurrence counts; footer buttons **Duplicates**, **Files**, **Settings** and the resolved archive folder. In the Wiki view the sidebar shows the wiki index (name, type, aliases, notes) and the selected entry's details/image instead. |
| Top bar | Search box (hint `char:sailor_moon artist:yume -rating:e "blue dress"`), a clear **×**, **+ Add media**, **Link**, **URL**, **⟳ Rescan** and the keyboard-shortcut hint. A second line shows the page title (`All media`, `Favorites`, `Images`, `Videos`, `Wiki · name`, or a collection name), `N items`, the star filter, content-rating filter, sort combo and the grid/list toggle. |
| Active filters | Removable chips for every sidebar/quick filter (series, artist, collection, wiki, tag, favorite, rating, content, type, stars). |
| Center | Scrollable card grid (thumbnail, favorite/video/rating badges, title, artist • series, up to three mini tags, stars, quick-favorite) or a compact list view. Empty results show a centered empty state. |
| Right details panel | Selected item's full-size image preview (videos show a still frame), title and file line; content-rating pills; clickable 5-star rating + numeric field; Favorite checkbox; Title/Artist/Fandom fields; comma-separated tag editor with live colored category chips; Note; Source URL/Handle/Author/Text/Path; the stored file path; the item id; **Show in folder**, **Open** (default app) and a primary **Save** button. The **×** in the header closes the panel. |

## Search

The search box and toolbar filters feed the search code that builds the result
list. Results are cached: they are recomputed only when the query/filter inputs
or the archive revision change, not on every frame.

| Control | Behavior |
|---|---|
| Search box | Free text and `key:value` tokens; tokens are ANDed together |
| Series facet | Matches the item's fandom (wiki aliases expand) |
| Artist facet | Matches the item's artist (wiki aliases expand) |
| Collection | Items belonging to the chosen collection |
| Character / general tag | Tag-category / any-tag match via tokens in the search box |
| Favorites / Images / Videos | Quick views expressed as `fav:yes`, `type:image`, `type:video` |
| Content rating | Exact content-rating match |
| Star filter | Minimum star rating |
| Sort combo | Sorts the results (see below) |

### `q` token syntax

- Whitespace-separated; a leading `-` negates a token; keys and values are
  lowercased. `key:value` is recognized only when the colon is not at position
  0; otherwise the token is free text.
- **Bare words** are case-insensitive substrings over title, fandom, artist,
  note, filename, `sourceUrl`, `sourceHandle`, `sourceText` and all tags.
- Keys and aliases: `artist` / `artisttag`; `series` / `copyright` / `fandom` /
  `copy`; `char` / `character` (tag-category based); `tag` / `general` / `tags`;
  `rating` / `contentrating` with `s|safe`, `q|suggestive`, `e|explicit`;
  `fav` / `favorite` with `yes|true|1` (any other value asserts *not* favorite, so
  `-fav:no` means "favorites"); `collection` / `pool` (collection id
  or lowercased name); `source` / `src` / `handle` (substring of URL/handle/
  author); `type` (exact kind or substring of the MIME type); `after` / `since`
  and `before` / `until` (dates `YYYY-MM-DD`, `YYYY/MM/DD`, `YYYY.MM.DD`,
  `YYYYMMDD`, compared with the first 10 characters of `addedAt`); `size` /
  `filesize` / `bytes` with optional `>=`, `<=`, `=`, `>`, `<` (default `>=`)
  and 1024-based `kb|mb|gb|tb` suffixes.
- Values matching a wiki entry name or alias expand to that entry's name plus
  its aliases. Tag categories come from the configured tag categories, wiki
  entries, and the artist/series context built from the archive.

### Sort modes

| Label | Behavior |
|---|---|
| Newest | `addedAt`, descending (the default) |
| Oldest | `addedAt`, ascending |
| Title | Title (or filename fallback), locale-style comparison |
| Rating | Star rating, descending (missing ratings count as 0) |
| Fandom | Fandom, then `addedAt` |
| Size | File size, descending |

Sorting is stable.

## Save and Rescan

**Save** applies the comma-separated tag editor to the selected item (split on
`,`, trim, drop empties), then writes the whole archive:

1. A rolling JSON snapshot is written to
   `data/backups/archive-YYYYMMDD-HHMMSS.json`. The app writes at most **one per hour**
   and keeps the **newest 20**. A backup failure never blocks a save.
   This happens with either storage backend.
2. With the SQLite backend the whole archive is written in one transaction.
   With the JSON backend `data/archive.json` is written to a temporary file
   and atomically renamed into place.

Settings are saved separately with **Save settings** in the Settings window.
The status line shows `Saved N items` or `Could not save archive: …`. Save only
writes metadata. It never moves, deletes or rewrites media files.

**Rescan** reloads the config and archive, prunes cached textures for ids that
are gone, clears the selection if it disappeared, and reports
`Rescanned: N items`. **Anything edited in the details panel but not Saved is
discarded.** Textures for items that remain are reused, so a thumbnail replaced
on disk is not decoded again until the window restarts.

## Thumbnails

The app generates **image thumbnails on import**, writing a JPEG to
`data/thumbs/<item id>.jpg`, so newly added images appear in the grid right
away. Video items use a still frame; when one is not cached, the app extracts a
frame with ffmpeg on demand (Unverified: confirm this path after the current
refactor). Cached JPEGs are decoded into GPU textures once per id and reused.
A missing or undecodable file shows a **No thumbnail** placeholder with the
short id.

If you delete `data/thumbs`, the cached thumbnails are gone. Rescan does **not**
rebuild them for items already in the archive. Thumbnails return only for newly
imported items. To restore an existing image's thumbnail, re-import the media
(duplicate handling may skip an exact re-import. This is unverified). For a
video, requesting its preview can extract a fresh frame (Unverified).

## Data safety

- The app is the only writer of the archive while it is open. Run one copy at a
  time: there is no cross-process lock, so two instances writing the same
  archive would be last-writer-wins.
- Bulk delete removes metadata records only; files on disk are always kept.
  Save and Rescan never touch media files.
- Unsaved detail edits are lost on Rescan or when the window closes. Press
  **Save** to keep them. Every Save first writes a rolling backup into
  `data/backups` (hourly gap, newest 20 kept).

## Other windows

- **Add media**. Drag files or folders in, or scan a folder. Set metadata
  defaults before files are copied into the archive; originals stay put.
  Image thumbnails are generated during import.
- **Link**. Paste a Twitter/X or other URL to fetch a preview, pick media
  and fill metadata before importing.
- **URL**. Download from a gallery or video URL with `gallery-dl` or `yt-dlp` if
  they are on `PATH`.
- **Files**. Reorganize and rename archived files in bulk.
- **Duplicates**. View exact and near-duplicate groups. Click a name to select the
  item.
- **Settings**. Set the archive root, path template, metadata defaults, duplicate
  handling, storage backend, SauceNAO key, and backup/export/import tools
  (rolling backup list with restore, Export JSON/CSV, Import metadata).
  Changing the storage backend migrates the whole archive on Save and requires
  a restart.

## Internal vocabulary

Project docs use these names for the app's concepts; the window itself uses
plain labels (Browse, Search, Details).

| Term | Means |
|---|---|
| chambers | Folders / the archive's folder tree |
| the log | Notes and wiki pages |
| specimens | Item records |
| surfacing | Search results |
| the manifest | The operator query bar (the Search box) |

## Performance

The hot paths are cached:

- **Results** are recomputed only when a fingerprint of the inputs (search
  text, facets, collection, wiki scope, quick filters, sort, archive revision)
  changes. Typing re-runs the search once per change; scrolling and hovering do
  not.
- **Facets** (series, artists, character/general tags, collections, wiki rows,
  tag categories and nav counts) are rebuilt only when the archive changes
  (load, Rescan, Save), not per frame.
- **Thumbnails and wiki images** are decoded once per id into GPU textures and
  reused; the caches are pruned on Rescan.

## Still to do

- [ ] **In-app video playback**. Videos currently show a still frame. Motion
      and audio play in the OS player via **Open**.
- [ ] **Suggestion and tag-editor UI polish**. Search and tag suggestions
      work, but their presentation and interaction could be improved
      (Unverified whether this is planned).
- [ ] **Perceptual hashes for newly imported items**. Imports currently keep
      no phash, so near-duplicate grouping may not cover them (Unverified
      after the current refactor).
