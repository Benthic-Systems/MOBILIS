# MOBILIS: Differentiators & Feature Expansion

## Our Edge Against Competitors

These are the five features MOBILIS executes better than other archive applications. They are the reasons a single-user would choose this over any alternative.

### 1. Folder portability (files survive app removal)
- **How we do it**: Files live as `archive/<series>/<artist>/<filename>`. No central database. Removing the app leaves files intact; opening them in any image viewer works immediately.
- **Competitors lose on this**: other projects use SQLite/PostgreSQL databases. If the DB corrupts or the format changes, you're locked in. Users lose metadata or must migrate.
- **Our advantage**: The folder tree *is* the database. Zero migration risk. Works on any OS, any viewer, without the app.

### 2. Run by double-clicking
- **How we do it**: `mobilis.exe` is one self-contained Rust executable. Double-click it to open the native window. Server mode, the browser dashboard and the `.bat` launchers were removed on 2026-12-14. No installation, Python environment, Docker, database setup, account or internet connection is required.
- **Competitors lose on this**: Most require `pip install`, `docker compose up`, database setup scripts, Node version managers. First-run friction kills adoption.
- **Our advantage**: 1 file (`mobilis.exe`). Open the `.exe`, the app launches. Instant value.

### 3. Structured tag categories with colors
- **How we do it**: Pink = Artist, Purple = Copyright/Series, Green = Character, Blue = General. A color-coded table in the README and category colors in the native window make tags visually scannable. Users know at a glance what type of tag they're looking at.
- **Competitors lose on this**: Most have free-form tags. Some have tag descriptions, but none systematize tag *types* with assigned colors. browsing 500 tags is a blur; scanning pink/purple/green/blue is instant.
- **Our advantage**: Tag type is visually evident. New users learn the system in seconds. Power users get a mental model that scales.

### 4. Wiki/encyclopedia pages per tag type
- **How we do**: Auto-created per category with aliases, notes, and galleries of related items. A user can add "Series: MySeries" → the wiki page gathers every item tagged MySeries, with notes and related-item thumbnails.
- **Competitors lose on this**: other projects have tag descriptions but not wiki pages with galleries. Some have albums but not encyclopedia entries per tag type. Tag pages exist but not the structured wiki layout.
- **Our advantage**: Tag pages include notes, aliases and related items. They help users remember a series and find related content in one place.

### 5. X/Twitter link import workflow
- **How we do it**: Paste an X post URL → app fetches the images, auto-detects the artist handle from the post, stores the source link, and saves metadata. Fallback: if the API is unreachable, paste a direct `pbs.twimg.com/media/...` URL manually.
- **Competitors lose on this**: Most have "import from URL" but none specialize in X/Twitter resolution with artist-handle auto-detection. Some require manual entry of every field.
- **Our advantage**: One-paste workflow. The app does the heavy lifting (artist detection, source extraction) and degrades gracefully if the third-party API is down.

---

## Features to build next

These expansions leverage our differentiators and close the gaps users currently feel. Priority order reflects impact + effort.

### Delivered since this list was written

- **P0 Tag colors are available.** The native window renders
  artist/copyright/character/general tags in their category colors (the browser UI was removed
  on 2026-12-14).
- **P1 Folder template documented.** The default is
  `{fandom}/{artist}/{filename}` (`organizeTemplate` in `config.json`) and the README
  lists every token.
- **P2 Bulk reorganize.** The **Reorganize** action (`desktop_files::reorganize`, confirmed
  in the native Files window; historically `POST /api/reorganize` / `routes_misc::reorganize`
  in server mode) moves existing files to the current template.
- **P3 Search syntax reference.** The README has the full operator table.
- **P4 Native window features.** The desktop window now handles imports (add media /
  folder / link / URL), settings editing, bulk actions, SauceNAO "Find source",
  collection and wiki editing, and full-size image preview. See
  [What's in the window](desktop-app.md) in the desktop app guide.
- **Native autocomplete and tag suggestions.** The search box has autocomplete, and
  the tag/series/artist editors suggest existing tags with category colors and counts
  (`src/desktop_suggest.rs`, `src/desktop_ui.rs`). These replace the browser typeahead
  and are **no longer open items**.

### Still open

- [ ] **In-app video playback.** Video items still show a still frame (ffmpeg) or a
      placeholder; motion/audio playback opens in the OS player. See
      `src/desktop_video.rs`.
- [ ] **UI polish.** Refine the native window. Note that autocomplete
      and tag suggestions in editors are already implemented (see *Delivered* above),
      so they are not part of what remains.

The Danbooru-compatible HTTP API is **removed, not open**: server mode and the browser
dashboard were removed on 2026-12-14, so there is no port for it to serve.

See [Feature parity](desktop-app.md) in the desktop app guide.

---

## Priorities

MOBILIS wins the "single-user, offline, folder-based booru-style archive" niche not by having every feature under the sun, but by executing five things better than anything else:

1. Keep files usable after removing the app.
2. Start the app by double-clicking the executable.
3. Use distinct colors for tag categories.
4. Provide reference pages for tags.
5. Import X/Twitter links and detect the artist automatically.

For this single-user archive, focus on documenting and refining these five features. Automatic tagging models, sharing collections of over 100,000 items and PostgreSQL backends are outside these priorities.

The remaining work should make these features easy to find and use in the native window.

