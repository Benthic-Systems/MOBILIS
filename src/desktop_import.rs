//! Synchronous import logic for the native desktop window.
//!
//! This is a thin, blocking port of `routes_misc::import_folder` (POST
//! /api/import-folder). The GUI owns the `Db` directly (there is no `AppState`,
//! Tokio runtime or HTTP body to read), so every helper here takes `&Db` /
//! `&mut Db` and uses only `std::fs` plus the very same backend helpers the
//! server uses. No on-disk schema is redefined.
//!
//! Known gap: this module does not compute perceptual hashes. The server
//! queues those through `media::queue_phashes`, which needs an `AppState` and a
//! Tokio runtime; imported items keep `phash: None`. Image thumbnails are
//! generated synchronously via `media::write_image_thumb`; videos still need
//! ffmpeg through the server queue.

use std::sync::atomic::{AtomicBool, Ordering};
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use crate::models::MEDIA_EXT;
use crate::normalize::{make_item, normalize_meta};
use crate::paths::{
    data_file, js_extname, long_path, relative_path_for, resolve_archive_root, safe_segment,
    unique_destination, validate_import_destination,
};
use crate::remote::{file_stem, meta_from_normalized, sha256_hex};
use crate::state::Db;
use crate::store::{
    file_name_to_string, rotate_backup, save_config, sqlite_write_all, state_payload, write_json,
};
use crate::wiki_core::{basename, ensure_wiki_for_item};

/// Metadata collected by the native import dialog.
///
/// An empty string means "not supplied": the folder-inferred series / artist
/// (or the configured defaults inside `normalize_meta`) then take over, just
/// like an omitted field in the HTTP handler's JSON body.
#[derive(Clone, Debug, Default)]
pub struct ImportMeta {
    pub fandom: String,
    pub artist: String,
    pub tags: String,
    pub content_rating: String,
    pub note: String,
}

/// Outcome of one [`import_files`] call. Counts are per input file; `errors`
/// holds one `"<path>: <reason>"` string per failed file (the HTTP route
/// returns `{ "file": ..., "error": ... }` objects instead).
#[derive(Clone, Debug, Default)]
pub struct ImportReport {
    pub imported: usize,
    pub duplicates: usize,
    pub skipped: usize,
    pub errors: Vec<String>,
}

/// Per-file result, kept private so the public surface stays a simple report.
enum Outcome {
    Imported,
    Duplicate,
    Skipped,
}

/// Synchronous `scanMediaFolder` (server.js L1040-1049) for the desktop app.
///
/// Only files whose extension is in `MEDIA_EXT` are returned; the extension
/// check is case-insensitive. Recursion is capped at depth 10, matching
/// `remote::scan_media_folder`, and unreadable directories are skipped so a
/// single bad folder cannot abort a whole dialog. The result is sorted by path
/// so repeated scans of an unchanged folder always yield the same order.
pub fn scan_folder(path: &Path, recursive: bool) -> Vec<PathBuf> {
    fn walk(dir: &Path, recursive: bool, depth: usize, out: &mut Vec<PathBuf>) {
        if depth > 10 {
            return;
        }
        let entries = match std::fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(_) => return,
        };
        for entry in entries.flatten() {
            let full = entry.path();
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => {
                    if recursive {
                        walk(&full, recursive, depth + 1, out);
                    }
                }
                Ok(_) => {
                    // A lossy U+FFFD name would be stored as a path that can
                    // never be reopened later; skip the entry and keep scanning.
                    let name = match file_name_to_string(entry.file_name().as_os_str()) {
                        Ok(name) => name,
                        Err(_) => continue,
                    };
                    if MEDIA_EXT.contains(&js_extname(&name).to_lowercase().as_str()) {
                        out.push(full);
                    }
                }
                Err(_) => {}
            }
        }
    }

    let mut files = Vec::new();
    walk(path, recursive, 0, &mut files);
    files.sort();
    files
}

/// Import already-present media files into `db`, mirroring
/// `routes_misc::import_folder` (POST /api/import-folder).
///
/// The caller owns the window's `Db` and the dialog inputs, so no `AppState`,
/// Tokio runtime or HTTP parsing is involved. Nothing is written back to disk
/// here: call [`save_archive`] (or the GUI's own `save`) afterwards.
///
/// `source_root` is the folder the user picked. When it is `Some`, a file at
/// least two directory levels below it contributes `segments[0]` as the
/// fandom/series and `segments[1]` as the artist; a file directly in the
/// picked folder falls back to the folder name for the series. This matches
/// the route, which uses `segments.len() >= 2` for *both* fields.
///
/// A single config-dirty flag is shared by the whole batch (both the direct
/// `normalize_meta` call and the one inside `make_item` report through it)
/// and flushed once at the end, like `store::save_data` does.
pub fn import_files(
    db: &mut Db,
    source_root: Option<&Path>,
    files: &[PathBuf],
    meta: &ImportMeta,
) -> ImportReport {
    let mut report = ImportReport::default();
    let root = resolve_archive_root(&db.config);
    let dirty = AtomicBool::new(false);

    for file in files {
        // Per-file try/catch in server.js: a failure is recorded, never thrown.
        let file_string = file.to_string_lossy().to_string();
        let outcome = import_one(db, source_root, &root, file, &file_string, meta, &dirty);
        match outcome {
            Ok(Outcome::Imported) => report.imported += 1,
            Ok(Outcome::Duplicate) => report.duplicates += 1,
            Ok(Outcome::Skipped) => report.skipped += 1,
            Err(message) => report.errors.push(format!("{}: {}", file_string, message)),
        }
    }

    if dirty.load(Ordering::Relaxed) {
        if let Err(message) = save_config(&db.config) {
            report
                .errors
                .push(format!("Could not save config: {}", message));
        }
    }
    report
}

