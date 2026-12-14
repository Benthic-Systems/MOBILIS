//! Synchronous data layer for file operations in the native desktop window.
//!
//! Ports `routes_misc::reorganize` (POST /api/reorganize) and
//! `routes_misc::rename` (POST /api/rename — preview and apply) for the egui
//! UI, which owns the `Db` directly: there is no `AppState`, Tokio runtime or
//! HTTP body here. Only `std::fs` and the existing `paths` helpers are used, so
//! no on-disk schema is redefined.
//!
//! Every move is best-effort per item: failures land in the returned
//! [`FileReport`] and the item's original `path` is left untouched. Media is
//! never deleted as a cleanup step, and persistence is deliberately left to
//! the caller (for example `desktop_import::save_archive`).

use std::collections::HashSet;
use std::path::Path;

use serde_json::{Map, Value};

use crate::models::Item;
use crate::paths::{
    from_stored_path, js_extname, relative_path_for, resolve_archive_root, safe_segment,
    tokens_for, to_stored_path, unique_destination, Tokens,
};
use crate::state::Db;

/// Outcome of a file operation over a whole archive.
///
/// `moved` counts successful moves/renames, `unchanged` counts items already
/// at their target, and `errors` holds one `"<item>: <reason>"` string per
/// failed item. An item that failed is never modified in `Db`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileReport {
    /// Files successfully moved or renamed on disk.
    pub moved: usize,
    /// Items whose record and file were already at the requested destination.
    pub unchanged: usize,
    /// Human-readable failures, one per item.
    pub errors: Vec<String>,
}

/// Move every archived file to the folder layout described by
/// `config.organizeTemplate`, mirroring `routes_misc::reorganize`.
///
/// The metadata `Value` handed to [`relative_path_for`] is produced exactly as
/// in the server route — `serde_json::to_value(item)` — so the same
/// `{fandom}/{artist}/{filename}` tokens (including the `extra` fields) are
/// available. A file already at its desired stored path counts as unchanged;
/// a missing file counts as an error (the route skips it silently, but the
/// native UI reports it). Name clashes are resolved by
/// [`unique_destination`], which appends `-1`, `-2`, …; the item's `filename`
/// is updated alongside `path` so the record keeps matching the file on disk.
///
/// Nothing is persisted here — call `desktop_import::save_archive` afterwards.
pub fn reorganize(db: &mut Db) -> FileReport {
    let mut report = FileReport::default();
    let root = resolve_archive_root(&db.config);

    for index in 0..db.items.len() {
        let item_value = serde_json::to_value(&db.items[index]).unwrap_or(Value::Object(Map::new()));
        let desired_rel = relative_path_for(&item_value, &db.items[index].filename, &db.config);

        // Same first check as the route: an item already at its destination is
        // left alone even if its file happens to be missing.
        if desired_rel == db.items[index].path {
            report.unchanged += 1;
            continue;
        }

        let old_full = match from_stored_path(&root, &db.items[index].path) {
            Ok(full) => full,
            Err(message) => {
                report
                    .errors
                    .push(format!("{}: {}", item_label(&db.items[index]), message));
                continue;
            }
        };
        if !old_full.exists() {
            report.errors.push(format!(
                "{}: file missing on disk",
                item_label(&db.items[index])
            ));
            continue;
        }
        let new_full = match unique_destination(&root, &desired_rel) {
            Ok(full) => full,
            Err(message) => {
                report
                    .errors
                    .push(format!("{}: {}", item_label(&db.items[index]), message));
                continue;
            }
        };

        if let Err(message) = move_file(&old_full, &new_full) {
            report
                .errors
                .push(format!("{}: {}", item_label(&db.items[index]), message));
            continue;
        }

        db.items[index].path = to_stored_path(&root, &new_full);
        if let Some(name) = new_full.file_name() {
            db.items[index].filename = name.to_string_lossy().to_string();
        }
        report.moved += 1;
    }

    report
}

/// One planned bulk rename, as shown by the native preview panel.
///
/// `old_name` / `new_name` are the filenames before and after the rename.
/// `error` is `Some` for rows the server would reject (missing item, missing
/// file, invalid stored path); such rows are ignored by [`rename_apply`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenameRow {
    /// Id of the item this row belongs to.
    pub id: String,
    /// Current filename of the item.
    pub old_name: String,
    /// Filename the item would have after the rename.
    pub new_name: String,
    /// Why the rename cannot proceed, if anything is wrong.
    pub error: Option<String>,
}

