//! Data layer for editing collections and wiki entries from the native window.
//!
//! Everything here mutates the in-memory [`Db`] only: no filesystem access and
//! no calls to `store::save_data`. The caller owns persistence. The behaviour
//! mirrors the browser routes in `routes_misc` (collections at L2102-2134 /
//! L2136-2148, wiki at L2052-2097), including the JS string semantics from
//! `jsutil` so records stay byte-compatible with the JSON/SQLite backends.

use serde_json::{json, Map};

use crate::jsutil::js_slice;
use crate::models::{new_uuid, Collection, WikiEntry, WIKI_TYPES};
use crate::state::Db;
use crate::wiki_core::{apply_wiki_fields, find_wiki, rename_wiki_references};

/// `Date.toISOString()` shape used by the route handlers for both collections
/// and wiki entries.
fn now_stamp() -> String {
    chrono::Utc::now()
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string()
}

/// Create a collection and return its new id.
///
/// The display name is trimmed and sliced to 100 UTF-16 units, then stored in
/// `extra["name"]` (there is no `name` field on `models::Collection`). Empty
/// names are rejected. `description` and `createdAt` are seeded exactly like
/// the `POST /api/collections` route does, so a desktop-created collection has
/// the same on-disk shape as a browser-created one.
pub fn create_collection(db: &mut Db, name: &str) -> Result<String, String> {
    let name = js_slice(name.trim(), 100).to_string();
    if name.is_empty() {
        return Err("Collection needs a name".to_string());
    }
    let mut extra = Map::new();
    extra.insert("name".to_string(), json!(name));
    extra.insert("description".to_string(), json!(""));
    extra.insert("createdAt".to_string(), json!(now_stamp()));
    let id = new_uuid();
    db.collections.push(Collection {
        id: id.clone(),
        extra,
    });
    Ok(id)
}

/// Rename a collection by editing `extra["name"]`.
///
/// Mirrors `PATCH /api/collections/<id>`: an empty (after trimming) name is a
/// no-op that keeps the existing display name, and a name longer than 100
/// UTF-16 units is sliced. Returns an error when the id is unknown.
pub fn rename_collection(db: &mut Db, id: &str, name: &str) -> Result<(), String> {
    let index = db
        .collections
        .iter()
        .position(|collection| collection.id == id)
        .ok_or_else(|| "Collection not found".to_string())?;
    let name = js_slice(name.trim(), 100).to_string();
    if name.is_empty() {
        return Ok(());
    }
    db.collections[index]
        .extra
        .insert("name".to_string(), json!(name));
    Ok(())
}

/// Delete a collection and remove its id from every item's `collectionIds`.
///
/// Items themselves are never removed, matching `DELETE /api/collections/<id>`.
pub fn delete_collection(db: &mut Db, id: &str) -> Result<(), String> {
    let index = db
        .collections
        .iter()
        .position(|collection| collection.id == id)
        .ok_or_else(|| "Collection not found".to_string())?;
    db.collections.remove(index);
    for item in &mut db.items {
        item.collectionIds.retain(|cid| cid != id);
    }
    Ok(())
}

/// Add or remove `collection_id` from the membership lists of `item_ids`.
///
/// `member == true` appends the collection id where it is missing;
/// `member == false` removes it where present. Returns the number of items
/// whose membership actually changed. Unknown collection ids, unknown item
/// ids and duplicate ids in `item_ids` are ignored (no orphaned references).
pub fn set_collection_members(
    db: &mut Db,
    collection_id: &str,
    item_ids: &[String],
    member: bool,
) -> usize {
    if !db.collections.iter().any(|c| c.id == collection_id) {
        return 0;
    }
    let mut changed = 0usize;
    for item in &mut db.items {
        if !item_ids.iter().any(|id| id == &item.id) {
            continue;
        }
        let has = item.collectionIds.iter().any(|id| id == collection_id);
        if member && !has {
            item.collectionIds.push(collection_id.to_string());
            changed += 1;
        } else if !member && has {
            item.collectionIds.retain(|id| id != collection_id);
            changed += 1;
        }
    }
    changed
}

/// The editable subset of a wiki page exposed by the native window.
///
/// `kind` maps to `WikiEntry::r#type`; values outside [`WIKI_TYPES`] are
/// normalized to `"general"`, just like the browser routes. `links`,
/// `implications`, images and the rest of the entry are left untouched.
#[derive(Clone, Debug)]
pub struct WikiDraft {
    pub name: String,
    pub kind: String,
    pub aliases: Vec<String>,
    pub notes: String,
}

