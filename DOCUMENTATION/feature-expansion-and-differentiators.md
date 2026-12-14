# MOBILIS: Differentiators & Feature Expansion

## Our Edge Against Competitors

These are the five features MOBILIS executes better than other archive applications. They are the reasons a single-user would choose this over any alternative.

### 1. Folder portability — files survive app removal
- **How we do it**: Files live as `archive/<series>/<artist>/<filename>`. No central database. Removing the app leaves files intact; opening them in any image viewer works immediately.
- **Competitors lose on this**: other projects use SQLite/PostgreSQL databases. If the DB corrupts or the format changes, you're locked in. Users lose metadata or must migrate.
- **Our advantage**: The folder tree *is* the database. Zero migration risk. Works on any OS, any viewer, without the app.

### 2. Zero-barrier deployment — "double-click to run"
- **How we do it**: `mobilis.exe` is one self-contained Rust binary. Double-click it for the native window, or run `start.bat` for the browser dashboard. No `npm install`, no Python env, no Docker, no database initialization. "No installs, no dependencies, no account, no internet required."
- **Competitors lose on this**: Most require `pip install`, `docker compose up`, database setup scripts, Node version managers. First-run friction kills adoption.
- **Our advantage**: 1 file (`mobilis.exe`). Open the `.exe`, the app launches. Instant value.

### 3. Structured tag categories with colors
- **How we do it**: Pink = Artist, Purple = Copyright/Series, Green = Character, Blue = General. A color-coded table in the README (and soon, the UI) makes tags visually scannable. Users know at a glance what type of tag they're looking at.
- **Competitors lose on this**: Most have free-form tags. Some have tag descriptions, but none systematize tag *types* with assigned colors. browsing 500 tags is a blur; scanning pink/purple/green/blue is instant.
- **Our advantage**: Tag type is visually evident. New users learn the system in seconds. Power users get a mental model that scales.

### 4. Wiki/encyclopedia pages per tag type
- **How we do**: Auto-created per category with aliases, notes, and gallery images. A user can add "Series: MySeries" → the wiki page gathers every item tagged MySeries, with notes and cover thumbnails.
- **Competitors lose on this**: other projects have tag descriptions but not wiki pages with galleries. Some have albums but not encyclopedia entries per tag type. Tag pages exist but not the structured wiki layout.
- **Our advantage**: Tag pages are more than a list of items — they're living reference entries. Helps the solo user remember what a series is, track aliases, see related content in one place.

### 5. X/Twitter link import workflow
- **How we do it**: Paste an X post URL → app fetches the images, auto-detects the artist handle from the post, stores the source link, and saves metadata. Fallback: if the API is unreachable, paste a direct `pbs.twimg.com/media/...` URL manually.
- **Competitors lose on this**: Most have "import from URL" but none specialize in X/Twitter resolution with artist-handle auto-detection. Some require manual entry of every field.
- **Our advantage**: One-paste workflow. The app does the heavy lifting (artist detection, source extraction) and degrades gracefully if the third-party API is down.

---

## Feature Expansion — What to Build Next

These expansions leverage our differentiators and close the gaps users currently feel. Priority order reflects impact + effort.

### Delivered since this list was written

- **P0 Tag colors are UI-functional** — the browser UI and the native window both render
  artist/copyright/character/general tags in their category colors.
- **P1 Folder template documented** — the default is
  `{fandom}/{artist}/{filename}` (`organizeTemplate` in `config.json`) and the README
  lists every token.
- **P2 Bulk reorganize** — the **Reorganize** action (`POST /api/reorganize`,
  `routes_misc::reorganize`) moves existing files to the current template.
- **P3 Search syntax reference** — the README has the full operator table.
- **P4 Native-window parity** — the desktop window now handles imports (add media /
  folder / link / URL), settings editing, bulk actions, SauceNAO "Find source",
  collection and wiki editing, and full-size image preview. See
  [desktop-app.md](desktop-app.md) → *What's in the window*.

### Still open

- [ ] **Video playback in the native window** — video items show a still frame
      (ffmpeg) or a placeholder; motion/audio playback opens in the OS player.
- [ ] **Danbooru API in the native window** — the read-only
      `/danbooru/v1/posts.json` HTTP API exists only in server mode; desktop
      mode opens no port.
- [ ] **Autocomplete / tag suggestions** in the native editors (the browser has them).

See [desktop-app.md](desktop-app.md) → *Feature parity*.

---

## The Strategic Thesis

MOBILIS wins the "single-user, offline, folder-based booru-style archive" niche not by having every feature under the sun, but by executing five things better than anything else:

1. **Folder portability** — files survive app removal
2. **Zero-barrier deployment** — double-click to run
3. **Structured tag colors** — pink/purple/green/blue at a glance
4. **Wiki pages per tag type** — living reference entries
5. **X/Twitter import workflow** — one-paste, artist auto-detected

Everything else (auto-tagging ONNX models, 100K+ collection sharing, PostgreSQL backends) is noise for our use case. If we make these five things *perfect* — documented, UI-functional, and polished — we dominate the niche without needing to focus on auto-tagging or large-scale collection handling.

**The expansion plan above, ranked P0-P3**, turns the differentiators from "README-deep-features" into "UI-visible, use-every-day features." That's how we go from "works well for a power user" to "best archive app for a single user."

