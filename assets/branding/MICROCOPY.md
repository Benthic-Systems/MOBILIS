# MOBILIS — microcopy proposal

> **Status:** proposal only, created 2026-12-14 on the local `branding` branch.
> No source, config or data file was changed. `BRAND.md` (§2 voice, §7 microcopy)
> was read for guidance but not edited; another pass is revising its palette.
>
> **Source:** current strings below were found by grepping `src/*.rs` for
> `ui.label`, `RichText::new`, `.button(`, `format!`, `Window::new`, `with_title`
> and `run_native`, then reading the surrounding code to confirm each string is
> user-facing. Line numbers are from the current working tree. `{}` placeholders
> mirror the existing format strings; `{n}` in a proposal means "keep this count".

## Voice principles

- **Understated and confident.** No exclamation marks, no hype, no celebration.
  State the fact in as few words as the control allows; do not decorate it.
- **Plain.** Use *file*, *folder*, *tag*, *save*, *archive*. No nautical puns, no
  "captain", no internal terms (*chamber*, *specimen*, *surfacing*, *manifest*)
  in UI text. The Nemo reference stays in the mark and the name story.
- **Say what happened and what to do.** Status lines are past tense with a count;
  errors name the cause and give one next action; confirmations state the exact
  consequence, especially file movement and network sends.

All proposals are sentence case except the all-caps brand **MOBILIS** and the
existing noun section headers. Use `·` in status lines, `:` before an error cause.

---

## 1. Startup / window

| Current string | Location (file:line) | Proposed rewrite | Note |
|---|---|---|---|
| `MOBILIS` (`with_title`) | `desktop_ui.rs:3909` | `MOBILIS — a local art archive` | Canonical subtitle; **Unverified** whether Windows taskbar truncation hides it — if so, keep `MOBILIS` here and use the subtitle only in the sidebar. |
| `MOBILIS` (`run_native`) | `desktop_ui.rs:3915` | `MOBILIS — a local art archive` | Must be changed together with the line above; the app id `mobilis` in config/data files is **not** affected. |
| `tag-first, local-only` | `desktop_ui.rs:1604` | `a local art archive` | Plain subtitle; "tag-first" is already visible in the facets. |
| `Loaded {} items` | `desktop_ui.rs:538` | `Archive ready · {n} items` | Startup status, not narration. Keep the count. |
| `Rescanned: {} items` | `desktop_ui.rs:748` | `Archive reloaded · {n} items` | The **Rescan** button label stays; the status says what happened. |
| `Saved {} items` | `desktop_ui.rs:1016` | `Archive saved · {n} items` | Consistency with the startup line. |
| `MOBILIS is already running` | `main.rs:94`, `main.rs:111` | `MOBILIS is already running. Close the other window first.` | Shown in the Windows startup message box (caption stays `MOBILIS`, `main.rs:154`); one next action. |
| `Could not create the single-instance lock (Win32 error {})` | `main.rs:87–90` | `Could not start MOBILIS: the single-instance lock failed (Win32 error {}).` | Keep the Win32 code — it is the cause. Message box, not a status line. |
| `MOBILIS` (message-box caption) | `main.rs:154` | `MOBILIS` | Keep: proper noun, and the caption must stay short. |

## 2. Empty states

