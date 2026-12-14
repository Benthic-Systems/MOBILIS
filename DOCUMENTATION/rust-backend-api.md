> **HISTORICAL -- server mode and this HTTP API were removed on 2026-12-14. Kept as a record of the pre-removal surface; the app is now a native-only Rust window.**

# Rust backend HTTP API (`mobilis.exe`)

> **Status:** this is the 2026-12-13 black-box probe of the pre-UI binary, kept as a
> reference for the server-mode HTTP surface. The current source of truth is the Rust code
> in `src/` (`serve.rs`, `router.rs`, `routes_misc.rs`). The app is now MOBILIS and
> `mobilis.exe` opens the native window by default; `--server` starts this API.
>
> **Superseded 2026-12-14 by commits `ce11250` / `4778091`:** the probe below is kept
> verbatim as a historical record, but four things have changed. The server now binds
> **`127.0.0.1`** by default (`MOBILIS_HOST` overrides the host, `PORT` still overrides the
> port); `public/` is resolved from the **app root** via `paths::public_dir()`, not from the
> process working directory; the startup banner is **`  MOBILIS`**, not `MOBILIS Dashboard`;
> and `GET /media/` now returns **`206 Partial Content`** for a valid `Range` header.
> §9 records the current behavior; treat the code and §9 as authoritative over the transcript.

Investigation date: 2026-12-13. Scope: identify the HTTP surface of the compiled
Rust replacement for `server.js`, so a native Rust desktop GUI can either talk to
it or replace it. All findings are from (a) printable-string extraction from the
binary, (b) black-box probing of an isolated copy, and (c) read-only inspection of
the upstream Git repository. No files under `C:\MOBILIS\data` were touched and
no pre-existing process was stopped.

---

## 1. Executive summary

* `mobilis.exe` is a Windows binary built from the Rust
  rewrite of the app: axum 0.8.9, tokio 1.54.1, rusqlite 0.44 (bundled SQLite),
  serde/serde_json, sha2, image 0.25, reqwest 0.13, chrono, uuid, url.
* The router is **one axum `fallback` handler** that manually dispatches on
  `pathname` + `method`, a direct port of `server.js`'s `handleApi()`.
  * For `/api/*`, a **method mismatch is a 404 `{"error":"Unknown endpoint"}`** —
    there are no 405s in the API.
  * `/danbooru/*` is the exception: wrong method gives
    **405 `{"error":"Method not allowed"}` + `Allow: GET`**.
* Default listen address is `0.0.0.0:8787`; **`PORT` env var overrides the port**
  (verified: `PORT=8799`). The UI is served from **`./public` relative to the
  process working directory** (copy `public/` next to the exe).
  **Superseded 2026-12-14:** current builds bind `127.0.0.1` by default
  (`MOBILIS_HOST` overrides the host) and serve `public/` from `paths::public_dir()`
  (app-root based), not from the working directory. See §9.
* **The Rust source exists on the remote `main` branch** (commit `7888d2e`,
  "feat: complete the Rust rewrite — port every route, drop the Node server").
  There is **no separate rust-named branch or tag**; only `refs/heads/main` and
  `refs/pull/1/head` (the PR is the older Node/JS improvements branch).
  The local checkout is at older commit `b0215fe` (Node `server.js`), which is why
  the source appeared to be missing locally.
* Exact source files on remote `main`: `Cargo.toml`, `Cargo.lock`,
  `src/{main,router,routes_misc,http,serve,media,store,remote,danbooru,stats,
  models,paths,state,search,normalize,jsutil,wiki_core,wiki_images}.rs`.
  These are also the module names embedded in the exe (see §6).

---

## 2. How the investigation was done

### 2.1 Binary strings