fn import_one(
    db: &mut Db,
    source_root: Option<&Path>,
    root: &Path,
    file: &Path,
    file_string: &str,
    meta: &ImportMeta,
    dirty: &AtomicBool,
) -> Result<Outcome, String> {
    if db.items.iter().any(|item| item.sourcePath == file_string) {
        return Ok(Outcome::Skipped);
    }
    let content = std::fs::read(long_path(file)).map_err(|error| error.to_string())?;
    let hash = sha256_hex(&content);
    if db.config.duplicateHandling == Value::String("skip".to_string())
        && db.items.iter().any(|item| item.hash == hash)
    {
        return Ok(Outcome::Duplicate);
    }

    // segments = path.relative(source, path.dirname(file)).split(path.sep).filter(Boolean)
    let segments: Vec<String> = match source_root {
        Some(source) => file
            .parent()
            .and_then(|parent| parent.strip_prefix(source).ok())
            .map(|rel| {
                rel.components()
                    .map(|component| component.as_os_str().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default(),
        None => Vec::new(),
    };
    let series_from_folder = if segments.len() >= 2 {
        segments[0].clone()
    } else {
        match source_root {
            Some(source) => {
                let source_string = source.to_string_lossy();
                basename(&source_string).to_string()
            }
            None => String::new(),
        }
    };
    let artist_from_folder = if segments.len() >= 2 {
        segments[1].clone()
    } else {
        String::new()
    };

    let filename = safe_segment(basename(file_string), "untitled");
    let filename = if filename.is_empty() {
        "untitled".to_string()
    } else {
        filename
    };

    // Same meta_input shape as POST /api/import: the title defaults to the
    // file stem, tags arrive as a comma-separated string, and an empty
    // contentRating is Null so normalize_meta applies the configured default.
    let meta_input = json!({
        "title": file_stem(&filename),
        "fandom": if meta.fandom.is_empty() { Value::Null } else { Value::String(meta.fandom.clone()) },
        "artist": if meta.artist.is_empty() { Value::Null } else { Value::String(meta.artist.clone()) },
        "tags": meta.tags.split(',').collect::<Vec<&str>>(),
        "rating": Value::Null,
        "favorite": false,
        "note": if meta.note.is_empty() { Value::Null } else { Value::String(meta.note.clone()) },
        "contentRating": if meta.content_rating.is_empty() { Value::Null } else { Value::String(meta.content_rating.clone()) },
    });
    let normalized = normalize_meta(&meta_input, &mut db.config, dirty);
    let mut meta_value = meta_from_normalized(&normalized);
    if let Some(map) = meta_value.as_object_mut() {
        if normalized.title.is_empty() {
            map.insert("title".to_string(), json!(file_stem(&filename)));
        }
        if normalized.fandom.is_empty() {
            map.insert("fandom".to_string(), json!(series_from_folder));
        }
        if normalized.artist.is_empty() {
            map.insert("artist".to_string(), json!(artist_from_folder));
        }
    }

    let full = unique_destination(root, &relative_path_for(&meta_value, &filename, &db.config))?;
    // Validate the final, possibly suffixed destination before touching disk.
    validate_import_destination(root, &full)?;
    if let Some(parent) = full.parent() {
        std::fs::create_dir_all(long_path(parent)).map_err(|error| error.to_string())?;
    }
    let file_stat = std::fs::metadata(long_path(file)).map_err(|error| error.to_string())?;
    // The source stays put: copy, never rename (import_folder with move=false).
    // Extended-length paths are used at the filesystem boundary only; `full`
    // itself stays clean for the item record.
    std::fs::copy(long_path(file), long_path(&full)).map_err(|error| error.to_string())?;

    let mut extra = Map::new();
    extra.insert("size".to_string(), Value::Number(file_stat.len().into()));
    // sourcePath is the key the skip check uses on later imports, so it must
    // be stored even though the size+hash pair is the minimum extra payload.
    extra.insert(
        "sourcePath".to_string(),
        Value::String(file_string.to_string()),
    );
    extra.insert("hash".to_string(), Value::String(hash));

    let item = make_item(
        &meta_value,
        &filename,
        &full,
        root,
        &extra,
        &mut db.config,
        dirty,
    );
    // Fill the thumbnail cache synchronously so the new item shows up in the
    // window right away (videos still need ffmpeg + the async server queue).
    if item.kind != "video" && !item.mime.starts_with("video/") {
        let thumb = crate::paths::thumb_dir().join(format!("{}.jpg", item.id));
        crate::media::write_image_thumb(&full, &thumb);
    }
    db.items.insert(0, item);
    ensure_wiki_for_item(db, &meta_value, &json!({}));
    Ok(Outcome::Imported)
}

/// Outcome of importing one already-downloaded file.
pub enum ImportOutcome {
    Imported,
    Duplicate,
}

/// Source metadata stored on items imported from a link.
pub struct SourceInfo {
    pub source_url: String,
    pub handle: String,
    pub author: String,
    pub text: String,
}

/// Import one downloaded file (Link import) from memory.
///
/// Mirrors the per-image loop of the server's `POST /api/link-import`: hash and
/// duplicate check, normalized metadata, unique destination, thumbnail, item
/// record and the matching wiki stub. The caller saves the archive afterwards.
pub fn import_buffer(
    db: &mut Db,
    filename: &str,
    buffer: &[u8],
    meta: &ImportMeta,
    source: &SourceInfo,
) -> Result<ImportOutcome, String> {
    let root = resolve_archive_root(&db.config);
    let dirty = AtomicBool::new(false);

    let hash = sha256_hex(buffer);
    if db.config.duplicateHandling == Value::String("skip".to_string())
        && db.items.iter().any(|item| item.hash == hash)
    {
        return Ok(ImportOutcome::Duplicate);
    }

    let filename = safe_segment(filename, "untitled");
    let filename = if filename.is_empty() {
        "untitled".to_string()
    } else {
        filename
    };

    let meta_input = json!({
        "title": file_stem(&filename),
        "fandom": if meta.fandom.is_empty() { Value::Null } else { Value::String(meta.fandom.clone()) },
        "artist": if meta.artist.is_empty() { Value::Null } else { Value::String(meta.artist.clone()) },
        "tags": meta.tags.split(',').collect::<Vec<&str>>(),
        "rating": Value::Null,
        "favorite": false,
        "note": if meta.note.is_empty() { Value::Null } else { Value::String(meta.note.clone()) },
        "contentRating": if meta.content_rating.is_empty() { Value::Null } else { Value::String(meta.content_rating.clone()) },
    });
    let normalized = normalize_meta(&meta_input, &mut db.config, &dirty);
    let meta_value = meta_from_normalized(&normalized);

    let full = unique_destination(&root, &relative_path_for(&meta_value, &filename, &db.config))?;
    validate_import_destination(&root, &full)?;
    if let Some(parent) = full.parent() {
        std::fs::create_dir_all(long_path(parent)).map_err(|error| error.to_string())?;
    }
    std::fs::write(long_path(&full), buffer).map_err(|error| error.to_string())?;

    let mut extra = Map::new();
    extra.insert("size".to_string(), Value::Number(buffer.len().into()));
    extra.insert("hash".to_string(), Value::String(hash));
    extra.insert(
        "sourceUrl".to_string(),
        Value::String(source.source_url.clone()),
    );
    extra.insert(
        "sourceHandle".to_string(),
        Value::String(source.handle.clone()),
    );
    extra.insert(
        "sourceAuthor".to_string(),
        Value::String(source.author.clone()),
    );
    extra.insert(
        "sourceText".to_string(),
        Value::String(crate::jsutil::js_slice(&source.text, 2000).to_string()),
    );

    let item = make_item(
        &meta_value,
        &filename,
        &full,
        &root,
        &extra,
        &mut db.config,
        &dirty,
    );
    if item.kind != "video" && !item.mime.starts_with("video/") {
        let thumb = crate::paths::thumb_dir().join(format!("{}.jpg", item.id));
        crate::media::write_image_thumb(&full, &thumb);
    }
    db.items.insert(0, item);
    let mut wiki_extra = Map::new();
    wiki_extra.insert(
        "sourceUrl".to_string(),
        Value::String(source.source_url.clone()),
    );
    wiki_extra.insert(
        "sourceHandle".to_string(),
        Value::String(source.handle.clone()),
    );
    wiki_extra.insert(
        "sourceAuthor".to_string(),
        Value::String(source.author.clone()),
    );
    ensure_wiki_for_item(db, &meta_value, &Value::Object(wiki_extra));

    if dirty.load(Ordering::Relaxed) {
        let _ = save_config(&db.config);
    }
    Ok(ImportOutcome::Imported)
}

/// Persist the window's in-memory archive with the same synchronous
/// primitives `desktop_ui::save` uses (it deliberately avoids the async
/// `store::save_data`).
///
/// A rolling backup is rotated first, then whichever backend the config
/// selects is written. Config changes are not flushed here: [`import_files`]
/// does that when normalization marked the config dirty.
pub fn save_archive(db: &Db) -> Result<(), String> {
    rotate_backup(&db.items, &db.collections, &db.wiki);
    if db.config.backend == "sqlite" {
        sqlite_write_all(&db.items, &db.collections, &db.wiki)
    } else {
        let payload = state_payload(&db.items, &db.collections, &db.wiki);
        write_json(&data_file(), &payload).map_err(|error| error.to_string())
    }
}
