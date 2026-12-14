//! Data layer for backup / export / import in the native desktop window.
//!
//! Mirrors the browser Settings actions ("Download backup", "Export JSON",
//! "Export CSV", "Import metadata" and the rolling backup list) using the same
//! backend helpers as the HTTP routes. Every function is synchronous: the
//! caller owns the `Db` and saves it afterwards through the existing save
//! path, so this module never writes `config.json` or `data/archive.json`.

use std::cmp::Ordering;
use std::fs;
use std::path::Path;

use serde_json::{json, Value};

use crate::http::items_to_csv;
use crate::models::Item;
use crate::paths::backup_dir;
use crate::state::Db;
use crate::store::{
    adopt_raw_state, backup_name_re, parse_backup_stamp_ms, read_json_file, write_json,
};
use crate::wiki_core::{find_wiki, wiki_key};

/// One entry in the rolling backup list shown in the Settings panel.
#[derive(Clone, Debug)]
pub struct BackupFile {
    pub name: String,
    pub size: u64,
    pub stamp_ms: Option<i64>,
}

/// List the automatic backups from `backup_dir()`, newest first.
///
/// Names are filtered with `backup_name_re`; the local-time stamp from
/// `parse_backup_stamp_ms` drives the ordering when available, with the
/// lexicographic filename order used as a tie-break (and for the rare stamp
/// that cannot be parsed), matching `GET /api/backups`.
pub fn list_backups() -> Vec<BackupFile> {
    let dir = backup_dir();
    let mut backups = Vec::new();
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let name = match entry.file_name().into_string() {
                Ok(name) => name,
                Err(_) => continue,
            };
            if !backup_name_re(&name) {
                continue;
            }
            let size = match entry.metadata() {
                Ok(stat) if stat.is_file() => stat.len(),
                _ => continue, // unreadable entry — skip, like the server handler
            };
            let stamp_ms = parse_backup_stamp_ms(&name);
            backups.push(BackupFile {
                name,
                size,
                stamp_ms,
            });
        }
    }
    backups.sort_by(|a, b| match (a.stamp_ms, b.stamp_ms) {
        (Some(x), Some(y)) => y.cmp(&x).then_with(|| b.name.cmp(&a.name)),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => b.name.cmp(&a.name),
    });
    backups
}

/// Write the full metadata snapshot to `destination`, identical to
/// `GET /api/export?format=json`.
pub fn export_json(db: &Db, destination: &Path) -> Result<(), String> {
    let value = json!({
        "app": "mobilis",
        "version": 1,
        "exportedAt": chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string(),
        "items": db.items,
        "collections": db.collections,
        "wiki": db.wiki,
    });
    write_json(destination, &value).map_err(|e| e.to_string())
}

/// Write a flat UTF-8 CSV of the archive items to `destination`, identical to
/// `GET /api/export?format=csv`.
pub fn export_csv(db: &Db, destination: &Path) -> Result<(), String> {
    let csv = items_to_csv(&db.items);
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(destination, csv.as_bytes()).map_err(|e| e.to_string())
}