Read all bytes in PowerShell, emitted printable runs (ASCII 32–126, length ≥ 5),
then searched for route-like patterns and dumped raw hex/ASCII around each hit.
Because Rust packs adjacent string constants, naive string extraction truncates
routes (e.g. `/api/wikI3`); reading until the terminating NUL in the `.rdata`
table gave clean values such as `/api/link/import`, `/api/link/preview`,
`/api/import-folder`, `/api/tags/category`, `/api/collections`,
`/api/collection-`, `/api/find-source`, `/api/duplicates/data`,
`/api/import-meta`, `/api/collections/`, `/danbooru/v1/posts.json`,
`/danbooru/v1/posts`, `/media/`, `src\router.rs`, etc. Raw artifacts:

```
C:\Users\alyss\AppData\Local\Temp\opencode\art-archive-probe-strings-routes.txt
C:\Users\alyss\AppData\Local\Temp\opencode\art-archive-probe-hex.txt
C:\Users\alyss\AppData\Local\Temp\opencode\art-archive-probe\clean-routes.txt
```

### 2.2 Isolated live probe

```
$probe = C:\Users\alyss\AppData\Local\Temp\opencode\art-archive-probe
# copied mobilis.exe + config.json; created data\{thumbs,phash,backups,
# wiki-images,downloads}; redirected archiveRoot to an empty archive-src folder
# inside the probe dir so the real D:\Archive was never touched.
$env:PORT = '8799'
Start-Process mobilis.exe -WorkingDirectory $probe -PassThru  # PID 16280
```

Startup stdout (exact):

```
  MOBILIS Dashboard
  Open:  http://localhost:8799
  Files: C:\Users\alyss\AppData\Local\Temp\opencode\art-archive-probe\archive-src
  Items: 0
  Video thumbs: ffmpeg not found - videos keep the placeholder icon (install ffmpeg to enable them)
```

> The `  MOBILIS Dashboard` banner is from that earlier build; current builds print
> `  MOBILIS` (`src/main.rs:157`). Likewise, the `0.0.0.0:8799` listener below was the old
> default; current builds bind `127.0.0.1` unless `MOBILIS_HOST` is set. See §9.

Listener: `0.0.0.0:8799`, owning PID 16280. A single 1×1 PNG was imported into
the isolated archive to observe item/media/thumb/Danbooru response shapes.
**Only PID 16280 was killed afterward.**

### 2.3 Remote Git check (read-only)

```
$ git ls-remote https://github.com/redivonaut/MOBILIS.git
7888d2e...  HEAD
7888d2e...  refs/heads/main
b7b7d33...  refs/pull/1/head
```

No `rust*`, `rewrite*`, or similar branch/tag. Fetched into a separate bare repo
under Temp (no change to `C:\MOBILIS`):

* `main` (7888d2e) — full Rust rewrite, **including all 17 `src/*.rs` files**.
* `refs/pull/1/head` (b7b7d33) — older Node.js tree only (`server.js`, `public/`,
  `scripts/`), no Rust.

Local repo state (unmodified): branch `main` at `b0215fe`, behind remote by the
Rust-rewrite commit; working tree has local modifications/untracked files.

---

## 3. Global conventions

| Aspect | Behavior |
|---|---|
| JSON content type | `application/json; charset=utf-8` |
| Cache headers | `Cache-Control: no-store` for `/api/*` and `/danbooru/*`; `no-cache` for static, `/media/`, `/thumb/` |
| Error shape | `{"error":"message"}` with the relevant status code |
| `/api/*` method mismatch | `404 {"error":"Unknown endpoint"}` (no 405) |
| Query parsing | Node `URLSearchParams` semantics: percent-decoding, `+` → space, first value wins for repeated keys |
| Path normalization | Backslashes treated as `/`; `.` / `..` segments resolved; trailing slash preserved |
| Body limits | Handlers enforce their own caps (`http.rs`); axum's default 2 MiB limit is disabled |
| State writes | Config changes are flushed after any `/api/*` request; data saved to JSON/SQLite backend |

---

## 4. Complete route table

### 4.1 Dashboard / API (`/api/*`)