/// Compute the bulk-rename preview without touching disk, mirroring the
/// `dryRun: true` branch of `routes_misc::rename`.
///
/// Every item in `db` is planned. Tokens come from [`tokens_for`] with the
/// same metadata `Value` the route uses; `{id}` is supplied from the item id,
/// and unknown `{keys}` are left literal. Only the last path segment of the
/// rendered template becomes the filename, an extension is appended when the
/// template omits one, and clashes get `-1`, `-2`, … suffixes (both for
/// existing files and for earlier rows in this same preview), matching the
/// hint in `public/app.js`. An item whose rendered name equals its current
/// filename produces a row with `error: None` and identical old/new names;
/// [`rename_apply`] counts those as unchanged.
pub fn rename_preview(db: &Db, template: &str) -> Vec<RenameRow> {
    let template = template.trim();
    let root = resolve_archive_root(&db.config);
    let mut rows = Vec::with_capacity(db.items.len());
    // Keys are lowercased absolute target paths, like the server's `claimed`.
    let mut claimed: HashSet<String> = HashSet::new();

    for item in &db.items {
        if template.is_empty() {
            rows.push(RenameRow {
                id: item.id.clone(),
                old_name: item.filename.clone(),
                new_name: String::new(),
                error: Some("A filename template is required".to_string()),
            });
            continue;
        }

        let item_value = serde_json::to_value(item).unwrap_or(Value::Object(Map::new()));
        let tokens = tokens_for(&item_value, &item.filename, &db.config);
        let rendered = apply_template(template, &tokens, &item.id);

        // app.js: name.split(/[\\/]/).pop() — folders in a template are ignored.
        let last = rendered.split(['/', '\\']).next_back().unwrap_or("");
        let mut name = safe_segment(last, "");
        if name.is_empty() {
            name = item.filename.clone();
        }
        if js_extname(&name).is_empty() {
            name.push('.');
            name.push_str(&tokens.ext);
        }

        if name == item.filename {
            rows.push(RenameRow {
                id: item.id.clone(),
                old_name: item.filename.clone(),
                new_name: name,
                error: None,
            });
            continue;
        }

        let old_full = match from_stored_path(&root, &item.path) {
            Ok(full) => full,
            Err(_) => {
                rows.push(RenameRow {
                    id: item.id.clone(),
                    old_name: item.filename.clone(),
                    new_name: name,
                    error: Some("Stored path is invalid".to_string()),
                });
                continue;
            }
        };
        if !old_full.exists() {
            rows.push(RenameRow {
                id: item.id.clone(),
                old_name: item.filename.clone(),
                new_name: name,
                error: Some("File missing on disk".to_string()),
            });
            continue;
        }

        let dir = old_full.parent().map(Path::to_path_buf).unwrap_or_default();
        let ext = js_extname(&name);
        // `name.slice(0, -ext.length)` from the route; -0 means "" in JS.
        let base = if ext.is_empty() {
            String::new()
        } else {
            name[..name.len() - ext.len()].to_string()
        };
        let mut target = dir.join(&name);
        let mut suffix = 1usize;
        while (target.exists() || claimed.contains(&target.to_string_lossy().to_lowercase()))
            && suffix <= 100_000
        {
            target = dir.join(format!("{}-{}{}", base, suffix, ext));
            suffix += 1;
        }
        if suffix > 100_000 {
            rows.push(RenameRow {
                id: item.id.clone(),
                old_name: item.filename.clone(),
                new_name: name,
                error: Some("Could not find a free filename".to_string()),
            });
            continue;
        }

        let filename = target
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_default();
        claimed.insert(target.to_string_lossy().to_lowercase());
        rows.push(RenameRow {
            id: item.id.clone(),
            old_name: item.filename.clone(),
            new_name: filename,
            error: None,
        });
    }

    rows
}