| Current string | Location (file:line) | Proposed rewrite | Note |
|---|---|---|---|
| `No matching items` (grid) | `desktop_ui.rs:1885` | `Nothing matches this view.` | One fact; grid also has the second line below. |
| `No matching items` (list) | `desktop_ui.rs:1912` | `Nothing matches this view.` | Same copy in both layouts; list currently has no next step — add the grid's second line if a code pass is open. |
| `Try a different search or clear the filters.` | `desktop_ui.rs:1886` | `Clear the filters or try a different search.` | Calm, one next action. |
| `No collections yet` | `desktop_ui.rs:1456` | `No collections` | Drop "yet": it implies a countdown. |
| `No series yet` | `desktop_ui.rs:1523` | `No series` | Same rule. |
| `No character tags yet` | `desktop_ui.rs:1536` | `No character tags` | Same rule. |
| `No artists yet` | `desktop_ui.rs:1549` | `No artists` | Same rule. |
| `No general tags yet` | `desktop_ui.rs:1562` | `No general tags` | Same rule. |
| `Select an item in the grid to view its details.` | `desktop_ui.rs:2394` | `Select an item to view its details.` | The list layout also selects items, so drop "in the grid". |
| `Select an entry to preview it.` | `desktop_ui.rs:1704` | `Select a wiki entry to preview it.` | Names the object; one line. |
| `Select a wiki entry to filter the grid.` | `desktop_ui.rs:1865` | `Select a wiki entry to filter the grid.` | Keep — already plain; states the consequence. |
| `This wiki entry is no longer in the archive.` | `desktop_ui.rs:1714` | `This wiki entry is no longer in the archive.` | Keep — exact and factual. |
| `Selected item is no longer in the archive.` | `desktop_ui.rs:2390` | `This item is no longer in the archive.` | Parallel with the wiki line above. |
| `no aliases` | `desktop_ui.rs:1680` | `No aliases` | Sentence case for a standalone hint. |
| `No cached wiki image.` | `desktop_ui.rs:1741` | `No cached image.` | Context is the wiki sidebar; "wiki" is redundant. |
| `No results.` | `desktop_ui.rs:3579` | `No results.` | Keep — Find source, already plain. |
| `No exact or near duplicates found.` | `desktop_ui.rs:3860` | `No exact or near duplicates found.` | Keep — "exact or near" is the actual detection rule; do not shorten. |
| *(no distinct state found)* | — | `The archive is empty.` / `Add media to begin.` | **Unverified / gap:** the grid treats an empty archive as "no matching items". Needs a code pass to distinguish the two states; proposed text only. |

## 3. Import

| Current string | Location (file:line) | Proposed rewrite | Note |
|---|---|---|---|
| `+ Add media` | `desktop_ui.rs:1172` | `Add media` | Drop the decorative `+`. |
| `Add media` (window title) | `desktop_ui.rs:2439` | `Add media` | Keep — window title, already exact. |
| `Drag & drop images or videos here` | `desktop_ui.rs:2453` | `Drop images or videos here` | Drop zone; states what is accepted. |
| `dropping a folder scans it recursively` | `desktop_ui.rs:2455` | `A folder is scanned, including subfolders.` | States the actual behavior. |
| `Include subfolders` | `desktop_ui.rs:2471` | `Include subfolders` | Keep — canonical UI label. |
| `{} file(s) queued` | `desktop_ui.rs:2479` | `{n} file queued` / `{n} files queued` | Needs a plural branch in code; keep the count. |
| `{} file(s) ready to import` | `desktop_ui.rs:727` | `{n} file ready to import` / `{n} files ready to import` | Drop status after a file drop; same plural rule. |
| `Files are copied into the archive; originals stay put.` | `desktop_ui.rs:2536` | `Files are copied into the archive. Originals stay where they are.` | The actual guarantee; avoids the idiom "stay put". |
| `Import` | `desktop_ui.rs:2528` | `Import files` | Specific button verb; keep `Import` if space is tight. |
| `Imported {} • {} duplicates • {} skipped • {} errors` | `desktop_ui.rs:2567–2573` | `Import · {n} added · {n} duplicates · {n} skipped · {n} errors` | Keep every count and the middle dot; "added" matches archive vocabulary. |
| `Imported {} file(s) but could not save the archive: {err}` | `desktop_ui.rs:2576–2579` | `Imported {n} files, but the archive was not saved: {err}` | Keep count and cause; plural branch as above. |
| `Tags (comma separated)` | `desktop_ui.rs:2507` | `Tags (comma separated)` | Keep — the syntax hint is factual. |

## 4. Link / URL + SauceNAO privacy