| Method | Path | Request | Success response (200 unless noted) |
|---|---|---|---|
| GET | `/api/state` | Query: `q`, `tag`, `fandom`, `artist`, `character`, `collection`, `minRating`, `contentRating`, `fav=1`, `kind=image\|video`, `sort` | `{config, items, stats, collections, wiki, sqliteAvailable: true}` |
| POST | `/api/import` | Query: `filename`, `title`, `fandom`, `artist`, `tags` (CSV), `rating`, `favorite=1`, `note`, `contentRating`. **Raw file bytes as body** | `{ok:true, item, duplicate:false}`; duplicate → `{ok:true, duplicate:true, filename}`; empty → 400 `Empty file` |
| POST | `/api/import-folder` | JSON `{path, recursive?, move?, fandom, artist, tags:[]}` | `{ok, imported, skipped, duplicates, errors:[{file,error}]}`; 400 `No folder path given` / `Folder not found` |
| GET | `/api/downloader` | — | `{ok:true, galleryDl:{found,version?}, ytDlp:{found,version?}}` |
| POST | `/api/import-url` | JSON `{url, tool:"gallery-dl"\|"yt-dlp"}` | `{ok, imported, duplicates, errors, tool, warning}`; 400 `Tool must be "gallery-dl" or "yt-dlp"` |
| POST | `/api/link/preview` | JSON `{url}` | `{ok, platform, sourceUrl, handle, authorName, text, postedAt, images:[...], resolver}`; 500 `That does not look like a valid URL` |
| POST | `/api/link/import` | JSON `{url, images:[], title, fandom, artist, tags:[], contentRating, note}` | `{ok, imported, duplicates, errors, items, sourceUrl, handle}` |
| GET | `/api/browse` | Query `path=` (empty → drive letters) | `{current, parent, dirs:[{name,path}], files:[{name,path}]}`; 400 `Folder not found` |
| PUT | `/api/tags/category` | JSON `{tag, category}` where category ∈ `artist`,`copyright`,`character`,`general` | `{ok:true, category}`; 400 `No tag given` / `Unknown category` |
| GET | `/api/wiki` | — | `{wiki:[...]}` |
| POST | `/api/wiki` | JSON `{name, type, aliases:[], links, implications:[], notes}` | `{ok:true, entry}` |
| GET | `/api/wiki/{id}` | — | `{entry:{...entry, total}, items:[...]}`; 404 `Wiki page not found` |
| PUT | `/api/wiki/{id}` | JSON partial entry | `{ok:true, entry}`; 409 `"<name>" already has a wiki page` |
| DELETE | `/api/wiki/{id}` | — | `{ok:true}` |
| POST | `/api/collections` | JSON `{name}` | `{ok:true, collection:{id,name,description,createdAt}}`; 400 `Collection needs a name` |
| PATCH | `/api/collections/{id}` | JSON `{name?, description?}` | `{ok:true, collection}`; 404 `Collection not found` |
| DELETE | `/api/collections/{id}` | — | `{ok:true}` |
| POST | `/api/collection-items` | JSON `{itemId, collectionId, add}` | `{ok:true, collectionIds:[...]}` |
| POST | `/api/bulk` | JSON `{ids:[], action, value}`; actions: `addTags`, `removeTags`, `setContentRating`, `addToCollection`, `setFavorite` | `{ok:true, changed:N}`; 400 `No items given` |
| PATCH **or** PUT | `/api/items/{id}` | JSON partial metadata (`title`,`fandom`,`artist`,`tags`,`rating`,`favorite`,`note`,`date`,`contentRating`, …) | `{ok:true, item, moved:bool}`; 404 `Item not found` |
| DELETE | `/api/items/{id}` | Optional JSON `{"deleteFile":true}` to also unlink the file | `{ok:true}` |
| POST | `/api/favorite` | JSON `{id, value}` | `{ok:true, item}`; 404 `Item not found` |
| POST | `/api/reorganize` | — | `{ok:true, moved:N, errors:[{id,error}]}` |
| POST | `/api/rename` | JSON `{ids:[], template, dryRun}` | `{ok,dryRun,renamed,unchanged,failed,plans:[{id,from,to,unchanged?,error?}]}`; 400 `No items given` |
| PUT | `/api/config` | JSON partial config (see §5.3) | `{ok:true, config}`; **POST returns 404 Unknown endpoint** |
| GET | `/api/backup` | — | Download `archive-backup-<YYYYMMDD-HHMMSS>.json`, `application/octet-stream`, body `{items,collections,wiki}` (pretty-printed) |
| GET | `/api/backups` | — | `{backups:[{name,size,createdAt}]}` (newest first) |
| GET | `/api/backups/{name}` | Filename of a backup | Download, or 400 `Invalid backup name` / 404 `Backup not found` |
| GET | `/api/duplicates` | — | `{exact:[{items,keepId,keepReason}], near:[...], missing:N}` |
| POST | `/api/duplicates/scan` | — | `{ok:true, scanned:N, failed:N, missing:N}` |
| GET | `/api/export` | Query `format=json\|csv` (default `json`) | JSON: download `mobilis-metadata-<stamp>.json`, body `{app:"mobilis",version:1,exportedAt,items,collections,wiki}`. CSV: `text/csv; charset=utf-8`, download `mobilis-items-<stamp>.csv`, header `id,filename,path,title,fandom,artist,tags,rating,favorite,contentRating,date,addedAt,size,width,height,mime,kind,sourceUrl,sourceHandle,sourceAuthor,sourceText,note,collectionIds` |
| POST | `/api/import-metadata` | JSON body = backup/export file text | `{ok,itemsAdded,itemsUpdated,itemsSkipped,...}`; 400 `No items, collections or wiki entries found in the file` |
| POST | `/api/reveal` | JSON `{id}` | `{ok:true}`; 404 `Item not found` |
| POST | `/api/find-source` | JSON `{id, useUrl}` | `{ok:true, resultsFound, shortRemaining, longRemaining, results:[]}` |

