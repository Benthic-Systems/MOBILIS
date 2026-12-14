# Art Archive: Differentiators & Feature Expansion

## Our Edge Against Competitors

These are the five features Art Archive executes better than other archive applications. They are the reasons a single-user would choose this over any alternative.

### 1. Folder portability — files survive app removal
- **How we do it**: Files live as `archive/<series>/<artist>/<filename>`. No central database. Removing the app leaves files intact; opening them in any image viewer works immediately.
- **Competitors lose on this**: other projects use SQLite/PostgreSQL databases. If the DB corrupts or the format changes, you're locked in. Users lose metadata or must migrate.
- **Our advantage**: The folder tree *is* the database. Zero migration risk. Works on any OS, any viewer, without the app.

### 2. Zero-barrier deployment — "double-click to run"
- **How we do it**: `start.bat` runs `node server.js`. No `npm install`, no Python env, no Docker, no database initialization. "No installs, no dependencies, no account, no internet required."
- **Competitors lose on this**: Most require `pip install`, `docker compose up`, database setup scripts, Node version managers. First-run friction kills adoption.
- **Our advantage**: 1 file (`start.bat`), 1 command. Open the `.exe`, the app launches in the browser. Instant value.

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

### P0 — Make tag colors UI-functional
- **What**: Render pink/purple/green/blue in the tag sidebar/grid. The colors exist in the README but the UI currently uses a single tag color.
- **Effort**: 2-3 days. Read the tag-rendering component in `server.js`, add a `category` field to each tag object, apply CSS classes based on category.
- **Impact**: Immediately makes the "structured tag categories" differentiator visible. Users who read the README and expect color coding will actually see it.

### P1 — Document the default folder template + all tokens
- **What**: The README lists tokens (`{fandom}`, `{artist}`, `{title}`, `{tag}`, `{name}`, `{ext}`, `{filename}`, `{year}`, `{date}`, `{type}`, `{contentRating}`) but never says "the default template is `{artist}/{title}{ext}`" or similar.
- **Effort**: 1 day. Pick a default, add a line to the README: `Default folder layout: archive/{fandom}/{artist}/{title}{ext}` (or whichever makes sense for the project's data).
- **Impact**: Users stop guessing. The folder structure becomes predictable and reproducible.

### P2 — Bulk reorganize workflow
- **What**: When the folder template changes, move all existing files to match. UI: "Reorganize files" button → reads template tokens from each item's metadata → renames/moves folders/files via `std::fs::rename` (or Node equivalent).
- **Effort**: 3-4 days. Add a bulk endpoint, a confirmation step (can't undo easily), and a progress display.
- **Impact**: Makes the folder-based system truly dynamic. Users can evolve their organization without manual drag-and-drop.

### P3 — Search syntax quick-reference card
- **What**: A one-page cheatsheet of all search operators: `char:`, `artist:`, `series:`, `tag:`, `rating:s|q|e`, `fav:yes`, `collection:`, `source:`, `-word` (exclude), plain word. Include examples.
- **Effort**: 1 day. Write the markdown, add to `README.md` or a new `SEARCH.md`.
- **Impact**: Search is currently "discoverable only by trial and error." A reference card lowers the barrier to power-user usage.

---

## The Strategic Thesis

Art Archive wins the "single-user, offline, folder-based booru-style archive" niche not by having every feature under the sun, but by executing five things better than anything else:

1. **Folder portability** — files survive app removal
2. **Zero-barrier deployment** — double-click to run
3. **Structured tag colors** — pink/purple/green/blue at a glance
4. **Wiki pages per tag type** — living reference entries
5. **X/Twitter import workflow** — one-paste, artist auto-detected

Everything else (auto-tagging ONNX models, 100K+ collection sharing, PostgreSQL backends) is noise for our use case. If we make these five things *perfect* — documented, UI-functional, and polished — we dominate the niche without needing to focus on auto-tagging or large-scale collection handling.

**The expansion plan above, ranked P0-P3**, turns the differentiators from "README-deep-features" into "UI-visible, use-every-day features." That's how we go from "works well for a power user" to "best archive app for a single user."