| Current string | Location (file:line) | Proposed rewrite | Note |
|---|---|---|---|
| `Link` (button) | `desktop_ui.rs:1183` | `Link import` | Names the dialog the button opens. |
| `URL` (button) | `desktop_ui.rs:1189` | `URL import` | Same. |
| `Fetch` | `desktop_ui.rs:3239` | `Fetch preview` | Verified: this resolves metadata only; the separate `Import selected` button downloads. |
| `Resolving…` | `desktop_ui.rs:3247` | `Resolving…` | Keep — short progress state. |
| `{} error(s)` | `desktop_ui.rs:3250` | `{n} error` / `{n} errors` | Plural branch; keep the count. |
| `Import selected` | `desktop_ui.rs:3330` | `Import selected` | Keep — specific enough for the enabled button. |
| `Downloading {} file(s)…` | `desktop_ui.rs:3342` | `Downloading {n} files…` / `Downloading {n} file…` | Plural branch; keep the count. |
| `Clear errors` | `desktop_ui.rs:3344` | `Clear errors` | Keep — exact action. |
| `Neither gallery-dl nor yt-dlp was found on PATH.` | `desktop_ui.rs:3425` | `Neither gallery-dl nor yt-dlp is on PATH.` | Keep both tool names literal (executable names); names the cause. |
| `will run: {}` | `desktop_ui.rs:3429` | `Will run: {}` | Sentence case; keep the resolved tool name. |
| `Download & import` | `desktop_ui.rs:3464` | `Download and import` | Plain conjunction; button stays short. |
| `Downloading…` | `desktop_ui.rs:3476` | `Downloading…` | Keep. |
| `Downloads into data/downloads, imports, then removes the temp folder.` | `desktop_ui.rs:3478` | `Downloads to data/downloads, imports the files, then removes the temporary folder.` | Keep the folder name literal; states the full sequence. |
| `URL import: {} imported • {} duplicates • {} errors` | `desktop_ui.rs:3078–3083` | `URL import · {n} added · {n} duplicates · {n} errors` | Keep all counts; middle dot, "added". |
| `Link import: {imported} imported • {duplicates} duplicates • {} errors` | `desktop_ui.rs:3206–3209` | `Link import · {n} added · {n} duplicates · {n} errors` | Same rule as URL import. |
| `Downloader exited with {code:?}: {tail}` | `desktop_ui.rs:3088–3090` | `Downloader exited with {code:?}: {tail}` | Keep — technical detail is the cause; do not paraphrase. |
| `Find source` (window title) | `desktop_ui.rs:3556` | `Find source` | Keep — verb, specific. |
| `Send to SauceNAO?` (window title) | `desktop_ui.rs:3658` | `Send this file to SauceNAO?` | Names the object. "File" not "image": the dialog is reachable for video items too (**Unverified** whether SauceNAO accepts video). |
| `MOBILIS will ask saucenao.com - a third-party reverse-image service - where this file came from.` | `desktop_ui.rs:3665–3668` | `Send this file to saucenao.com, a third-party reverse-image service, to look for its source.` | No anthropomorphism, no dashes-as-asides; one line. |
| `File: {filename}` | `desktop_ui.rs:3673` | `File: {filename}` | Keep — factual; the filename must stay verbatim. |
| `Only this image is uploaded; nothing else from your archive leaves your PC.` | `desktop_ui.rs:3679` | `Only this file is sent. Nothing else from your archive leaves this PC.` | Keep the promise prominent and exact; no "upload" ambiguity beyond this one send. |
| `Send` | `desktop_ui.rs:3689` | `Send file` | Specific affirmative; stays short. |
| `Cancel` | `desktop_ui.rs:3697` | `Cancel` | Keep. |
| `SauceNAO: {err}` | `desktop_ui.rs:3098` | `Could not search SauceNAO: {err}` | Keep the service name literal; add the cause shape from §2. |

## 5. Backups, restore, export and settings

