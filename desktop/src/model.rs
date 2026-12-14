//! Data schema and I/O for the Art Archive desktop app.
//!
//! The structs below mirror the JSON produced by the original Node.js backend
//! (`config.json` and `data/archive.json`) exactly: camelCase keys, with the
//! same field names and types. Missing fields are tolerated via `#[serde(default)]`
//! so a slightly older archive file still loads.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// One archived artwork entry (an element of `archive.json`'s `items` array).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub artist: String,
    /// Series / fandom. Aliases used in searches: `series:`, `fandom:`, `copy:`.
    pub fandom: String,
    pub filename: String,
    /// Path relative to the archive root, as stored by the old backend.
    pub path: String,
    pub mime: String,
    pub note: String,
    pub hash: String,
    pub phash: String,
    /// One of "safe", "suggestive"/"questionable", "explicit".
    pub content_rating: String,
    pub collection_ids: Vec<String>,
    pub added_at: String,
    pub date: String,
    pub favorite: bool,
    pub height: i64,
    pub width: i64,
    pub size: i64,
    /// "image" or "video".
    pub kind: String,
    /// Numeric star rating (0 in the sampled archive).
    pub rating: i32,
    pub source_author: String,
    pub source_handle: String,
    pub source_path: String,
    pub source_text: String,
    pub source_url: String,
    pub tags: Vec<String>,
}

/// A collection / pool (`archive.json`'s `collections` array).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Collection {
    pub id: String,
    pub name: String,
    pub description: String,
    pub created_at: String,
}

/// A tag/artist/character link inside a wiki entry.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WikiLink {
    pub label: String,
    pub url: String,
}

/// A wiki page (`archive.json`'s `wiki` array).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WikiEntry {
    pub id: String,
    pub name: String,
    /// "artist", "copyright", "character", "general", ...
    #[serde(rename = "type")]
    pub wiki_type: String,
    pub aliases: Vec<String>,
    pub links: Vec<WikiLink>,
    pub implications: Vec<String>,
    pub notes: String,
    pub auto: bool,
    pub image: String,
    pub image_source: String,
    pub avatar_url: String,
    pub created_at: String,
    pub updated_at: String,
}

/// The top-level shape of `data/archive.json`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ArchiveData {
    pub items: Vec<Item>,
    pub collections: Vec<Collection>,
    pub wiki: Vec<WikiEntry>,
}

/// The top-level shape of `config.json`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    pub archive_root: String,
    pub backend: String,
    pub default_artist: String,
    pub default_content_rating: String,
    pub default_fandom: String,
    pub duplicate_handling: String,
    pub organize_template: String,
    pub saucenao_api_key: String,
    pub source_folders: Vec<String>,
    pub tag_categories: HashMap<String, Value>,
}

/* ------------------------------------------------------------------ */
/* Paths and loading                                                   */
/* ------------------------------------------------------------------ */

/// Archive root: `ART_ARCHIVE_ROOT` if set, otherwise the parent of this
/// crate's directory (i.e. `C:\art-archive` when the crate lives in
/// `C:\art-archive\desktop`).
pub fn archive_root() -> PathBuf {
    if let Some(root) = env::var_os("ART_ARCHIVE_ROOT") {
        if !root.is_empty() {
            return PathBuf::from(root);
        }
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")))
        .to_path_buf()
}

/// Path of a cached thumbnail for an item id: `<root>/data/thumbs/<id>.jpg`.
pub fn thumb_path(root: &Path, id: &str) -> PathBuf {
    root.join("data").join("thumbs").join(format!("{id}.jpg"))
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, String> {
    let text = fs::read_to_string(path)
        .map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    serde_json::from_str(&text)
        .map_err(|e| format!("Malformed JSON in {}: {e}", path.display()))
}

/// Load `config.json` from the archive root.
pub fn load_config(root: &Path) -> Result<Config, String> {
    read_json(&root.join("config.json"))
}

/// Load `data/archive.json` from the archive root.
pub fn load_archive(root: &Path) -> Result<ArchiveData, String> {
    read_json(&root.join("data").join("archive.json"))
}

/// Atomically write `data/archive.json`: serialize to a `.tmp` sibling, flush,
/// then rename it over the destination (std::fs::rename replaces an existing
/// file on Windows as well).
pub fn save_archive(root: &Path, data: &ArchiveData) -> Result<(), String> {
    let final_path = root.join("data").join("archive.json");
    let tmp_path = root.join("data").join("archive.json.tmp");
    let json = serde_json::to_string_pretty(data)
        .map_err(|e| format!("Could not serialize archive: {e}"))?;
    fs::write(&tmp_path, json)
        .map_err(|e| format!("Cannot write {}: {e}", tmp_path.display()))?;
    fs::rename(&tmp_path, &final_path).map_err(|e| {
        format!(
            "Cannot replace {} with {}: {e}",
            final_path.display(),
            tmp_path.display()
        )
    })
}

/* ------------------------------------------------------------------ */
/* Search / filtering / sorting                                        */
/* ------------------------------------------------------------------ */

/// Sort order used by the grid and the top-bar sort combo box.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SortMode {
    #[default]
    Newest,
    Title,
    Rating,
}

impl SortMode {
    pub const ALL: [SortMode; 3] = [SortMode::Newest, SortMode::Title, SortMode::Rating];

    pub fn label(self) -> &'static str {
        match self {
            SortMode::Newest => "Newest",
            SortMode::Title => "Title",
            SortMode::Rating => "Rating",
        }
    }
}

