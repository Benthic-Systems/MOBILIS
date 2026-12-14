# Troubleshooting

## Where is my data?

The app root is the folder that contains `config.json`, `data/` and (by
default) `archive/`. MOBILIS finds it by walking up from `mobilis.exe` to the
nearest folder with `config.json` or `public/index.html`; if nothing matches,
the exe's own folder is used.

- `config.json` -- settings (including the archive folder and SauceNAO key).
- `data/archive.json` or `data/archive.db` -- the metadata database.
- `data/thumbs`, `data/phash`, `data/backups`, `data/downloads` -- caches and safety copies.
- `archive/` -- the media files, unless `archiveRoot` in the config points elsewhere
  (an absolute path such as `D:\Archive` is allowed).

The sidebar footer shows the resolved archive folder.

## The archive looks empty after starting

- The exe is in the wrong place: keep `mobilis.exe` beside `config.json`/`data/`
  (or run the build from `target\release` inside the project, which resolves up
  to the project root).
- The wrong storage backend is selected: check `backend` in `config.json`
  (`json` reads `data/archive.json`, `sqlite` reads `data/archive.db`).

## `archive.json` is corrupt

On load, an unparseable `archive.json` (or `config.json`) is **renamed**, not
overwritten: look for `archive.json.corrupt-YYYYMMDD-HHMMSS` in `data/`. Then
restore the newest usable snapshot from `data/backups/archive-*.json` (copy it
over `data/archive.json` while the app is closed) or fix the quarantined file.

## Restoring a backup

1. Close MOBILIS (window or server).
2. Copy `data/backups/archive-<stamp>.json` over `data/archive.json`
   (or use **Settings -> Import metadata** in the app).
3. Restart. Media files are untouched by backups.

## The server does not start

- `Port 8787 is already in use` -- another instance is running, or set
  `PORT=9000` (the browser launcher follows `PORT`).
- The banner says `Failed to start: ...` -- read the message; a permission
  problem usually means the exe folder or archive folder is not writable.

## Videos have no thumbnails

ffmpeg is not on `PATH`. Install it and restart; existing videos get frames on
first request. Playback itself does not need ffmpeg (use **Open**).

## Thumbnails are missing

`data/thumbs` can be deleted to force a rebuild, but only **server mode**
regenerates thumbnails. The native window only decodes ones that already exist.

## Imports fail

The status bar shows the error. Common causes: the file is locked by another
program, the disk is full, or the exact duplicate was skipped
(`duplicateHandling: "skip"` in Settings). A failed import leaves the source
file untouched.

## "Delete file too" did not delete my file

Entries keep their media unless the checkbox is used. When it is used, the file
is only removed after the metadata save succeeds; a failed save restores it.

## Switching between JSON and SQLite

Settings -> change **Storage backend** -> **Save settings**. The archive is
written into the new store; restart afterwards. Take a backup first if the
archive matters to you.

## Upgrading MOBILIS

Replace `mobilis.exe`; `config.json`, `data/` and `archive/` are untouched.
Rolling backups stay in `data/backups` (newest 20 kept).

## Files are locked / long paths / odd filenames

- Close viewers or Explorer previews holding a file, then retry.
- Paths over 260 characters and non-UTF-8 filenames are a known Windows
  limitation -- prefer short folder/tag names.