| Current string | Location (file:line) | Proposed rewrite | Note |
|---|---|---|---|
| `BACKUP, EXPORT & IMPORT` | `desktop_ui.rs:2818` | `Backup, export and import` | Section header; sentence case reads calmer. |
| `No automatic backups yet.` | `desktop_ui.rs:2825` | `No backups yet. One is written when you save.` | Verified: `save()` calls `rotate_backup` (`desktop_ui.rs:1005`). |
| `Copy` | `desktop_ui.rs:2844` | `Copy backup` | Specific button; fits the row. |
| `Backup copied to {}` | `desktop_ui.rs:2852–2855` | `Backup copied to {}.` | Keep the destination path verbatim. |
| `Restore` / `Confirm restore` | `desktop_ui.rs:2863–2865` | `Restore` / `Confirm restore` | Keep the two-step button; **add** the line below (needs a code pass). Verified semantics: `restore_backup` replaces archive data in memory, media files untouched, and the caller saves (`desktop_backup.rs:295–300`, `desktop_ui.rs:2954–2968`). |
| *(none)* | near `desktop_ui.rs:2863` | `Replaces the current archive. Media files are not touched.` | Proposed warning for the confirm step only. Do **not** say "save to write it to disk" — the caller already saves. |
| `Destination file` | `desktop_ui.rs:2881` | `Destination file` | Keep — exact for export and backup copy. |
| `Export JSON` | `desktop_ui.rs:2883` | `Export JSON` | Keep — verb + format. |
| `Export CSV` | `desktop_ui.rs:2894` | `Export CSV` | Keep. |
| `Import metadata` | `desktop_ui.rs:2905` | `Import metadata` | Keep. |
| `JSON exported` | `desktop_ui.rs:2890` | `JSON exported.` | Punctuation only. |
| `CSV exported` | `desktop_ui.rs:2901` | `CSV exported.` | Punctuation only. |
| `Metadata imported: {} items` | `desktop_ui.rs:2916` | `Imported metadata for {n} items.` | Plain verb order; keep the count. |
| `Restored backup {name}` | `desktop_ui.rs:2964` | `Backup restored: {name}.` | Keep the name; no "save to disk" hint — verified incorrect for this code path. |
| `Restored, but config not saved: {err}` | `desktop_ui.rs:2966` | `Backup restored, but settings were not saved: {err}` | Keep cause; "config" → "settings" for users. |
| `Could not restore backup: {err}` | `desktop_ui.rs:2970` | `Could not restore the backup: {err}` | Article reads naturally. |
| `Changing the storage backend writes the whole archive into the new store on save; restart the app afterwards.` | `desktop_ui.rs:2941–2944` | `Changing the storage backend rewrites the archive on save. Restart the app afterwards.` | Keep the factual consequence and the restart step. |
| `Settings saved; archive migrated to the new backend` | `desktop_ui.rs:2986` | `Settings saved. Archive moved to the new backend.` | Keep both facts, plain verbs. |
| `Settings saved` | `desktop_ui.rs:2988` | `Settings saved` | Keep. |
| `Save settings` | `desktop_ui.rs:2927` | `Save settings` | Keep — verb + object. |

## 6. Errors and status lines

