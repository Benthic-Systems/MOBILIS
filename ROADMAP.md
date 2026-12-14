# MOBILIS roadmap

> Draft, 2026-12-14. Compiled from four ideation passes (viewing, metadata,
> imports/files/platform, wildcard) and grounded in the current code. The
> current prerelease is `v2.0.0-rc.2`. Effort: S / M / L. Add your own ideas
> under **Open ideas** and we rank them together.

## Ranked for the next release

> **Current priority:** the visual polish pass from the 2026-12 visual review
> (layout, search placement, tag pills, grid density, details panel, spacing).
> Archive Doctor (#4) and the import-metadata ideas follow.

1. **Saved searches as pinned views** (M) - save the current query + sort as a
   named sidebar view ("Explicit favorites 2026") that recomputes itself.
   `effective_query()` already serializes every filter, so the string to persist
   exists today. Keeps collections manual and views read-only.
2. **Query-time tag implications** (M) - searching `char:sailor_moon` also
   matches implied tags. `WikiEntry.implications` is already stored, editable
   and rename-safe, but `search.rs` never reads it; expansion at query time needs
   no archive migration. Add a cycle guard and cap depth.
3. **Trash + restore points** (M) - deleting an entry becomes a tombstone
   (`deletedAt`) with Restore/Purge, and Settings can preview a rolling backup
   before restoring it. Files already stay on disk by default; this protects the
   catalog. Tombstones must travel in exports or old backups resurrect items.
4. **Archive health panel** (M) - **priority** - one read-only audit of both directions:
   broken/missing paths, orphan files in `archive/`, untagged items, tags with no
   wiki page, conflicting aliases, missing thumbs/fingerprints. Every row opens
   the filtered grid. Adopt / Quarantine / Ignore only; quarantine moves files
   under `archive/.mobilis-quarantine/` with a manifest, never deletes.
5. **Background thumbnail + fingerprint pipeline** (M-L) - imports currently
   write thumbnails synchronously on the UI thread and leave `phash: None`, so
   the window freezes and near-duplicates stay incomplete. Move both to a
   bounded, cancellable worker with progress and retry; caches only, so a failed
   job can never touch media or metadata.
6. **Lightbox viewer** (M) - Enter/double-click opens the item edge-to-edge
   with prev/next, favorite, star, tag peek and Esc. The full-size decode
   exists but only in the 340 px details panel; this is also the natural home
   for **in-app video playback** later.
7. **Range multi-select + power keys** (S) - Shift+click / Shift+J/K ranges,
   Ctrl+A all matches, Space toggle; `F` favorite and `1-5` stars on the
   selection. The bulk-action bar already exists; `grid_shortcuts` currently
   rejects Shift.
8. **Import journal + reorganize dry-run** (M) - an undo manifest per import
   batch (undo removes only files whose hash still matches), and a
   source -> destination preview with collisions and MAX_PATH failures before
   Reorganize runs. Both build on manifests/preview code that already exists.
9. **Round-trip sidecars** (M) - write a small `.mobilis.json` next to each
   original and make it importable (merge-only), so metadata survives losing
   `data/` or moving machines. `Item.extra` round-trips unknown fields.
10. **Duplicate triage queue** (M) - from dHash groups: pick a keeper, merge
    tags/collections/notes from losers, quarantine the losers with an undo
    manifest. Today the view only lists groups.

## Also strong (later)

- **Seen state + Unseen view** (M): mark items viewed in the viewer; dot on
  cards; an Unseen sidebar row. Needs one schema field with a serde default.
- **Grid density + Ctrl+wheel zoom** (S-M): replace the fixed 190 pt thumb with
  small/medium/large; measure before adding virtualization.
- **Collections with covers, ordering and pinned items** (L): collection-side
  ordered list as the source of truth, `collectionIds` stays the membership
  index.
- **Search tokens** (S): `stars:>=4`, `note:`, `title:`, `width:`, `height:`,
  `dup:yes`, plus an opt-in any-of token and a Shuffle sort.
- **Alias -> canonical normalize action** (S): parameterize the existing
  rename traversal; "make B an alias of A" instead of a full page merge.
- **More from this artist/series rail** (M): weighted tag overlap in the
  details panel; exclude generic over-frequency tags.
- **Custom fields via `extra`** (M): named item fields with a light editor and
  an `extra:` search arm; JSON/SQLite only unless CSV grows dynamic columns.
- **Quick-hide privacy screen** (M): hotkey blurs thumbnails/metadata, optional
  PIN (a deterrent, not encryption).
- **Global offline switch** (S-M): a master toggle that enforces no outbound
  traffic for Link/URL/SauceNAO, with a visible badge.
- **First-run welcome / empty-archive state** (S): import paths, where files
  land, "open archive folder". Also finishes the deferred microcopy pass
  (plural branches, restore confirmation).
- **Redacted or passphrase-protected exports** (M-L): share-safe export that
  drops links, handles, notes and paths; must stay importable.
- **Clipboard paste into staging** (S-M): image bytes or a URL open the normal
  metadata form and commit only on Import.
- **Watch-folder Inbox** (M): `Config.sourceFolders` exists but is unused;
  stage new files for review, never auto-import or move them.
- **Reference-in-place import** (M): catalog files on an external HDD without
  copying; needs a separate resolver, not a weakened containment guard.
- **"Add to MOBILIS" shell integration** (M-L): per-user context menu that hands
  argv to a running instance (the single-instance mutex and ignored argv are the
  blockers today); reversible from Settings.
- **Light theme toggle** (M): `pearl-light` is contrast-checked but the theme is
  hardcoded; needs an audit of every hardcoded color.
- **UI scale + remembered window geometry** (M): 100-175% zoom and persisted
  size/position; low-vision support within egui's limits.
- **Shortcut cheat sheet** (S): `?` overlay of what actually exists.
- **Data-location panel** (S): app root, config, data, backups, thumbs, archive
  root with reveal buttons; no in-place "move library".
- **Accessibility pass** (M): focus rings, hit targets, optional high-contrast
  preset - with honest limits (egui has no screen-reader parity).
- **Backup health heartbeat** (S-M): last backup age, count and advisory
  warnings; informational only, never auto-prunes.
- **Auto-updater** (owner request, 2026-12-14): check GitHub Releases for a
  newer signed build, verify the checksum/signature, download to a temp folder
  and run the installer with explicit consent. Opt-in toggle so the offline-first
  promise holds; never replaces the exe silently.

## Wild cards

- **Time-travel browsing over rolling backups**: scrub the last 20 hourly
  snapshots read-only and diff them against today.
- **Rescue mode**: rebuild the catalog from sidecars, filenames and re-hashed
  files when `data/` is lost.
- **Implication miner**: propose implications from local tag co-occurrence.
- **Archive capsule**: a curated subset + the portable binary in one
  passphrase-protected bundle.
- **Encrypted-at-rest metadata vault**: passphrase-encrypted JSON/SQLite while
  media stays untouched.
- **Explorer "tags as folders"**: a shell namespace exposing saved searches.
- **Hardlink-aware library**: one physical file, many logical places.
- **Ambient gallery mode**: fullscreen slow shuffled presentation.

## Explicitly not building

- Cloud sync, accounts, social or sharing features.
- ML auto-tagging / NSFW classifiers (binary bloat, duplicates what local
  suggestions + implications solve).
- Any media editor or destructive write-back to originals.
- Automatic destructive cleanup (auto-delete duplicates, import-and-delete,
  auto-prune missing items): always quarantine + manifest + undo.
- Auto-update that silently replaces the exe. A manual "check for updates"
  (checksum/signature verified, installer run by the user) is the acceptable
  reshape.
- A boolean search DSL / second search index: narrow `q:` tokens give ~90% of
  the value at ~5% of the cost.
- Parallel libraries with separate `config.json`/`data/` roots for now; one
  library plus collections covers the solo case.

## Open ideas

_Add anything you want here while reviewing the app; nothing is evaluated yet._

## Recently shipped

The native-only app, the Windows installer and portable ZIP, and the
Abyss & Bioluminescence brand identity (theme, fonts, icon, microcopy) - see
[CHANGELOG.md](CHANGELOG.md) for the exact list.
