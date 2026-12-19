# MOBILIS

<div align="center">

![MOBILIS, a local art archive](assets/branding/banner.svg)

**A local art archive.** Your files stay. The catalog moves.

[![Windows](https://img.shields.io/badge/Windows-native-0078D6?style=flat-square)](https://github.com/redivonaut/MOBILIS)
[![License: MIT](https://img.shields.io/badge/license-MIT-0d7f76?style=flat-square)](LICENSE)
[![Offline-first](https://img.shields.io/badge/offline-first-4ecb8f?style=flat-square)](#how-it-works)
[![No account](https://img.shields.io/badge/no%20account-ffc857?style=flat-square)](#name)

</div>

A private, local, tag-first app for archiving fan art on your HDD. Inspired by
Danbooru's metadata model, but single-user, offline, and with real folder organization.

## Status

Native Windows application. A fresh checkout needs a local build to produce `mobilis.exe`.

<a name="run-it"></a>

## Getting started

MOBILIS is native-only: a single self-contained binary with no browser, no port
and no server. A fresh clone has **no** `mobilis.exe` at the app root. The root
exe is gitignored. Build it once:

```bat
cargo build --release
```

That produces `target\release\mobilis.exe`. Double-click it to open the native
egui window. You can also copy it next to `config.json` at the app root and
double-click that:

```bat
copy target\release\mobilis.exe .
```

If you would rather not build, prebuilt release artifacts (a per-user installer
and a portable ZIP) are published on GitHub Releases. The installer guide is in
[DOCUMENTATION/installer.md](DOCUMENTATION/installer.md).

The app finds `config.json`, `data/` and the default `archive/` root from the
executable's location (or the nearest parent folder containing `config.json`).
See [DOCUMENTATION/desktop-app.md](DOCUMENTATION/desktop-app.md) for what the
window contains and how its search and Save work.

No runtime installs, no account. Everything stays on your machine. Only the
optional **Link** import, the optional **URL** import (gallery-dl / yt-dlp), and
SauceNAO reverse-image search use the internet, and video thumbnails use
**ffmpeg** if you have it installed.

## Name

**MOBILIS** is Latin *mobilis* ("movable, flexible, changeable"), from the Nautilus
motto *Mobilis in Mobile* ("moving within the moving element", Captain Nemo's
*Twenty Thousand Leagues Under the Seas*): a catalog whose tags and folders can be
rearranged while the originals stay put. The companion idea is **"no one"**. Latin *nemo* and Greek **Outis** ("Nobody"),
Odysseus's name to Polyphemus, express the privacy rationale for a local app with no account, no cloud tenant and no identity
on a network. Hence the plain subtitle **"a local art archive"**: the name does not
say what the app does, so the subtitle does.

## How it works

- Media is stored on disk in a folder tree you control, by default:
  `archive/<series>/<artist>/<filename>`
- Metadata (tags, notes, ratings, collections, wiki pages, file locations) lives in
  `data/archive.json` or an optional SQLite database `data/archive.db`
  (Settings → Storage backend; bundled, no extra setup).
- Caches and safety data also live under `data/`: thumbnails (`data/thumbs`),
  duplicate fingerprints (`data/phash`) and automatic backups (`data/backups`).
- Settings live in `config.json`.
- Nothing is uploaded from your archive. The exceptions are the optional **Link**
  import (fetches a public post/image) and the optional SauceNAO reverse-image
  search. Both ask for confirmation before anything leaves your PC. The optional
  **URL** import (gallery-dl / yt-dlp) downloads media from a URL you provide.

## Adding media

All import paths live in the native window:

1. **Add media**. Drag and drop images/videos from your desktop, or pick files.
2. **Folder**. Scan a folder on this PC (including subfolders). Subfolder names are
   used to infer series and artist. Choose *Move* to clear the source files.
3. **Link**. Import from a Twitter/X post or a direct image URL (see below).
4. **URL**. Import from a URL using an external downloader (**gallery-dl** or
   **yt-dlp**, if installed). This downloads media from the internet.
5. Exact duplicates are detected by SHA-256 hash and skipped by default.

## Importing from a link

Use the **🔗 Link** button in the top bar:

1. Paste a post URL (e.g. `https://x.com/artist/status/123456789`, `twitter.com`,
   `fxtwitter.com`, `fixupx.com`, or a `pbs.twimg.com` image URL) and click **Fetch**.
2. The app shows every image/video in the post at full resolution, plus the detected
   handle. Uncheck anything you don't want.
3. Fill in series, character tags, rating, notes, etc. The artist field is prefilled
   with the handle, and the source link is kept automatically.
4. Click **Import**. Files are saved under the configured archive folder, laid out by
   the folder template (by default `<archive>/<series>/<artist>/<filename>`).

X/Twitter pages are JS-walled, so resolving a post uses the public FxTwitter API
(`api.fxtwitter.com`) to read the original `name=orig` media URL and author handle.
If that service is unreachable, the app falls back to reading the page's own meta tags.
This needs an internet connection; your archive, metadata and settings still stay
local, and nothing from your collection is uploaded. If you dislike third-party
resolvers, paste a direct `pbs.twimg.com/media/...` image URL instead.

Every imported item stores its **source link, handle, author name and post text**.
You can open the original from **Media details → Source**, and search with
`source:artistname` or `source:x.com`. All fields remain editable afterward.

## Tag-first organization

Tags are categorized like Danbooru:

| Category | Color | Typical use |
|---|---|---|
| Artist | pink | Artist name |
| Copyright / Series | purple | Fandom, series, game |
| Character | green | Character names |
| General | blue | Everything else |

Artist and series tags are detected automatically. Set character/general tags in
**Settings → Tag categories** (or in a wiki page). Click any colored tag to search it.

### Suggestions while tagging

You rarely need to type a name twice. Once a series, character, artist or general tag
is in the archive (or in a wiki page), it is suggested everywhere:

- **Tags** fields in *Add media*, *Link import*, *Media details* and *Bulk mode* show a
  typeahead list with the category and item count. Arrow keys + Enter or click to pick.
  Picking a character inserts `character:name`, a series inserts `series:name`, etc.
- **Series** and **Artist** fields offer the names already known to the archive.
- Wiki **aliases** are suggested too. For example, typing `usagi` can complete `sailor_moon` if
  you added `usagi` as an alias on that character's wiki page.
- The main search box autocompletes the same pool, including aliases.

### Wiki pages

The **📖 Wiki** section is a Danbooru-style tag encyclopedia. Each entry has a canonical
name, a type (artist, copyright (shown as Series in the UI), character or general),
other names/handles (aliases), profile or reference links, notes, and a gallery of
everything in the archive tagged with it. Aliases work as search terms: `char:usagi`
finds items tagged `sailor_moon` if `usagi` is listed as an alias.

Wiki pages are **created automatically** when you import an artist, series or tag from
link/source metadata. New entries start as stubs. Open one from the sidebar 📖 icon,
from **Media details → Artist**, or from the Wiki index, then fill in the details.
Renaming a wiki entry updates the matching artist/series/tags on every item.

### Search syntax

```
char:sailor_moon                 character tag
artist:yume                      artist name or artist tag
series:sailor_moon               series (also copyright:, copy:, fandom:)
tag:"blue dress"                 any tag, exact phrase
rating:s | rating:q | rating:e    safe / suggestive / explicit
fav:yes                          favorites
collection:<id>                  items in a collection
source:x.com                     source link, handle or author
type:image | type:video          media kind (also matches a MIME substring)
after:2024-01-31                 added on/after this date (also since:)
before:2024-12-31                added on/before this date (also until:)
size:>2mb                        file size (also filesize:, bytes:; ops > >= < <= =,
                                 units kb mb gb tb; the default operator is >=)
-word                            exclude
plain words                      title, notes, filename, tags
```

Combine freely: `series:sailor_moon char:sailor_moon -rating:e`. Autocomplete appears
as you type.

## Thumbnails & video previews

- Image thumbnails are generated automatically by the app right after import (or on
  first use) and cached in `data/thumbs`. Formats the app can't decode (e.g. WebP,
  AVIF) get no thumbnail. The grid then falls back to the original file.
- Videos get thumbnails too **when ffmpeg is on your PATH**. The app detects ffmpeg
  and extracts a frame right after import. Without ffmpeg, videos keep a placeholder
  icon in the grid; motion/audio playback opens in your OS player.
- Delete `data/thumbs` to force a full rebuild the next time media is imported.

## Duplicates

Open **⧉ Duplicates** in the sidebar to find:

- **Exact duplicates**. The app matches identical files by SHA-256 hash.
- **Near duplicates**. The app matches visually similar images, such as re-encodes,
  resizes and small crops, using a 64-bit perceptual dHash fingerprint.
  images within 8 bits of Hamming distance are grouped together.

**Fingerprint missing images** scans items that don't have a fingerprint yet. Import-time
duplicate handling (skip or keep both) is in Settings.

## Reverse image search (SauceNAO)

Open an item and click **🔎 Find source**. A privacy confirmation shows exactly what will
be sent, then the image (or its source URL, if you prefer) goes to saucenao.com and the
results show similarity, source site, title, artist and character with links back.

- Only images can be reverse-searched; nothing else from your archive is uploaded.
- Optional: add a free SauceNAO API key in **Settings**. Without one, requests are
  anonymous and rate-limited (and some anonymous accounts are rejected by SauceNAO).

## Storage, backups & exports

- **Automatic backups**. Every save writes a JSON snapshot to `data/backups`
  (at most one per hour, newest 20 kept). This works with either storage backend.
- **Settings → ⬇ Download backup** grabs the current archive immediately;
  **⬇ Export JSON / Export CSV** and **⬆ Import metadata** live there too.
- Switching storage backend (JSON ↔ SQLite) copies all current data across; automatic
  backups stay JSON either way.

## Extra features

- **Collections** (pools) with per-item membership
- **Content ratings** with filters, plus star ratings and favorites
- **Bulk mode**. Select many items to add/remove tags, set ratings, add to collections, delete entries
- **Reorganize**. After changing the folder template, move all files to the new layout
- **Show in folder**. Open the actual file in Windows Explorer
- Wiki pages for artists, series, characters and general tags, with aliases and galleries
- Grid and list views, sorting, search, keyboard-friendly autocomplete
- Cached thumbnails for images, and for videos when ffmpeg is available
- Exact + near-duplicate detection with dHash fingerprints
- SauceNAO reverse-image search ("Find source")
- Automatic rolling backups plus manual backup / JSON / CSV export

## Configuration

In **Settings** you can change:

- Archive folder (relative to the app, or an absolute path like `D:\Fanart`)
- Folder layout template. Available tokens include `{fandom}`, `{artist}`, `{title}`, `{tag}`,
  `{tags}`, `{name}`, `{ext}`, `{filename}`, `{year}`, `{month}`, `{day}`, `{date}`,
  `{type}`, `{contentRating}` (`{id}` is available for file renames only)
- Default series / artist / content rating
- Duplicate handling (skip or keep both)
- Storage backend. Choose a JSON file or the bundled SQLite database
- SauceNAO API key (optional, for "Find source")

## Data safety

- Importing from the file picker **copies** files. Folder import defaults to copy too.
- Deleting an entry keeps the file unless you check *Delete file too*.
- `data/archive.json` (or `data/archive.db` if you use SQLite) is the metadata database.
  Automatic rolling backups in `data/backups` protect it, and you can download a backup
  or export JSON/CSV manually from Settings.
- Changing the folder template does not move existing files until you click *Reorganize*.

## Design

The visual identity lives in `assets/branding/`;
[BRAND.md](assets/branding/BRAND.md) is the guide. The UI font is **Inter** and
the display font is **Fraunces**; both are under the SIL Open Font License, with
license text in [Inter-OFL.txt](assets/branding/fonts/Inter-OFL.txt) and
[Fraunces-OFL.txt](assets/branding/fonts/Fraunces-OFL.txt). The app icon is in
`assets/branding/icon/`.

## Documentation

- [Documentation](DOCUMENTATION/)
- [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md)
- [Changelog](CHANGELOG.md)

## License

MIT © 2026 redivonaut. See [LICENSE](LICENSE).

## Contributing

Build prerequisites, the module map and conventions are in
[CONTRIBUTING.md](CONTRIBUTING.md). Release history is in
[CHANGELOG.md](CHANGELOG.md), and common fixes are in
[DOCUMENTATION/troubleshooting.md](DOCUMENTATION/troubleshooting.md).