| Current string | Location (file:line) | Proposed rewrite | Note |
|---|---|---|---|
| `Could not load archive: {err}` | `desktop_ui.rs:543` | `Could not load the archive: {err}` | Article; the app continues with an empty archive — a second line such as "Working with an empty archive." would need a code pass. |
| `Could not save archive: {err}` | `desktop_ui.rs:1018` | `Could not save the archive: {err}` | Article reads naturally. |
| `Could not rescan archive: {err}` | `desktop_ui.rs:768` | `Could not rescan the archive: {err}` | Article. |
| `Another save is in progress; try again` | `desktop_ui.rs:1002` | `A save is already in progress. Try again.` | Less clipped, one action. |
| `Could not resolve stored path: {err}` | `desktop_ui.rs:1036`, `desktop_ui.rs:1060` | `Could not resolve the stored path: {err}` | Keep "stored path" — it is the actual field. |
| `File missing: {}` | `desktop_ui.rs:1041`, `desktop_ui.rs:1065` | `File not found: {}.` | Keep the path verbatim. |
| `Could not show in folder: {err}` | `desktop_ui.rs:1049` | `Could not show the file in its folder: {err}` | Names the object. |
| `Could not open file: {err}` | `desktop_ui.rs:1073` | `Could not open the file: {err}` | Article. |
| `Revealed {}` | `desktop_ui.rs:1047` | `Revealed {}.` | Keep the path; punctuation only. |
| `Opened {}` | `desktop_ui.rs:1071` | `Opened {}.` | Keep the path; punctuation only. |
| `Could not save settings: {err}` | `desktop_ui.rs:2991` | `Could not save the settings: {err}` | Article. |
| `Could not read JSON metadata file` | `desktop_backup.rs:106` | `Could not read the JSON metadata file` | Surfaced in the status/error line; keep "JSON" literal. |
| `No items, collections or wiki entries found in the file` | `desktop_backup.rs:123` | `No items, collections or wiki entries in the file` | Keep the three data names — they are what the importer looks for. |
| `Backup file is not valid JSON` / `Backup snapshot is not an object` / `Backup snapshot has no archive data` | `desktop_backup.rs:317–325` | Keep as-is | Validation causes; exact wording aids support. |

## 7. Destructive actions and duplicate scan

| Current string | Location (file:line) | Proposed rewrite | Note |
|---|---|---|---|
| `Delete entries` | `desktop_ui.rs:2723` | `Delete entries` | Keep — verb + object; the confirm step below carries the consequence. |
| `Confirm delete (files kept)` | `desktop_ui.rs:2714` | `Delete {n} entries? Files stay on disk.` | **Needs a code pass** for the count; keep the "files kept" consequence explicit. |
| `Cancel` (delete) | `desktop_ui.rs:2719` | `Cancel` | Keep. |
| `Bulk: {} changed, {} deleted` | `desktop_ui.rs:2598–2601` | `Bulk edit · {n} changed · {n} deleted` | Keep both counts; middle dot in status lines. |
| `Move every media file to the current folder template.` | `desktop_ui.rs:3736` | `Move every media file to the current folder template.` | Keep — states exactly what happens before the confirm. |
| `Reorganize…` | `desktop_ui.rs:3769` | `Reorganize files…` | Names the object; the ellipsis stays because a confirm follows. |
| `Yes, move the files` | `desktop_ui.rs:3745` | `Move files to the new layout` | Verb + destination, not a yes/no. |
| `Reorganized: {} moved, {} unchanged, {} errors` | `desktop_ui.rs:3755–3760` | `Reorganize · {n} moved · {n} unchanged · {n} errors` | Keep all three counts. |
| `Renamed: {} moved, {} unchanged, {} errors` | `desktop_ui.rs:3799–3804` | `Rename · {n} renamed · {n} unchanged · {n} errors` | Keep all three counts; "moved" is misleading for a rename (Unverified whether counters are meant as moved files — verify before applying). |
| `Delete entry` (wiki) | `desktop_ui.rs:1798` | `Delete wiki entry` | Specific object; keeps the danger color. |
| `Delete` (collection) | `desktop_ui.rs:1485` | `Delete collection` | Specific object; fits a small button. |
| `Apply` (bulk rename) | `desktop_ui.rs:3793` | `Apply rename` | Specific; only enabled with a preview. |
| `Fingerprint missing images` | `desktop_ui.rs:3850` | `Fingerprint missing images` | Keep — exact action and object. |
| `{} left` | `desktop_ui.rs:3855` | `{n} images left` | Keep the count; name what is left. |
| `No missing fingerprints` | `desktop_ui.rs:3113` | `No missing fingerprints` | Keep — exact status. |
| `Fingerprinting {} image(s)…` | `desktop_ui.rs:3117` | `Fingerprinting {n} images…` / `Fingerprinting {n} image…` | Plural branch; keep the count. |
| `Fingerprint scan finished` | `desktop_ui.rs:3051` | `Fingerprint scan finished.` | Punctuation only; past tense is correct. |
| `{} duplicates · {} items` | `desktop_ui.rs:3865–3870` | `{n} duplicates · {n} items` (keep `group.kind`) | Keep the group kind and both counts; already in voice apart from the format marker. |
| `KEEP` | `desktop_ui.rs:3879` | `KEEP` | Keep — short marker on the item the duplicate scan retains; not a call to action. |