/// Apply a preview produced by [`rename_preview`], mirroring the `dryRun:
/// false` branch of `routes_misc::rename`.
///
/// Rows carrying an `error` are skipped, as are ids that no longer exist.
/// Duplicate ids are applied once. A conflicting destination is reported as
/// an error rather than overwritten, so no existing media is destroyed. Rows
/// whose target equals the current file count as unchanged. Nothing is
/// persisted here — call `desktop_import::save_archive` afterwards.
pub fn rename_apply(db: &mut Db, rows: &[RenameRow]) -> FileReport {
    let mut report = FileReport::default();
    if rows.is_empty() {
        return report;
    }
    let root = resolve_archive_root(&db.config);
    let mut seen: HashSet<&str> = HashSet::new();

    for row in rows {
        if row.error.is_some() || !seen.insert(row.id.as_str()) {
            continue;
        }
        let index = match db.items.iter().position(|item| item.id == row.id) {
            Some(index) => index,
            None => {
                report.errors.push(format!("{}: Item not found", row.id));
                continue;
            }
        };
        // A RenameRow always comes from `rename_preview` (safe_segment has
        // already sanitised the name), but stay defensive for hand-built rows.
        if row.new_name.is_empty()
            || row.new_name == "."
            || row.new_name == ".."
            || row.new_name.contains('/')
            || row.new_name.contains('\\')
        {
            report.errors.push(format!(
                "{}: Invalid filename",
                item_label(&db.items[index])
            ));
            continue;
        }

        let old_full = match from_stored_path(&root, &db.items[index].path) {
            Ok(full) => full,
            Err(message) => {
                report
                    .errors
                    .push(format!("{}: {}", item_label(&db.items[index]), message));
                continue;
            }
        };
        if !old_full.exists() {
            report.errors.push(format!(
                "{}: file missing on disk",
                item_label(&db.items[index])
            ));
            continue;
        }
        // Files stay in their current folder, exactly as the route does.
        let target = old_full.with_file_name(&row.new_name);
        if target == old_full {
            report.unchanged += 1;
            continue;
        }
        if target.exists() {
            report.errors.push(format!(
                "{}: destination already exists",
                item_label(&db.items[index])
            ));
            continue;
        }

        if let Err(message) = move_file(&old_full, &target) {
            report
                .errors
                .push(format!("{}: {}", item_label(&db.items[index]), message));
            continue;
        }
        db.items[index].path = to_stored_path(&root, &target);
        db.items[index].filename = row.new_name.clone();
        report.moved += 1;
    }

    report
}

/// Render a filename template with the hand-rolled `{key}` substitution used
/// by `routes_misc::rename` (no regex crate is needed). Unknown keys stay
/// literal, and a malformed `{` is preserved verbatim.
fn apply_template(template: &str, tokens: &Tokens, id: &str) -> String {
    let mut name = String::with_capacity(template.len());
    let mut search_from = 0usize;
    while let Some(rel) = template[search_from..].find('{') {
        let start = search_from + rel;
        name.push_str(&template[search_from..start]);
        let after = &template[start + 1..];
        let key_end = after
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(after.len());
        let key = &after[..key_end];
        if !key.is_empty() && after[key_end..].starts_with('}') {
            let value = if key == "id" {
                Some(id.to_string())
            } else {
                token_value(tokens, key)
            };
            match value {
                Some(value) => name.push_str(&value),
                None => {
                    name.push('{');
                    name.push_str(key);
                    name.push('}');
                }
            }
            search_from = start + 1 + key_end + 1;
        } else {
            name.push('{');
            search_from = start + 1;
        }
    }
    name.push_str(&template[search_from..]);
    name
}

/// Token lookup mirroring `Object.prototype.hasOwnProperty.call(tokens, key)`
/// in `routes_misc::rename`: JS `contentRating` / `type` map to the Rust
/// `content_rating` / `kind` fields of [`Tokens`].
fn token_value(tokens: &Tokens, key: &str) -> Option<String> {
    let value = match key {
        "filename" => &tokens.filename,
        "name" => &tokens.name,
        "ext" => &tokens.ext,
        "fandom" => &tokens.fandom,
        "artist" => &tokens.artist,
        "title" => &tokens.title,
        "tag" => &tokens.tag,
        "tags" => &tokens.tags,
        "rating" => &tokens.rating,
        "contentRating" => &tokens.content_rating,
        "year" => &tokens.year,
        "month" => &tokens.month,
        "day" => &tokens.day,
        "date" => &tokens.date,
        "type" => &tokens.kind,
        _ => return None,
    };
    Some(value.clone())
}

/// Move one file, falling back to copy+remove when a cross-device rename is
/// rejected. The copy lands under a temp name and is renamed into place, and
/// a failed source removal undoes the copy, so no orphan is left behind.
pub(crate) fn move_file(source: &Path, destination: &Path) -> Result<(), String> {
    if let Some(parent) = destination.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    if std::fs::rename(source, destination).is_ok() {
        return Ok(());
    }
    let name = destination
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_string());
    let temp = destination.with_file_name(format!(".{name}.moving-{}", std::process::id()));
    if let Err(error) = std::fs::copy(source, &temp) {
        let _ = std::fs::remove_file(&temp);
        return Err(error.to_string());
    }
    if let Err(error) = std::fs::rename(&temp, destination) {
        let _ = std::fs::remove_file(&temp);
        return Err(error.to_string());
    }
    if let Err(error) = std::fs::remove_file(source) {
        // Keep the original metadata path valid: undo the copy.
        let _ = std::fs::remove_file(destination);
        return Err(error.to_string());
    }
    Ok(())
}

/// Friendly label for an error string: the filename, or the id when the
/// filename is empty.
fn item_label(item: &Item) -> String {
    if item.filename.is_empty() {
        item.id.clone()
    } else {
        item.filename.clone()
    }
}