/// Create a wiki entry from a draft and return its new id.
///
/// The name is trimmed/sliced to 120 UTF-16 units and must be non-empty; a
/// name or alias that collides with an existing page is rejected. Aliases and
/// notes go through `wiki_core::apply_wiki_fields`, so `@` stripping,
/// deduplication, the 30-alias cap and the 8000-unit notes cap all match
/// `POST /api/wiki`.
pub fn create_wiki_entry(db: &mut Db, draft: &WikiDraft) -> Result<String, String> {
    let name = js_slice(draft.name.trim(), 120).to_string();
    if name.is_empty() {
        return Err("Wiki page needs a name".to_string());
    }
    if let Some(existing) = find_wiki(&db.wiki, &name) {
        return Err(format!(
            "\u{201c}{}\u{201d} already has a wiki page",
            db.wiki[existing].name
        ));
    }
    let kind = if WIKI_TYPES.contains(&draft.kind.as_str()) {
        draft.kind.clone()
    } else {
        "general".to_string()
    };
    let stamp = now_stamp();
    let mut entry = WikiEntry {
        id: new_uuid(),
        name,
        r#type: kind,
        aliases: Vec::new(),
        links: Vec::new(),
        implications: Vec::new(),
        notes: String::new(),
        auto: false,
        image: String::new(),
        imageSource: String::new(),
        avatarUrl: String::new(),
        createdAt: stamp.clone(),
        updatedAt: stamp,
        extra: Map::new(),
    };
    let body = json!({ "aliases": draft.aliases, "notes": draft.notes });
    apply_wiki_fields(&mut entry, &body);
    let id = entry.id.clone();
    db.wiki.push(entry);
    Ok(id)
}

/// Update a wiki entry from a draft.
///
/// When the canonical name changes, `wiki_core::rename_wiki_references` is
/// called first so item artists, fandoms, tags, tag-category keys and wiki
/// implications follow, exactly like `PUT /api/wiki/<id>`. An empty name keeps
/// the old one; a name that belongs to a different entry is rejected.
/// `auto` is cleared and `updatedAt` refreshed, as in the browser route.
pub fn update_wiki_entry(db: &mut Db, id: &str, draft: &WikiDraft) -> Result<(), String> {
    let index = db
        .wiki
        .iter()
        .position(|entry| entry.id == id)
        .ok_or_else(|| "Wiki page not found".to_string())?;
    let trimmed = js_slice(draft.name.trim(), 120).to_string();
    let name = if trimmed.is_empty() {
        db.wiki[index].name.clone()
    } else {
        trimmed
    };
    if let Some(collision) = find_wiki(&db.wiki, &name) {
        if collision != index {
            return Err(format!(
                "\u{201c}{}\u{201d} already has a wiki page",
                db.wiki[collision].name
            ));
        }
    }
    let old_name = db.wiki[index].name.clone();
    if name != old_name {
        // The bool reports whether config.tagCategories changed; the browser
        // route ignores it too, so the caller stays in charge of config saves.
        let _tag_categories_changed = rename_wiki_references(db, &old_name, &name);
    }

    // Feed the existing links/implications back through apply_wiki_fields so
    // editing only name/kind/aliases/notes does not discard them (the browser
    // sends them explicitly; this smaller draft does not have those fields).
    let links = db.wiki[index].links.clone();
    let implications = db.wiki[index].implications.clone();
    let body = json!({
        "aliases": draft.aliases,
        "notes": draft.notes,
        "links": links,
        "implications": implications,
    });
    let entry = &mut db.wiki[index];
    entry.name = name;
    if WIKI_TYPES.contains(&draft.kind.as_str()) {
        entry.r#type = draft.kind.clone();
    }
    apply_wiki_fields(entry, &body);
    entry.auto = false;
    entry.updatedAt = now_stamp();
    Ok(())
}

/// Delete a wiki entry by id. Items that reference the name are left in the
/// archive, matching `DELETE /api/wiki/<id>`.
pub fn delete_wiki_entry(db: &mut Db, id: &str) -> Result<(), String> {
    let index = db
        .wiki
        .iter()
        .position(|entry| entry.id == id)
        .ok_or_else(|| "Wiki page not found".to_string())?;
    db.wiki.remove(index);
    Ok(())
}