/// Split a query into tokens, keeping `"quoted phrases"` together so sidebar
/// filters such as `series:"Fate/Grand Order"` work.
fn tokenize(query: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for ch in query.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            c if c.is_whitespace() && !in_quotes => {
                if !current.is_empty() {
                    out.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

fn contains(haystack: &str, needle: &str) -> bool {
    haystack.to_lowercase().contains(&needle.to_lowercase())
}

/// The full text searched by plain (unqualified) words.
fn plain_haystack(item: &Item) -> String {
    let mut s = String::new();
    for part in [
        &item.title,
        &item.artist,
        &item.fandom,
        &item.note,
        &item.filename,
        &item.path,
        &item.content_rating,
        &item.source_author,
        &item.source_handle,
        &item.source_text,
        &item.kind,
        &item.id,
    ] {
        s.push_str(part);
        s.push(' ');
    }
    for tag in &item.tags {
        s.push_str(tag);
        s.push(' ');
    }
    s
}

/// Case-insensitive term matching for a `rating:` value. The archive uses the
/// strings "safe"/"suggestive", with a numeric `rating` field as a fallback.
fn matches_rating(item: &Item, value: &str) -> bool {
    let cr = item.content_rating.to_lowercase();
    match value {
        "s" | "safe" => cr.contains("safe") || (cr.is_empty() && item.rating == 0),
        "q" | "questionable" => {
            cr.contains("questionable")
                || cr.contains("suggestive")
                || (cr.is_empty() && item.rating == 1)
        }
        "e" | "explicit" => cr.contains("explicit") || (cr.is_empty() && item.rating >= 2),
        other => contains(&cr, other),
    }
}

/// Positive match for a single token (already stripped of a leading `-`).
fn matches_term(item: &Item, term: &str) -> bool {
    let lower = term.to_lowercase();
    if let Some((key, value)) = lower.split_once(':') {
        match key {
            "artist" => contains(&item.artist, value),
            "series" | "fandom" | "copy" => contains(&item.fandom, value),
            "char" | "character" => {
                contains(&item.title, value)
                    || item.tags.iter().any(|tag| contains(tag, value))
            }
            "tag" => item.tags.iter().any(|tag| contains(tag, value)),
            "rating" => matches_rating(item, value),
            "fav" => match value {
                "yes" | "y" | "true" | "1" => item.favorite,
                "no" | "n" | "false" | "0" => !item.favorite,
                _ => false,
            },
            "type" => item.kind.to_lowercase() == value,
            // Unknown operator: fall back to a plain substring of the whole token.
            _ => contains(&plain_haystack(item), &lower),
        }
    } else {
        contains(&plain_haystack(item), &lower)
    }
}

/// Match one token, honouring a leading `-` as negation (`-tag:foo`).
fn matches_token(item: &Item, token: &str) -> bool {
    if let Some(rest) = token.strip_prefix('-') {
        !matches_term(item, rest)
    } else {
        matches_term(item, token)
    }
}

/// Filter items by a query of space-separated tokens, then sort them.
/// Returns indices into `items` so callers can still mutate the archive.
///
/// Supported tokens: plain words (substring), `artist:`, `series:`/`fandom:`/
/// `copy:`, `char:`/`character:`, `tag:`, `rating:s|q|e`, `fav:yes|no`,
/// `type:image|video`, and a `-` prefix to exclude a match.
pub fn filter_items(items: &[Item], query: &str, sort: SortMode) -> Vec<usize> {
    let tokens = tokenize(query);
    let mut result: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| tokens.iter().all(|token| matches_token(item, token)))
        .map(|(index, _)| index)
        .collect();

    match sort {
        SortMode::Newest => result.sort_by(|&a, &b| {
            let key_a = if items[a].date.is_empty() {
                &items[a].added_at
            } else {
                &items[a].date
            };
            let key_b = if items[b].date.is_empty() {
                &items[b].added_at
            } else {
                &items[b].date
            };
            key_b.cmp(key_a).then_with(|| items[b].id.cmp(&items[a].id))
        }),
        SortMode::Title => result.sort_by(|&a, &b| {
            items[a]
                .title
                .to_lowercase()
                .cmp(&items[b].title.to_lowercase())
        }),
        SortMode::Rating => result.sort_by(|&a, &b| {
            items[b]
                .rating
                .cmp(&items[a].rating)
                .then_with(|| items[b].added_at.cmp(&items[a].added_at))
        }),
    }
    result
}

/// Distinct values with counts, used by the browse sidebar.
pub fn distinct_values(items: &[Item], field: fn(&Item) -> &str) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for item in items {
        let value = field(item).trim();
        if !value.is_empty() {
            *counts.entry(value.to_string()).or_insert(0) += 1;
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minimal but representative record: every naming convention the real
    /// archive uses (camelCase keys, `type` on wiki pages, wiki link objects).
    const ARCHIVE: &str = r#"{
        "items": [{
            "id": "abc123", "title": "A Title", "artist": "Yume", "fandom": "Sailor Moon",
            "filename": "a.jpg", "path": "Sailor Moon/Yume/a.jpg", "mime": "image/jpeg",
            "note": "hello", "hash": "deadbeef", "phash": "0", "contentRating": "safe",
            "collectionIds": ["c1"], "addedAt": "2026-01-01T00:00:00.000Z",
            "date": "2026-01-01T00:00:00.000Z", "favorite": true, "height": 800, "width": 600,
            "size": 12345, "kind": "image", "rating": 4, "sourceAuthor": "Author",
            "sourceHandle": "@handle", "sourcePath": "src", "sourceText": "post text",
            "sourceUrl": "https://x.com/handle/status/1", "tags": ["sailor_moon", "blue dress"]
        }],
        "collections": [{ "id": "c1", "name": "Faves", "description": "", "createdAt": "2026-01-01T00:00:00.000Z" }],
        "wiki": [{ "id": "w1", "name": "sailor_moon", "type": "character",
            "aliases": ["usagi"], "links": [{ "label": "Home", "url": "https://example.com" }],
            "implications": ["magic_girl"], "notes": "a note", "auto": false, "image": "w1.jpg",
            "imageSource": "artwork", "avatarUrl": "", "createdAt": "", "updatedAt": "" }]
    }"#;

    #[test]
    fn deserializes_real_field_names() {
        let data: ArchiveData = serde_json::from_str(ARCHIVE).expect("fixture must parse");
        assert_eq!(data.items.len(), 1);
        let item = &data.items[0];
        assert_eq!(item.content_rating, "safe");
        assert_eq!(item.collection_ids, ["c1"]);
        assert!(item.favorite);
        assert_eq!(item.tags, ["sailor_moon", "blue dress"]);
        assert_eq!(data.collections[0].name, "Faves");
        let entry = &data.wiki[0];
        assert_eq!(entry.wiki_type, "character"); // JSON key is "type"
        assert_eq!(entry.links[0].label, "Home");
    }

    #[test]
    fn round_trip_preserves_everything() {
        let data: ArchiveData = serde_json::from_str(ARCHIVE).unwrap();
        let json = serde_json::to_string(&data).unwrap();
        let again: ArchiveData = serde_json::from_str(&json).unwrap();
        assert_eq!(again.items[0].id, "abc123");
        assert_eq!(again.wiki[0].wiki_type, "character");
        assert_eq!(again.items[0].source_handle, "@handle");
    }

    #[test]
    fn filter_supports_operators_and_negation() {
        let data: ArchiveData = serde_json::from_str(ARCHIVE).unwrap();
        let items = &data.items;
        let hits = filter_items(items, "artist:yume tag:sailor_moon", SortMode::Newest);
        assert_eq!(hits, vec![0]);
        assert!(filter_items(items, "-fav:yes", SortMode::Newest).is_empty());
        assert!(filter_items(items, "rating:e", SortMode::Newest).is_empty());
        assert_eq!(
            filter_items(items, "char:sailor_moon", SortMode::Newest),
            vec![0]
        );
        assert_eq!(
            filter_items(items, "series:\"Sailor Moon\"", SortMode::Newest),
            vec![0]
        );
        assert!(filter_items(items, "type:video", SortMode::Newest).is_empty());
    }

    #[test]
    fn missing_fields_get_defaults() {
        let data: ArchiveData = serde_json::from_str(r#"{"items":[{"id":"x"}]}"#).unwrap();
        assert_eq!(data.items[0].id, "x");
        assert!(data.items[0].tags.is_empty());
        assert!(!data.items[0].favorite);
    }
}