Notes:

* `/api/items/{id}`, `/api/wiki/{id}` and `/api/collections/{id}` look up the id
  **before** checking the method, so an unknown id yields the specific
  "Item/Wiki page/Collection not found" 404 for any method.
* `GET /api/items/{id}` is **not** implemented (returns `Unknown endpoint`);
  the frontend reads item details from `/api/state`.
* Strings such as `/api/duplicates/data`, `/api/wiki-images`, `/api/exp...`,
  `/api/imp...`, `/api/sta...` seen in the binary are truncated constants or
  internal literals, **not** registered routes — probing them returns
  `{"error":"Unknown endpoint"}`.

### 4.2 Danbooru-compatible read-only API

| Method | Path | Query / params | Response |
|---|---|---|---|
| GET (HEAD → 405) | `/danbooru/v1/posts.json` | `tags` (same syntax as app search), `limit` (default 20, capped 100), `page` (default 1) | JSON array of post objects (shape below) |
| GET (HEAD → 405) | `/danbooru/v1/posts/{id}.json` | Numeric post id (digits only) | A single post object |

Errors: `400 Invalid limit`, `400 Invalid page`, `400 Invalid post id`,
`404 Post not found`, and for non-GET methods
`405 {"error":"Method not allowed"}` with `Allow: GET`.

Post object (exact field names, observed live and confirmed in `src/danbooru.rs`):

```json
{
  "id": 22805056701489.0,
  "tags": "TestArtist TestFandom probe test",
  "created_at": "2026-12-13T07:55:44.894Z",
  "rating": "s",
  "score": 0,
  "source": "",
  "is_favorited": false,
  "status": "active",
  "change_seq": 0,
  "file_url": "/media/TestFandom/TestArtist/probe.png",
  "file": {
    "url": "/media/TestFandom/TestArtist/probe.png",
    "width": 1,
    "height": 1,
    "ext": "png",
    "size": 70
  }
}
```

* `id` is a JS-number f64 derived from the first six bytes of `SHA-256(item.id)`
  (a 48-bit integer), so it is stable but unrelated to the UUID item id.
