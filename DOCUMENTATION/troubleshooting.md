# Troubleshooting

For normal usage, see the [app guide](desktop-app.md).

## Where is my data?

The app root is the folder that contains `config.json`, `data/` and (by
default) `archive/`. MOBILIS finds it by walking up from `mobilis.exe` to the
nearest folder that looks like an install (it contains `config.json`); if
nothing matches, the exe's own folder is used.

- `config.json` -- settings (including the archive folder and SauceNAO key).
- `data/archive.json` or `data/archive.db` -- the metadata database, depending
  on the selected backend.
- `data/thumbs`, `data/phash`, `data/backups`, `data/downloads` -- caches and
  safety copies.
- `archive/` -- the media files, unless `archiveRoot` in the config points elsewhere
  (an absolute path such as `D:\Archive` is allowed).

The sidebar footer shows the resolved archive folder.

## The archive looks empty after starting

- The exe is in the wrong place: keep `mobilis.exe` beside `config.json`/`data/`
  (a build run from `target\release` resolves up to the project root).
- The wrong storage backend is selected: check `backend` in `config.json`
  (`json` reads `data/archive.json`, `sqlite` reads `data/archive.db`).

## `archive.json` is corrupt

On load, an unparseable `archive.json` (or `config.json`) is **renamed**, not
overwritten: look for `archive.json.corrupt-YYYYMMDD-HHMMSS` in `data/`. Then
restore the newest usable snapshot from `data/backups/archive-*.json` (see
below) or fix the quarantined file.

## Restoring a backup

Open **Settings** and look under **BACKUP, EXPORT & IMPORT**. Each automatic
snapshot in `data/backups` has a **Restore** button: click it once, then click
**Confirm restore** to apply it. The app writes the restored archive and any
config carried in the snapshot, then reloads it (status: `Restored backup
<name>`). Media files are untouched.

You can also copy a snapshot over `data/archive.json` by hand while the app is
closed, or use **Import metadata** with a destination file to load metadata
from a JSON/CSV export.

## Thumbnails are missing

The app writes an image thumbnail to `data/thumbs/<item id>.jpg` when media is
imported. If thumbnails are missing:

- Existing image items show a **No thumbnail** placeholder if their JPEG is
  gone. Rescan does **not** regenerate them: deleting `data/thumbs` removes the
  cache, and it is rebuilt only for newly imported items. To restore an
  existing item's thumbnail, re-import the media (duplicate handling may skip
  an exact re-import -- Unverified).
- Video items use a still frame; a missing frame can be extracted with ffmpeg
  on demand (see below).

## Videos have no thumbnails

The app extracts a video still with ffmpeg on demand and caches it at
`data/thumbs/<item id>.jpg`. Install ffmpeg and restart if frames are missing;
playback still opens the file in the OS player via **Open**. (Unverified:
confirm the extraction path after the current refactor.)

## Imports fail

The status bar shows the error. Common causes: the file is locked by another
program, the disk is full, or the exact duplicate was skipped
(`duplicateHandling: "skip"` in Settings). A failed import leaves the source
file untouched.

## "Delete file too" did not delete my file

Entries keep their media unless the checkbox is used. When it is used, the file
is only removed after the metadata save succeeds; a failed save restores it.

## Switching between JSON and SQLite

Open **Settings**, change **Storage backend**, then click **Save settings**.
The archive is written into the new store; restart the app afterwards. Take a
backup first if the archive matters to you.

## Upgrading MOBILIS

Replace `mobilis.exe`; `config.json`, `data/` and `archive/` are untouched.
Rolling backups stay in `data/backups` (newest 20 kept).

## Files are locked / long paths / odd filenames

- Close viewers or Explorer previews holding a file, then retry.
- Paths over 260 characters and non-UTF-8 filenames are a known Windows
  limitation -- prefer short folder/tag names.
