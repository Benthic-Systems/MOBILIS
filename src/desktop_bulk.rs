//! Data layer for the native window's bulk mode.
//!
//! Mirrors the semantics of the `/api/bulk` button handlers in `public/app.js`
//! and their Rust port in `routes_misc.rs`. Only in-memory `Db` records are
//! touched: deleting an entry never removes a file from disk, and this module
//! never saves — the caller decides when to persist the result.

use std::collections::HashSet;

use crate::models::CONTENT_RATINGS;
use crate::state::Db;

/// One bulk edit applied to every id in the current selection.
#[derive(Clone, Debug, PartialEq)]
pub enum BulkAction {
    /// Append tags to `item.tags` (trimmed, deduped, empties skipped).
    AddTags(Vec<String>),
    /// Remove tags from `item.tags`; comparison is case-insensitive after trim.
    RemoveTags(Vec<String>),
    /// Set `contentRating`; only values in `CONTENT_RATINGS` are accepted.
    SetContentRating(String),
    /// Set the star `rating`, clamped to `0.0..=5.0` (NaN becomes `0.0`).
    SetStarRating(f64),
    /// Set the `favorite` flag.
    SetFavorite(bool),
    /// Add a collection id to `item.collectionIds` without duplicating it.
    AddToCollection(String),
    /// Remove a collection id from `item.collectionIds`.
    RemoveFromCollection(String),
    /// Remove item records only; files on disk are always kept.
    DeleteEntries,
}

/// Outcome of a bulk edit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BulkReport {
    /// Number of items whose fields actually changed.
    pub changed: usize,
    /// Number of item records removed by [`BulkAction::DeleteEntries`].
    pub deleted: usize,
    /// Validation problems, such as an unsupported content rating.
    pub errors: Vec<String>,
}

/// Apply `action` to every still-existing item whose id appears in `ids`.
///
/// Unknown ids are ignored, so a stale selection never inflates the counts.
/// `changed` counts items actually modified (an item that already has the
/// requested value is not counted); `deleted` counts removed item records.
/// No files are touched and nothing is persisted here.
pub fn apply_bulk(db: &mut Db, ids: &[String], action: &BulkAction) -> BulkReport {
    let mut report = BulkReport::default();
    let wanted: HashSet<&str> = ids.iter().map(String::as_str).collect();

    match action {
        BulkAction::DeleteEntries => {
            let before = db.items.len();
            db.items.retain(|item| !wanted.contains(item.id.as_str()));
            report.deleted = before - db.items.len();
        }
        BulkAction::AddTags(input) => {
            let tags = dedupe_trimmed(input.iter().cloned());
            if tags.is_empty() {
                return report;
            }
            for item in db
                .items
                .iter_mut()
                .filter(|item| wanted.contains(item.id.as_str()))
            {
                let mut item_changed = false;
                for tag in &tags {
                    if !item.tags.contains(tag) {
                        item.tags.push(tag.clone());
                        item_changed = true;
                    }
                }
                if item_changed {
                    report.changed += 1;
                }
            }
        }
        BulkAction::RemoveTags(input) => {
            // app.js lowercases both sides before comparing; keep that behavior.
            let removing: Vec<String> = dedupe_trimmed(input.iter().cloned())
                .into_iter()
                .map(|tag| tag.to_lowercase())
                .collect();
            if removing.is_empty() {
                return report;
            }
            for item in db
                .items
                .iter_mut()
                .filter(|item| wanted.contains(item.id.as_str()))
            {
                let before = item.tags.len();
                item.tags
                    .retain(|tag| !removing.iter().any(|r| r == &tag.to_lowercase()));
                if item.tags.len() != before {
                    report.changed += 1;
                }
            }
        }
        BulkAction::SetContentRating(rating) => {
            if !CONTENT_RATINGS.contains(&rating.as_str()) {
                report.errors.push(format!(
                    "Invalid content rating '{}'; expected one of {}",
                    rating,
                    CONTENT_RATINGS.join(", ")
                ));
                return report;
            }
            for item in db
                .items
                .iter_mut()
                .filter(|item| wanted.contains(item.id.as_str()))
            {
                if item.contentRating != *rating {
                    item.contentRating = rating.clone();
                    report.changed += 1;
                }
            }
        }
        BulkAction::SetStarRating(value) => {
            // Number(value) || 0 in the browser: NaN means no rating.
            let target = if value.is_nan() {
                0.0
            } else {
                value.clamp(0.0, 5.0)
            };
            for item in db
                .items
                .iter_mut()
                .filter(|item| wanted.contains(item.id.as_str()))
            {
                if item.rating != target {
                    item.rating = target;
                    report.changed += 1;
                }
            }
        }
        BulkAction::SetFavorite(value) => {
            for item in db
                .items
                .iter_mut()
                .filter(|item| wanted.contains(item.id.as_str()))
            {
                if item.favorite != *value {
                    item.favorite = *value;
                    report.changed += 1;
                }
            }
        }
        BulkAction::AddToCollection(collection_id) => {
            let id = collection_id.trim();
            if id.is_empty() {
                return report;
            }
            for item in db
                .items
                .iter_mut()
                .filter(|item| wanted.contains(item.id.as_str()))
            {
                if push_unique(&mut item.collectionIds, id) {
                    report.changed += 1;
                }
            }
        }
        BulkAction::RemoveFromCollection(collection_id) => {
            let id = collection_id.trim();
            if id.is_empty() {
                return report;
            }
            for item in db
                .items
                .iter_mut()
                .filter(|item| wanted.contains(item.id.as_str()))
            {
                if remove_all(&mut item.collectionIds, id) {
                    report.changed += 1;
                }
            }
        }
    }

    report
}

/// Split a comma-separated tag field into a trimmed, de-duplicated list.
///
/// Order of first appearance is preserved and empty segments are dropped, so
/// the result can be fed straight into [`BulkAction::AddTags`] or
/// [`BulkAction::RemoveTags`].
pub fn parse_tag_list(input: &str) -> Vec<String> {
    dedupe_trimmed(input.split(',').map(String::from))
}

/// Trim each value, drop empties, and de-duplicate exact matches in order.
fn dedupe_trimmed<I>(values: I) -> Vec<String>
where
    I: IntoIterator<Item = String>,
{
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in values {
        let value = raw.trim().to_string();
        if value.is_empty() {
            continue;
        }
        if seen.insert(value.clone()) {
            out.push(value);
        }
    }
    out
}

/// Ensure `value` occurs exactly once in `list`; returns true if it changed.
fn push_unique(list: &mut Vec<String>, value: &str) -> bool {
    let mut seen = false;
    let mut changed = false;
    list.retain(|existing| {
        if existing == value {
            if seen {
                changed = true;
                false
            } else {
                seen = true;
                true
            }
        } else {
            true
        }
    });
    if !seen {
        list.push(value.to_string());
        changed = true;
    }
    changed
}

/// Remove every occurrence of `value`; returns true if anything was removed.
fn remove_all(list: &mut Vec<String>, value: &str) -> bool {
    let before = list.len();
    list.retain(|existing| existing != value);
    list.len() != before
}