* `rating` maps `safe→s`, `suggestive→q`, `explicit→e`; `tags` are ordered
  artist → copyright → character → general, whitespace collapsed to `_`.

### 4.3 File/static routes

| Method | Path | Behavior |
|---|---|---|
| GET, HEAD | `/media/<stored-path>` | Serves a file from `archiveRoot`, resolving relative stored paths. Headers: `Content-Type` by extension, `Content-Length`, `Accept-Ranges: bytes`, `Cache-Control: no-cache`. Errors: 400 `Bad path`, 403 `Forbidden`, 404 `Not found`. Source implements single-range `206` with `Content-Range` and `416 bytes */<size>` for invalid ranges (see §7 caveat). |
| GET, HEAD | `/thumb/{id}` | Serves cached `data/thumbs/<id>.jpg` as `image/jpeg`, generating it on demand for supported images (and videos when ffmpeg exists). 404 `Not found` / `No thumbnail`. |
| GET, HEAD | `/*` | Static file from `./public`; `/` maps to `index.html`. MIME by extension, `Cache-Control: no-cache`. Errors: 400 `Bad path`, 403 `Forbidden`, 404 `Not found`, 500 `Server error`. HEAD returns an empty body with correct Content-Length. |

> The `./public` wording above is the 2026-12-13 probe record (the file was copied next to
> the exe to test serving). Current `src/serve.rs:60` resolves static files through
> `paths::public_dir()` — `public/` under the exe-root app root, never the process working
> directory. See §9.

---

## 5. Observed response shapes (exact, from the isolated probe)

### 5.1 `GET /api/state` (empty archive)

```json
{"collections":[],"config":{ ... },"items":[],"sqliteAvailable":true,
 "stats":{"artistTags":[],"artists":[],"characterTags":[],"collections":[],
          "contentRatings":{"explicit":0,"safe":0,"suggestive":0},
          "copyrightTags":[],"fandoms":[],"favorites":0,"generalTags":[],
          "tags":[],"total":0,"videos":0},"wiki":[]}
```

`stats` fields (from `src/stats.rs`): `total`, `favorites`, `videos`,
`contentRatings:{safe,suggestive,explicit}`, `fandoms`, `artists`,
`tags`, `artistTags`, `copyrightTags`, `characterTags`, `generalTags`,
`collections` — each list entry is `{name,total}` (tags add `category`).

### 5.2 Item schema (from `POST /api/import`; `phash` appears in `/api/state`)

```json
{"addedAt":"2026-12-13T07:55:44.894Z","artist":"TestArtist",
 "collectionIds":[],"contentRating":"safe","date":"2026-12-13T07:55:44.894Z",
 "fandom":"TestFandom","favorite":false,"filename":"probe.png",
 "hash":"c414cd0e204de974f73753c7e28d7638e7b3691bb8b1a2bab6b25bb7fed7ce77",
 "height":1,"id":"3410b82e-43ad-4ea8-a1c1-a69edf2e5b0d","kind":"image",
 "mime":"image/png","note":"","path":"TestFandom/TestArtist/probe.png",
 "phash":"0000000000000000","rating":0,"size":70,
 "sourceAuthor":"","sourceHandle":"","sourcePath":"","sourceText":"","sourceUrl":"",
 "tags":["probe","test"],"title":"probe","width":1}
```

`import` response: `{"duplicate":false,"item":{...},"ok":true}`.

### 5.3 Config schema (`config.json`, also returned by `/api/state` and PUT `/api/config`)

```json
{"archiveRoot":"...","backend":"json","defaultArtist":"Unknown",
 "defaultContentRating":"safe","defaultFandom":"Unsorted",
 "duplicateHandling":"skip","organizeTemplate":"{fandom}/{artist}/{filename}",
 "saucenaoApiKey":"","sourceFolders":[],"tagCategories":{}}
```

`backend` is `json` or `sqlite`; switching migrates existing data. Empty values
fall back to `archive`, `{fandom}/{artist}/{filename}`, `Unsorted`, `Unknown`,
`safe`, `json`.