/// Merge the metadata in a JSON export into `db`, the same way
/// `POST /api/import-metadata` does, and return the resulting item count.
///
/// Records are matched by id (then by stored path for items, by wiki key for
/// wiki pages): matches get their metadata refreshed, untracked records are
/// appended, and nothing is removed. The file is parsed with `adopt_raw_state`,
/// so a bare array is treated as items only. Media files are never read,
/// moved or written; the caller saves the archive afterwards.
pub fn import_metadata(db: &mut Db, source: &Path) -> Result<usize, String> {
    let raw =
        read_json_file(source).ok_or_else(|| "Could not read JSON metadata file".to_string())?;
    let null = Value::Null;
    // Same incoming-array selection as the server handler: an object
    // contributes its items/collections/wiki arrays, a bare array is items.
    let (raw_items, raw_collections, raw_wiki): (&Value, &Value, &Value) = match &raw {
        Value::Array(_) => (&raw, &null, &null),
        Value::Object(_) => (
            raw.get("items").filter(|v| v.is_array()).unwrap_or(&null),
            raw.get("collections").filter(|v| v.is_array()).unwrap_or(&null),
            raw.get("wiki").filter(|v| v.is_array()).unwrap_or(&null),
        ),
        _ => (&null, &null, &null),
    };
    let item_values = raw_items.as_array().map(Vec::as_slice).unwrap_or(&[]);
    let collection_values = raw_collections.as_array().map(Vec::as_slice).unwrap_or(&[]);
    let wiki_values = raw_wiki.as_array().map(Vec::as_slice).unwrap_or(&[]);
    if item_values.is_empty() && collection_values.is_empty() && wiki_values.is_empty() {
        return Err("No items, collections or wiki entries found in the file".to_string());
    }
    // adopt_raw_state yields typed records in the same order as the raw arrays,
    // so the raw item values can be zipped back in for presence checks.
    let (items, collections, wiki) = adopt_raw_state(&raw);

    // Collections update by id, otherwise append.
    for incoming in collections {
        match db.collections.iter().position(|c| c.id == incoming.id) {
            Some(pos) => {
                let mut existing = db.collections[pos].clone();
                for (key, value) in incoming.extra {
                    existing.extra.insert(key, value);
                }
                db.collections[pos] = existing;
            }
            None => db.collections.push(incoming),
        }
    }

    // Wiki pages update by wiki key (name or alias), otherwise append; the
    // existing id is kept so item/wiki references stay valid.
    for incoming in wiki {
        if let Some(pos) = find_wiki(&db.wiki, &incoming.name) {
            let mut changed = false;
            for alias in &incoming.aliases {
                if !db.wiki[pos]
                    .aliases
                    .iter()
                    .any(|a| wiki_key(a) == wiki_key(alias))
                {
                    db.wiki[pos].aliases.push(alias.clone());
                    changed = true;
                }
            }
            for link in &incoming.links {
                if !db.wiki[pos].links.iter().any(|l| l.url == link.url) {
                    db.wiki[pos].links.push(link.clone());
                    changed = true;
                }
            }
            for implication in &incoming.implications {
                if !db.wiki[pos]
                    .implications
                    .iter()
                    .any(|t| wiki_key(t) == wiki_key(implication))
                {
                    db.wiki[pos].implications.push(implication.clone());
                    changed = true;
                }
            }
            if !incoming.notes.is_empty() && incoming.notes != db.wiki[pos].notes {
                db.wiki[pos].notes = incoming.notes.clone();
                changed = true;
            }
            if changed {
                db.wiki[pos].updatedAt = chrono::Utc::now()
                    .format("%Y-%m-%dT%H:%M:%S%.3fZ")
                    .to_string();
            }
        } else {
            db.wiki.push(incoming);
        }
    }

    // Items: (id && find-by-id) || (path && find-by-path) || adopt.
    // Only the metadata fields the server refreshes are overwritten on a
    // match; file-derived fields (path, size, dimensions, hash, ...) stay.
    // Adopted records are inserted as a block afterwards, keeping the
    // exported order (inserting each at 0 inside the loop reversed it).
    let mut adopted_items: Vec<Item> = Vec::new();
    for (index, incoming) in items.into_iter().enumerate() {
        let existing = if incoming.id.is_empty() {
            None
        } else {
            db.items.iter().position(|i| i.id == incoming.id)
        }
        .or_else(|| {
            if incoming.path.is_empty() {
                None
            } else {
                db.items.iter().position(|i| i.path == incoming.path)
            }
        });
        let collection_ids: Vec<String> = incoming
            .collectionIds
            .iter()
            .filter(|cid| db.collections.iter().any(|c| c.id.as_str() == cid.as_str()))
            .cloned()
            .collect();
        match existing {
            Some(pos) => {
                let item = &mut db.items[pos];
                item.title = incoming.title;
                item.fandom = incoming.fandom;
                item.artist = incoming.artist;
                item.tags = incoming.tags;
                item.rating = incoming.rating;
                item.favorite = incoming.favorite;
                item.note = incoming.note;
                item.date = incoming.date;
                item.contentRating = incoming.contentRating;
                // Mirrors the server's `if (incoming.collectionIds !== undefined)`.
                if item_values
                    .get(index)
                    .and_then(|v| v.get("collectionIds"))
                    .is_some()
                {
                    item.collectionIds = collection_ids;
                }
            }
            None => {
                let mut adopted = incoming;
                adopted.collectionIds = collection_ids;
                adopted_items.push(adopted);
            }
        }
    }
    for item in adopted_items.into_iter().rev() {
        db.items.insert(0, item);
    }
    Ok(db.items.len())
}

/// Copy one rolling backup to a user-chosen destination.
///
/// `name` must be a plain backup filename accepted by `backup_name_re` and the
/// resolved file must remain inside `backup_dir()`; the destination's parent
/// directory is created if needed.
pub fn save_backup_copy(name: &str, destination: &Path) -> Result<(), String> {
    if !backup_name_re(name) {
        return Err("Invalid backup name".to_string());
    }
    let dir = backup_dir();
    let source = dir.join(name);
    if !source.is_file() {
        return Err("Backup not found".to_string());
    }
    // Defense in depth: backup_name_re already rejects separators and "..",
    // but confirm the canonical file still lives under the backup directory.
    if let (Ok(root), Ok(file)) = (fs::canonicalize(&dir), fs::canonicalize(&source)) {
        if !file.starts_with(&root) {
            return Err("Invalid backup name".to_string());
        }
    }
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::copy(&source, destination)
        .map(|_| ())
        .map_err(|e| e.to_string())
}