---

## Do not change

These are functional vocabulary, data values or technical causes. Keeping them
literal is part of the design, not an oversight:

- Search grammar and tokens: `char:`, `tag:`, `rating:`, `fav:yes`, `type:`,
  `content:`, `collection:`, `wiki:`, `q=`, `sort=`, and the hint text
  `Search: char:sailor_moon artist:yume -rating:e "blue dress"` (`desktop_ui.rs:1162`).
- Category labels and data values: `artist`, `copyright`, `character`, `general`;
  `safe`, `suggestive`, `explicit`; `skip` / `keep` for duplicate handling;
  `json` / `sqlite` for storage backend; `image` / `video` for media kind.
- Rename tokens: `{fandom} {artist} {title} {tag} {name} {ext} {filename} {year}
  {date} {type} {contentRating}` (`desktop_ui.rs:3783`), and the template values
  themselves. These are file-name grammar.
- Config/JSON keys and file names: `config.json`, `data/downloads`,
  `mobilis.lock`, `MOBILIS_SINGLE_INSTANCE`, exported `title` / `items` /
  `collections` / `wiki` keys.
- Executable names on PATH: `gallery-dl`, `yt-dlp`, `ffmpeg`.
- Machine errors and causes where precision matters for support: `{err}` values,
  `Win32 error {}` / `{code:?}`, `PATH`, `SauceNAO`, `saucenao.com`, and the
  validation messages in `desktop_settings.rs:122`, `desktop_backup.rs:265–325`.
- Section headers that name fields: `CONTENT RATING`, `STAR RATING`, `METADATA`,
  `TAGS`, `NOTE`, `SOURCE`, `FILE` (`desktop_ui.rs:2289–2344`).
- Counts and paths inside status lines. Change the wording around them, never
  the number or the path.

## Unverified / open questions

- **Empty archive** has no distinct state; today it renders as "No matching
  items". The proposed empty-archive copy needs a code pass.
- **Plural handling** (`file(s)`, `error(s)`, `image(s)`) needs a code branch; the
  proposals assume singular/plural selection is possible.
- **Counts in the bulk-delete confirm** (`Delete {n} entries?`) need a code pass.
- **Windows taskbar truncation** of the longer window title is not verifiable
  from source; keep `MOBILIS` if it clips.
- **SauceNAO with video files:** the dialog is reachable for any selected item,
  but whether the service accepts video is not verified here. Proposals use
  "file" rather than "image" until confirmed.
- **Restore warning** was verified against the code: it replaces archive data,
  leaves media untouched and the caller saves. A "save to write it to disk"
  hint in `BRAND.md` §7 is incorrect for this code path.
- **`Renamed: {} moved, ...`**: confirm whether that counter is "files moved on
  disk" before changing the word to "renamed".

## Inventory

Real user-facing strings inventoried: **114** (table rows; a few rows group
closely related variants, e.g. `Restore` / `Confirm restore`), across seven surfaces
(startup/window, empty states, import, link/URL + SauceNAO privacy, backups and
settings, errors/status, destructive actions and duplicate scan). Plus one
proposed new empty-archive state and one proposed restore warning — both flagged
above as needing a code pass. This document proposes copy only; the parent
applies accepted strings in a later commit.