### 5.4 Wiki entry schema (auto-created on import, from `/api/state`)

```json
{"aliases":[],"auto":true,"avatarUrl":"","createdAt":"...","id":"<uuid>",
 "image":"","imageSource":"","implications":[],"links":[],"name":"TestArtist",
 "notes":"","total":1,"type":"artist","updatedAt":"..."}
```

Types: `artist`, `copyright`, `character`, `general` (the browser UI labels `copyright`
as **Series**; there is no stored `series` token — `src/models.rs:18`, `public/app.js:13`).
`GET /api/wiki/{id}` wraps this as `{"entry":{...entry,total},"items":[item,...]}`.

### 5.5 Collection schema

```json
{"collection":{"createdAt":"2026-12-13T07:56:01.330Z","description":"",
               "id":"c37ecfa6-5905-4f6c-8225-a295d3372e43",
               "name":"ProbeCollection"},"ok":true}
```

### 5.6 Other verified exact responses

```
GET  /api/browse                      -> 200 {"current":"","dirs":[{"name":"C:\\","path":"C:\\"},...],"files":[],"parent":null}
GET  /api/backups                     -> 200 {"backups":[]}
GET  /api/backup                      -> 200 pretty JSON { "collections": [], "items": [], "wiki": [] }
GET  /api/duplicates                  -> 200 {"exact":[],"missing":0,"near":[]}
GET  /api/downloader                  -> 200 {"galleryDl":{"found":false},"ok":true,"ytDlp":{"found":false}}
POST /api/bulk {}                     -> 200 {"changed":0,"ok":true}
POST /api/duplicates/scan             -> 200 {"failed":0,"missing":0,"ok":true,"scanned":0}
POST /api/reorganize                  -> 200 {"errors":[],"moved":0,"ok":true}
POST /api/rename (dryRun)             -> 200 {"dryRun":true,"failed":0,"ok":true,"plans":[...],"renamed":0,"unchanged":1}
PATCH /api/items/{id} {"rating":1}    -> 200 {"item":{...,"rating":1,...},"moved":false,"ok":true}
POST /api/favorite {"id":..,"value":true} -> 200 {"item":{...,"favorite":true,...},"ok":true}
GET  /danbooru/v1/posts.json?tags=nonexistenttag -> 200 []
GET  /danbooru/v1/posts/abc.json     -> 400 {"error":"Invalid post id"}
GET  /danbooru/v1/posts/1.json       -> 404 {"error":"Post not found"}
GET  /thumb/<real id>                -> 200 image/jpeg (generated 1x1 JPEG, 631 bytes)
GET  /media/TestFandom/TestArtist/probe.png -> 200 image/png, 70 bytes, Accept-Ranges: bytes
GET  / -> 200 text/html (5991 bytes) after copying public/ next to the exe
GET  /nonexistent-probe -> 404 {"error":"Not found"}
GET  /api/foo          -> 404 {"error":"Unknown endpoint"}
GET  /danbooru/v1/posts.json with OPTIONS -> 405 {"error":"Method not allowed"}, Allow: GET
```

---

## 6. Strings found in the binary (context)

Embedded application module paths (the exact Rust source modules):
`src\main.rs`, `src\router.rs`, `src\routes_misc.rs`, `src\http.rs`,
`src\serve.rs`, `src\media.rs`, `src\store.rs`, `src\remote.rs`,
`src\danbooru.rs`, `src\stats.rs`, `src\paths.rs`, `src\jsutil.rs`,
`src\normalize.rs`, `src\search.rs`, `src\wiki_core.rs`, `src\wiki_images.rs`.

Route-like strings: `/api/link/import`, `/api/link/preview`,
`/api/import-folder`, `/api/tags/category`, `/api/collections`,
`/api/collections/`, `/api/collection-`, `/api/find-source`,
`/api/duplicates/data`, `/api/import-meta`, `/danbooru/v1/posts.json`,
`/danbooru/v1/posts`, `/media/`, `/thumb/`, `/wiki-images`, `/backups`,
`/config`, `/api/wiki...`, `/api/stats...`, `/api/import...`,
`/api/downloader`, `/api/browse...`, `/api/bulk...`, `/api/favorites...`,
`/api/reorganize`, `/api/rename`, `/api/backups`, `/api/backup`,
`/api/reveal`, `/api/items/`.

Field-name strings include: for items — `id`, `filename`, `path`, `title`,
`fandom`, `artist`, `tags`, `rating`, `favorite`, `contentRating`, `date`,
`addedAt`, `size`, `width`, `height`, `mime`, `kind`, `hash`, `phash`, `note`,
`sourceUrl`, `sourcePath`, `sourceHandle`, `sourceAuthor`, `sourceText`,
`source`, `collectionIds`; for wiki — `id`, `url`, `label`, `name`, `type`,
`aliases`, `links`, `implications`, `notes`, `auto`, `image`, `imageSource`,
`avatarUrl`, `createdAt`, `updatedAt`, `total`; for stats — `total`, `data`,
`headers`, `similarity`, `thumbnail`, `index`, `index_name`, `title`,
`jp_name`, `artist`, `member_name`, `creator`, `twitter`, `source`,
`character`, `ext`; Danbooru — `tags`, `created_at`, `rating`, `score`,
`source`, `is_favorited`, `status`, `change_seq`, `url`, `ext`, `seq`; plus
`keepId`, `keepReason`, `results_found`, `setContentRating`, `collection-items`,
`scan`, `app`, `version`, `exportedAt`.

Other startup/runtime strings (historical probe build): `0.0.0.0`, `PORT`, `MOBILIS Dashboard`,
`Open:  http://localhost:`, `Files: `, `Items: `,
`ffmpeg not found ...`, `Method not allowed`, `application/json; charset=utf-8`,
`Allow`, `GET`, `Invalid post id`, `Post not found`, `Invalid limit`,
`Invalid page`, `Bad path`, `Forbidden`, `Content-Range`, `bytes */`,
`Accept-Ranges`, `no-cache`, `Not found`, `Server error`.

> Current builds additionally embed `127.0.0.1`, `MOBILIS_HOST` and the bare `MOBILIS`
> banner; the probe's `0.0.0.0` and `MOBILIS Dashboard` strings are superseded (§9).

---

## 7. Caveats and discrepancies

1. **Range requests (superseded 2026-12-14).** `src/serve.rs` (remote `main`) implements
   single-range `206 Partial Content` with `Content-Range`, but the probe exe answered
   `200 OK` with the full 70-byte body for `Range: bytes=0-9` (verified with curl and .NET
   HttpClient; the header was definitely sent). That exe also advertised
   `Accept-Ranges: bytes`. The `200` was a build/revision difference: current
   `src/serve.rs:151-198` returns `206 Partial Content`, `Content-Range: bytes <start>-<end>/<size>`,
   `Accept-Ranges: bytes`, and `416` with `Content-Range: bytes */<size>` for an invalid
   range. Treat the current source and a current build as authoritative — see §9.
2. **Local vs remote checkout.** The local `C:\MOBILIS` working tree is at
   `b0215fe` (Node `server.js`, no `Cargo.toml`). The Rust source is on remote
   `main` at `7888d2e`. Fetching it into a separate Temp bare repo is safe; do
   not merge into the working tree without deciding to migrate.
3. **No GET item detail.** Use `GET /api/state` (with filters) and
   `GET /api/wiki/{id}` for detail views; `/api/items/{id}` supports only
   PATCH/PUT/DELETE.
4. **`/api/config` is PUT**, not POST. `/api/tags/category` is PUT.
   Collections are POST (create) / PATCH / DELETE.
5. The probe copied `public/` into the isolated directory to test static
   serving; the real `C:\MOBILIS\public` was read but never modified.
6. The temporary probe process (PID 16280) was terminated after data
   collection; no other process was killed.

---

## 8. Recommended next steps for a native Rust GUI

* Easiest integration: talk HTTP to `mobilis.exe` on port 8787 (or a chosen
  `PORT`) using the table in §4; the GUI only needs `GET /api/state`, the
  mutation endpoints, and `/media/`, `/thumb/`. Current builds bind `127.0.0.1`
  (set `MOBILIS_HOST` only if you intentionally need another interface); there
  is no authentication, so do not expose the API to a network. See §9.
* If replacing the exe: clone remote `main` commit `7888d2e`, reuse
  `src/router.rs` dispatch verbatim (it is a faithful port of `server.js`), and
  keep the response shapes in §5 for frontend compatibility.
* For a native desktop shell, ship `public/` in the **app root** (the directory
  `paths::root()` discovers from the exe by walking up to the nearest ancestor
  with `config.json` or `public/index.html`) so `/` serves the existing
  dashboard if you keep the HTTP layer. A plain working-directory-relative
  `./public` copy is no longer enough — see §9.

---

## 9. Current behavior (post-probe, verified against `src/` on 2026-12-14)

This section records behavior added or changed after the 2026-12-13 probe in
`ce11250` / `4778091` and later commits. It supersedes the conflicting details
in §1–§8 above; the probe transcript is retained only as a historical record.

| Topic | Current behavior | Code |
|---|---|---|
| Bind address | The server binds **`127.0.0.1`** by default. Set the **`MOBILIS_HOST`** environment variable to override the host (e.g. `MOBILIS_HOST=0.0.0.0`); `PORT` still overrides the port (default 8787). There is no authentication on the API, so the loopback default is deliberate — only opt into another address on a trusted network. | `src/main.rs:151-154` |
| Startup banner | `  MOBILIS` (not `MOBILIS Dashboard`), followed by `Open:`, `Files:`, `Items:` and `Video thumbs:` lines. | `src/main.rs:156-169` |
| Static UI | `public/` is resolved from the exe-root app root via `paths::public_dir()`, never from the process working directory. `paths::root()` walks **up** from the exe to the nearest ancestor containing `config.json` or `public/index.html`, so a `target\release\mobilis.exe` normally resolves to `C:\MOBILIS`. | `src/paths.rs:12-49`, `src/serve.rs:60` |
| Media range responses | `GET /media/<path>` with a valid `Range: bytes=a-b` returns **206 Partial Content** with `Content-Range`, `Accept-Ranges: bytes` and the sliced body; an unsatisfiable range returns `416` with `Content-Range: bytes */<size>`. The probe's `200 OK` came from an older build. | `src/serve.rs:151-198` |
| Host / Origin guard | Incoming requests are checked against a loopback/IP-only Host allow-list and a same-origin check (defense against DNS rebinding and cross-site requests). Keep `Host` as `localhost`/an IP literal when probing a non-loopback `MOBILIS_HOST`. | `src/router.rs:139-159`, `src/router.rs:245-254` |
| Native keyboard shortcuts | In the egui window, `/` (when not typing) or Ctrl/Cmd+F focuses the search box; `Esc` clears all active filters (it does not close a dialog); J/K and the arrow keys move the grid selection. The detail-view `F`/`E`/`Delete` keys and the dialog-closing `Esc` are browser-only. | `src/desktop_ui.rs:1071-1126` |
| Corrupt-file quarantine | If `data/archive.json` (or another state file) exists but cannot be parsed at load, it is renamed to `<name>.corrupt-<stamp>` instead of being silently overwritten with empty state on the next save. | `src/store.rs:86-118` |
| Thumbnails & dHash | Generated natively in `src/media.rs` with the `image` crate — longest-side 400 px, JPEG quality 82, 9x8 dHash — in memory. The old `scripts/*.ps1` files were removed in `7888d2e`; there are no transient `data/phash/<id>.hash` files. | `src/media.rs:9-13`, `src/media.rs:193-229`, `src/media.rs:307-349` |
