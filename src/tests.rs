//! Unit tests for the backend logic. Pure helpers use in-memory fixtures built
//! with `serde_json::json!` + `from_lossy`. The file-mutating tests use a unique
//! directory under `std::env::temp_dir()` as an absolute `archiveRoot`, so
//! nothing resolves under (or writes to) the real app root.

use std::path::{Path, PathBuf};

use chrono::TimeZone;
use serde_json::{json, Value};
use url::Url;

use crate::desktop_files::{move_file, reorganize, rename_apply, rename_preview, RenameRow};
use crate::media::{
    combine_images, find_duplicate_groups, phash_distance, phash_hex_valid, phash_value,
};
use crate::models::{Collection, Config, Item, WikiEntry};
use crate::paths::{
    from_stored_path, relative_path_for, safe_segment, to_stored_path, tokens_for,
    unique_destination,
};
use crate::query::Query;
use crate::remote::{fxtwitter_link_info, media_url_for, parse_tweet_url};
use crate::search::{filter_items, normalize_search_date};
use crate::state::Db;
use crate::store::{backup_name_re, file_name_to_string, parse_backup_stamp_ms};
use crate::wiki_core::{find_wiki, merge_tag, wiki_key, wiki_with_counts, MergeSummary};

/* ------------------------------------------------------------------ */
/* Fixtures                                                           */
/* ------------------------------------------------------------------ */

/// A baseline item record; `extra` overrides/adds keys to it.
fn item_json(id: &str, extra: Value) -> Value {
    let mut value = json!({
        "id": id,
        "filename": format!("{}.png", id),
        "path": format!("Fandom/{}.png", id),
        "title": format!("Title {}", id),
        "fandom": "Fandom",
        "artist": "Artist",
        "tags": [],
        "rating": 0,
        "favorite": false,
        "contentRating": "safe",
        "date": "",
        "addedAt": "2024-01-01T00:00:00.000Z",
        "size": 1000,
        "width": 100,
        "height": 100,
        "mime": "image/png",
        "kind": "image",
        "sourceUrl": "",
        "sourceHandle": "",
        "sourceAuthor": "",
        "sourceText": "",
        "note": "",
        "collectionIds": []
    });
    if let (Some(dst), Some(src)) = (value.as_object_mut(), extra.as_object()) {
        for (key, val) in src {
            dst.insert(key.clone(), val.clone());
        }
    }
    value
}

fn fixture_items() -> Vec<Value> {
    vec![
        item_json("i1", json!({
            "title": "Sunset Sketch",
            "fandom": "Genshin Impact",
            "artist": "Alice",
            "tags": ["red_hair", "Alice", "Genshin Impact", "sunset"],
            "rating": 5,
            "favorite": true,
            "contentRating": "safe",
            "addedAt": "2024-01-01T00:00:00.000Z",
            "size": 100,
            "sourceHandle": "@alice_art",
            "note": "warm colors",
            "collectionIds": ["col1"]
        })),
        item_json("i2", json!({
            "title": "Moonlit Study",
            "fandom": "Genshin Impact",
            "artist": "Bob",
            "tags": ["blue_eyes", "Bob"],
            "rating": 3,
            "contentRating": "suggestive",
            "addedAt": "2024-03-01T00:00:00.000Z",
            "size": 3000,
            "mime": "image/jpeg",
            "sourceUrl": "https://example.com/bob"
        })),
        item_json("i3", json!({
            "title": "Ocean Video",
            "fandom": "Original",
            "artist": "Alice",
            "tags": ["water", "Alice"],
            "rating": 1,
            "favorite": true,
            "contentRating": "explicit",
            "addedAt": "2022-06-01T00:00:00.000Z",
            "size": 5000,
            "mime": "video/mp4",
            "kind": "video",
            "sourceHandle": "@ocean",
            "collectionIds": ["col1"]
        })),
        item_json("i4", json!({
            "title": "Quiet Portrait",
            "fandom": "Original",
            "artist": "Carol",
            "tags": ["portrait"],
            "rating": 0,
            "contentRating": "safe",
            "addedAt": "2025-01-01T00:00:00.000Z",
            "size": 50,
            "note": "cool colors"
        })),
        item_json("i5", json!({
            "title": "Blue Hour",
            "fandom": "Blue Archive",
            "artist": "Dave",
            "tags": ["Diana", "sunset", "portrait"],
            "rating": 4,
            "favorite": true,
            "contentRating": "suggestive",
            "addedAt": "2023-01-01T00:00:00.000Z",
            "size": 2000
        })),
    ]
}

fn fixture_wiki() -> Vec<Value> {
    vec![
        json!({"id": "w1", "name": "Alice", "type": "artist", "aliases": ["@alice_art"], "notes": "painter"}),
        json!({"id": "w2", "name": "Genshin Impact", "type": "copyright", "aliases": ["Genshin"]}),
        json!({"id": "w3", "name": "Diana", "type": "character", "aliases": ["Di"]}),
    ]
}

fn fixture_collections() -> Vec<Value> {
    vec![json!({"id": "col1", "name": "Favorites"})]
}

fn fixture_categories() -> Value {
    json!({"water": "character"})
}

/// `Db` is not `Clone`, so fixtures always rebuild it from cloned vectors.
fn make_db_with(
    items: Vec<Value>,
    wiki: Vec<Value>,
    collections: Vec<Value>,
    categories: Value,
) -> Db {
    let config = Config {
        tagCategories: categories.as_object().cloned().unwrap_or_default(),
        ..Default::default()
    };
    Db {
        items: items.into_iter().map(Item::from_lossy).collect(),
        wiki: wiki.into_iter().map(WikiEntry::from_lossy).collect(),
        collections: collections
            .into_iter()
            .map(Collection::from_lossy)
            .collect(),
        config,
    }
}

fn fixture_db() -> Db {
    make_db_with(
        fixture_items().clone(),
        fixture_wiki().clone(),
        fixture_collections().clone(),
        fixture_categories(),
    )
}

fn sv(values: &[&str]) -> Vec<String> {
    values.iter().map(|s| (*s).to_string()).collect()
}

fn sorted(mut values: Vec<String>) -> Vec<String> {
    values.sort();
    values
}

/// Filtered ids in result order (not sorted) — used for order-sensitive checks.
fn ids(db: &Db, query: &str) -> Vec<String> {
    filter_items(db, &Query::parse(Some(query)))
        .iter()
        .map(|item| item.id.clone())
        .collect()
}

/// Filtered ids as a set — used for order-insensitive checks.
fn id_set(db: &Db, query: &str) -> Vec<String> {
    sorted(ids(db, query))
}

/* ------------------------------------------------------------------ */
/* models                                                             */
/* ------------------------------------------------------------------ */

#[test]
fn item_from_lossy_preserves_camel_case_and_flattens_extra() {
    let raw = json!({
        "id": "x1",
        "filename": "x1.png",
        "path": "Fandom/x1.png",
        "title": "Camel Case",
        "fandom": "Test Fandom",
        "artist": "Test Artist",
        "tags": ["one", 2],
        "rating": 4,
        "favorite": true,
        "contentRating": "suggestive",
        "sourceHandle": "@handle",
        "sourceUrl": "https://example.org/post",
        "collectionIds": ["c1", "c2"],
        "phash": "abcd1234",
        "customField": {"nested": [1, 2]},
        "unlisted": "kept"
    });
    let item = Item::from_lossy(raw);
    assert_eq!(item.id, "x1");
    assert_eq!(item.contentRating, "suggestive");
    assert_eq!(item.sourceHandle, "@handle");
    assert_eq!(item.collectionIds, sv(&["c1", "c2"]));
    assert_eq!(item.phash.as_deref(), Some("abcd1234"));
    assert_eq!(item.tags, sv(&["one", "2"])); // js_to_string coercion
    assert_eq!(item.rating, 4.0);
    assert!(item.favorite);
    assert_eq!(item.extra.get("customField"), Some(&json!({"nested": [1, 2]})));
    assert_eq!(item.extra.get("unlisted"), Some(&json!("kept")));
    assert!(item.extra.get("contentRating").is_none(), "known fields leave `extra`");

    let value = serde_json::to_value(&item).unwrap();
    assert_eq!(value["contentRating"], json!("suggestive"));
    assert_eq!(value["sourceHandle"], json!("@handle"));
    assert_eq!(value["collectionIds"], json!(["c1", "c2"]));
    assert_eq!(value["phash"], json!("abcd1234"));
    assert_eq!(value["rating"], json!(4), "whole ratings serialize as integers");
    assert_eq!(value["customField"], json!({"nested": [1, 2]}), "extra is flattened");
    assert_eq!(value["unlisted"], json!("kept"));

    // serde round-trip: camelCase fields survive Deserialize too.
    let back: Item = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(back.contentRating, item.contentRating);
    assert_eq!(back.sourceHandle, item.sourceHandle);
    assert_eq!(back.collectionIds, item.collectionIds);
    assert_eq!(back.phash, item.phash);
    assert_eq!(back.extra, item.extra);
    assert_eq!(serde_json::to_value(&back).unwrap(), value);
}

#[test]
fn item_from_lossy_optional_phash_and_lossy_defaults() {
    let item = Item::from_lossy(json!({
        "id": "p1",
        "phash": null,
        "size": "not-a-number",
        "favorite": 1,
        "tags": "not-an-array"
    }));
    assert_eq!(item.phash, None);
    assert_eq!(item.size, 0);
    assert!(item.favorite, "js_bool(number) coercion");
    assert!(item.tags.is_empty());
    let value = serde_json::to_value(&item).unwrap();
    assert!(value.get("phash").is_none(), "None phash is skipped");

    let no_phash = Item::from_lossy(json!({"id": "p2"}));
    assert_eq!(no_phash.phash, None);
    assert_eq!(no_phash.contentRating, "");
    assert_eq!(no_phash.addedAt, "");
    assert!(no_phash.extra.is_empty());

    let not_an_object = Item::from_lossy(json!("not an object"));
    assert_eq!(not_an_object.id.len(), 36, "missing id gets a uuid");
    assert_eq!(not_an_object.filename, "");
    assert!(not_an_object.extra.is_empty());
}

#[test]
fn default_config_and_package_name() {
    let cfg = Config::default();
    assert_eq!(cfg.archiveRoot, "archive");
    assert_eq!(cfg.backend, "json");
    assert_eq!(cfg.defaultContentRating, "safe");
    assert_eq!(env!("CARGO_PKG_NAME"), "mobilis", "rename regression guard");
}

/* ------------------------------------------------------------------ */
/* query::Query                                                       */
/* ------------------------------------------------------------------ */

#[test]
fn query_parse_percent_decoding_and_plus_as_space() {
    let q = Query::parse(Some(
        "q=hello+world&tag=a%2Fb&x=%E2%9C%93&plus=%2B&empty=&flag&bad=%ZZ&q=second&a+b=c%26d",
    ));
    assert_eq!(q.get("q"), Some("hello world"), "first value wins, '+' -> space");
    assert_eq!(q.get("tag"), Some("a/b"));
    assert_eq!(q.get("x"), Some("✓"), "multi-byte UTF-8 percent escapes");
    assert_eq!(q.get("plus"), Some("+"), "%2B is a literal plus");
    assert_eq!(q.get("empty"), Some(""));
    assert_eq!(q.get("flag"), Some(""), "bare key has empty value");
    assert_eq!(q.get("bad"), Some("%ZZ"), "invalid escape kept literally");
    assert_eq!(q.get("a b"), Some("c&d"), "keys are decoded too");
    assert_eq!(q.get_str("missing"), "");
    assert_eq!(q.get("missing"), None);
    assert!(q.has("flag"));
    assert!(!q.has("nope"));
    assert_eq!(q.pairs().len(), 9);

    assert_eq!(Query::parse(Some("v=%41%42%2f%")).get("v"), Some("AB/%"));
    assert_eq!(Query::parse(Some("&&")).pairs().len(), 0);
    assert!(Query::parse(None).pairs().is_empty());
    assert_eq!(Query::parse(Some("")).get_str("q"), "");
}

/* ------------------------------------------------------------------ */
/* search::filter_items                                               */
/* ------------------------------------------------------------------ */

#[test]
fn filter_items_plain_words_quoted_phrases_and_negation() {
    let db = fixture_db();
    assert_eq!(id_set(&db, "q=ocean"), sv(&["i3"]));
    assert_eq!(id_set(&db, "q=portrait"), sv(&["i4", "i5"]));
    assert_eq!(id_set(&db, "q=OCEAN"), sv(&["i3"]), "tokens are lowercased");
    assert_eq!(id_set(&db, "q=blue+hour"), sv(&["i5"]), "'+' -> space before tokenizing");
    assert_eq!(id_set(&db, "q=%22moonlit%20study%22"), sv(&["i2"]), "quoted phrase");
    assert_eq!(
        id_set(&db, "q=%22artist:alice%22"),
        sv(&["i1", "i3"]),
        "quoted tokens may still be key:value"
    );
    assert_eq!(id_set(&db, "q=-sunset"), sv(&["i2", "i3", "i4"]), "-exclude");
    assert_eq!(id_set(&db, "q=-artist:alice"), sv(&["i2", "i4", "i5"]));
    assert_eq!(id_set(&db, "q=fav:yes -artist:alice"), sv(&["i5"]), "AND of tokens");
    assert_eq!(
        ids(&db, ""),
        sv(&["i4", "i2", "i1", "i5", "i3"]),
        "no query -> all items, newest first"
    );
}

/// Regression guard for the tokenizer fix: quotes after `key:` must keep the
/// value in one token, so the README's `tag:"blue dress"` syntax works.
#[test]
fn filter_items_supports_quoted_values_after_a_key() {
    let db = fixture_db();
    assert_eq!(
        id_set(&db, "q=fandom:%22Genshin%20Impact%22"),
        sv(&["i1", "i2"]),
        "quoted value after a key stays one token"
    );
    assert_eq!(
        id_set(&db, "q=tag:%22Genshin%20Impact%22"),
        sv(&["i1"]),
        "exact multi-word tag"
    );
    assert_eq!(
        id_set(&db, "q=-tag:%22Genshin%20Impact%22"),
        sv(&["i2", "i3", "i4", "i5"]),
        "negation of a quoted key:value token"
    );
}

#[test]
fn filter_items_field_tokens() {
    let db = fixture_db();
    // artist: (field match or tag in the artist category; wiki aliases expand)
    assert_eq!(id_set(&db, "q=artist:alice"), sv(&["i1", "i3"]));
    assert_eq!(id_set(&db, "q=artist:@alice_art"), sv(&["i1", "i3"]), "wiki alias");
    assert_eq!(id_set(&db, "q=artist:bob"), sv(&["i2"]));
    assert_eq!(id_set(&db, "q=artist:nobody"), Vec::<String>::new());
    // series:/fandom: (copyright)
    assert_eq!(id_set(&db, "q=series:genshin"), sv(&["i1", "i2"]));
    assert_eq!(id_set(&db, "q=fandom:original"), sv(&["i3", "i4"]));
    assert_eq!(id_set(&db, "q=copy:genshin"), sv(&["i1", "i2"]));
    // char: needs the tag to be categorised as character (wiki + override)
    assert_eq!(id_set(&db, "q=char:diana"), sv(&["i5"]));
    assert_eq!(id_set(&db, "q=char:di"), sv(&["i5"]), "alias resolves to wiki name");
    assert_eq!(id_set(&db, "q=char:water"), sv(&["i3"]), "tagCategories override");
    // tag:/tags: (any tag, no category check)
    assert_eq!(id_set(&db, "q=tag:sunset"), sv(&["i1", "i5"]));
    assert_eq!(id_set(&db, "q=tags:blue_eyes"), sv(&["i2"]));
    assert_eq!(id_set(&db, "q=tag:missing"), Vec::<String>::new());
}

#[test]
fn filter_items_rating_fav_and_type_tokens() {
    let db = fixture_db();
    assert_eq!(id_set(&db, "q=rating:s"), sv(&["i1", "i4"]));
    assert_eq!(id_set(&db, "q=rating:safe"), sv(&["i1", "i4"]));
    assert_eq!(id_set(&db, "q=rating:q"), sv(&["i2", "i5"]));
    assert_eq!(id_set(&db, "q=rating:e"), sv(&["i3"]));
    assert_eq!(id_set(&db, "q=rating:unknown"), Vec::<String>::new());
    assert_eq!(id_set(&db, "q=fav:yes"), sv(&["i1", "i3", "i5"]));
    assert_eq!(id_set(&db, "q=fav:true"), sv(&["i1", "i3", "i5"]));
    assert_eq!(id_set(&db, "q=fav:no"), sv(&["i2", "i4"]));
    assert_eq!(id_set(&db, "q=type:image"), sv(&["i1", "i2", "i4", "i5"]));
    assert_eq!(id_set(&db, "q=type:video"), sv(&["i3"]));
}

#[test]
fn filter_items_query_parameter_filters() {
    let db = fixture_db();
    assert_eq!(id_set(&db, "fav=1"), sv(&["i1", "i3", "i5"]));
    assert_eq!(id_set(&db, "fav=0"), sv(&["i1", "i2", "i3", "i4", "i5"]), "only fav=1 filters");
    assert_eq!(id_set(&db, "kind=video"), sv(&["i3"]));
    assert_eq!(id_set(&db, "contentRating=explicit"), sv(&["i3"]));
    assert_eq!(id_set(&db, "tag=sunset"), sv(&["i1", "i5"]));
    assert_eq!(id_set(&db, "fandom=Genshin+Impact"), sv(&["i1", "i2"]));
    assert_eq!(id_set(&db, "artist=alice"), sv(&["i1", "i3"]));
    assert_eq!(id_set(&db, "character=diana"), sv(&["i5"]));
    assert_eq!(id_set(&db, "collection=col1"), sv(&["i1", "i3"]));
    assert_eq!(id_set(&db, "minRating=4"), sv(&["i1", "i5"]));
    assert_eq!(id_set(&db, "fav=1&minRating=4"), sv(&["i1", "i5"]));
    assert_eq!(id_set(&db, "kind=video&q=rating:s"), Vec::<String>::new());
}

#[test]
fn filter_items_sort_orders() {
    let db = fixture_db();
    let cases: &[(&str, Vec<&str>)] = &[
        ("oldest", vec!["i3", "i5", "i1", "i2", "i4"]),
        ("title", vec!["i5", "i2", "i3", "i4", "i1"]),
        ("rating", vec!["i1", "i5", "i2", "i3", "i4"]),
        ("fandom", vec!["i5", "i1", "i2", "i3", "i4"]),
        ("size", vec!["i3", "i2", "i5", "i1", "i4"]),
        ("newest", vec!["i4", "i2", "i1", "i5", "i3"]),
    ];
    for (sort, want) in cases {
        assert_eq!(ids(&db, &format!("sort={sort}")), sv(want), "sort={sort}");
    }
    let default_order = sv(&["i4", "i2", "i1", "i5", "i3"]);
    assert_eq!(ids(&db, ""), default_order, "default sort is newest");
    assert_eq!(ids(&db, "sort=bogus"), default_order, "unknown sort falls back");
    assert_eq!(
        filter_items(&db, &Query::parse(None))
            .iter()
            .map(|i| i.id.clone())
            .collect::<Vec<_>>(),
        default_order
    );
    // Sorting also applies on top of filtering.
    assert_eq!(ids(&db, "q=tag:sunset&sort=rating"), sv(&["i1", "i5"]));
    assert_eq!(ids(&db, "q=tag:sunset&sort=oldest"), sv(&["i5", "i1"]));
}

/* ------------------------------------------------------------------ */
/* wiki_core                                                          */
/* ------------------------------------------------------------------ */

#[test]
fn wiki_key_normalizes_and_drops_one_at() {
    assert_eq!(wiki_key("  @Alice_Art  "), "alice_art");
    assert_eq!(wiki_key("Genshin   Impact"), "genshin_impact");
    assert_eq!(wiki_key("@@Alice"), "@alice", "only one leading @ is removed");
    assert_eq!(wiki_key("Diana\tCavendish"), "diana_cavendish");
    assert_eq!(wiki_key(""), "");
    assert_eq!(wiki_key("   "), "");
}

#[test]
fn wiki_with_counts_uses_name_and_aliases() {
    let db = fixture_db();
    assert_eq!(find_wiki(&db.wiki, "Alice"), Some(0));
    assert_eq!(find_wiki(&db.wiki, "@ALICE_ART"), Some(0), "alias lookup");
    assert_eq!(find_wiki(&db.wiki, "genshin"), Some(1), "alias lookup");
    assert_eq!(find_wiki(&db.wiki, "di"), Some(2));
    assert_eq!(find_wiki(&db.wiki, "unknown"), None);
    assert_eq!(find_wiki(&db.wiki, ""), None);

    let entries = wiki_with_counts(&db);
    assert_eq!(entries.len(), db.wiki.len());
    assert_eq!(entries[0]["id"], json!("w1"));
    assert_eq!(entries[0]["name"], json!("Alice"));
    assert_eq!(entries[0]["type"], json!("artist"));
    assert_eq!(entries[0]["aliases"], json!(["@alice_art"]));
    assert_eq!(entries[0]["notes"], json!("painter"), "flattened extra survives");
    assert_eq!(entries[0]["total"], json!(2), "artist field of i1 + i3");
    assert_eq!(entries[1]["total"], json!(2), "fandom field of i1 + i2");
    assert_eq!(entries[2]["total"], json!(1), "i5 has the Diana tag");
    for entry in &entries {
        assert!(entry.get("total").is_some());
    }

    // Aliases participate in counting (an alias used as a tag/artist/fandom).
    let db2 = make_db_with(
        vec![
            item_json("a1", json!({"artist": "@alice_art"})),
            item_json("a2", json!({"fandom": "Genshin"})),
            item_json("a3", json!({"tags": ["Di"]})),
        ],
        fixture_wiki().clone(),
        Vec::new(),
        json!({}),
    );
    let counts = wiki_with_counts(&db2);
    assert_eq!(counts[0]["total"], json!(1));
    assert_eq!(counts[1]["total"], json!(1));
    assert_eq!(counts[2]["total"], json!(1));
}

/// Small in-memory Db used by the merge tests: an "Old Tag" page with an
/// alias, a "New Tag" target page, and a third page implicated by the source.
fn merge_fixture_db() -> Db {
    make_db_with(
        vec![
            item_json("m1", json!({
                "artist": "Old Tag",
                "fandom": "Keep",
                "tags": ["Old Tag", "keep", "@old_handle"],
            })),
            item_json("m2", json!({
                "fandom": "Old Tag",
                "artist": "Other",
                "tags": ["other"],
            })),
            item_json("m3", json!({"artist": "Other", "tags": ["keep"]})),
        ],
        vec![
            json!({"id": "tgt", "name": "New Tag", "type": "general",
                   "aliases": ["new_alias"], "implications": ["x"]}),
            json!({"id": "src", "name": "Old Tag", "type": "general",
                   "aliases": ["@old_handle"], "implications": ["New Tag", "y"]}),
            json!({"id": "third", "name": "Third", "aliases": [],
                   "implications": ["Old Tag"]}),
        ],
        vec![],
        json!({"Old Tag": "character", "keep": "general"}),
    )
}

/// Everything a merge can change, as a comparable snapshot (Db is not Clone).
fn merge_snapshot(db: &Db) -> Value {
    json!({
        "items": db.items.iter().map(|i| json!([i.artist, i.fandom, i.tags])).collect::<Vec<_>>(),
        "wiki": db.wiki.iter().map(|e| json!([e.name, e.aliases, e.implications])).collect::<Vec<_>>(),
        "cats": db.config.tagCategories,
    })
}

#[test]
fn merge_tag_rewrites_references_and_folds_source_aliases_into_target() {
    let mut db = merge_fixture_db();

    let summary = merge_tag(&mut db, "Old Tag", "New Tag");
    assert_eq!(
        summary,
        MergeSummary {
            items_changed: 2,
            aliases_added: 2,
            entries_touched: 2,
            tag_categories_changed: true,
        }
    );

    // Item artists/fandoms/tags and the category key follow the target.
    assert_eq!(db.items[0].artist, "New Tag");
    assert_eq!(db.items[0].tags, sv(&["New Tag", "keep", "@old_handle"]));
    assert_eq!(db.items[1].fandom, "New Tag");
    assert_eq!(db.items[2].artist, "Other", "unrelated items are untouched");
    assert_eq!(db.items[2].tags, sv(&["keep"]));
    assert_eq!(
        db.config.tagCategories.get("New Tag"),
        Some(&json!("character"))
    );
    assert!(db.config.tagCategories.get("Old Tag").is_none());

    // The source identity becomes aliases of the target page; old lookups
    // resolve to it. The source page is kept, not deleted.
    assert_eq!(
        db.wiki[0].aliases,
        sv(&["new_alias", "Old Tag", "@old_handle"])
    );
    assert_eq!(db.wiki.len(), 3, "merge never deletes wiki entries");
    assert_eq!(find_wiki(&db.wiki, "Old Tag"), Some(0));
    assert_eq!(find_wiki(&db.wiki, "@old_handle"), Some(0));
    assert_eq!(db.wiki[1].implications, sv(&["New Tag", "y"]));
    assert_eq!(db.wiki[2].implications, sv(&["New Tag"]), "third page implication follows");
    assert_eq!(db.wiki[0].implications, sv(&["x"]), "unrelated implications are untouched");
}

#[test]
fn merge_tag_is_idempotent() {
    let mut db = merge_fixture_db();
    let first = merge_tag(&mut db, "Old Tag", "New Tag");
    assert!(first.items_changed > 0 && first.aliases_added > 0);
    let before = merge_snapshot(&db);

    let second = merge_tag(&mut db, "Old Tag", "New Tag");
    assert_eq!(second, MergeSummary::default(), "repeating the merge is a no-op");
    assert_eq!(merge_snapshot(&db), before, "final state does not change");
}

#[test]
fn merge_tag_no_ops_for_empty_or_equivalent_names() {
    let mut db = merge_fixture_db();
    let before = merge_snapshot(&db);
    assert_eq!(merge_tag(&mut db, "", "New Tag"), MergeSummary::default());
    assert_eq!(merge_tag(&mut db, "Old Tag", ""), MergeSummary::default());
    assert_eq!(
        merge_tag(&mut db, "Old Tag", "  old   TAG "),
        MergeSummary::default(),
        "names equal by wiki_key are the same name"
    );
    assert_eq!(merge_snapshot(&db), before);
}

#[test]
fn merge_tag_without_target_page_renames_references_but_adds_no_aliases() {
    let mut db = make_db_with(
        vec![item_json("x1", json!({"tags": ["Old Tag", "keep"]}))],
        vec![json!({"id": "src", "name": "Old Tag", "aliases": ["alias"]})],
        vec![],
        json!({}),
    );
    let summary = merge_tag(&mut db, "Old Tag", "New Tag");
    assert_eq!(
        summary,
        MergeSummary {
            items_changed: 1,
            aliases_added: 0,
            entries_touched: 0,
            tag_categories_changed: false,
        }
    );
    assert_eq!(db.items[0].tags, sv(&["New Tag", "keep"]));
    assert_eq!(db.wiki.len(), 1);
}

/* ------------------------------------------------------------------ */
/* paths                                                              */
/* ------------------------------------------------------------------ */

fn test_root() -> &'static Path {
    if cfg!(windows) {
        Path::new(r"C:\archive")
    } else {
        Path::new("/archive")
    }
}

#[test]
fn from_stored_path_handles_forward_slashes_and_rejects_escapes() {
    let root = test_root();
    let nested = root.join("Fandom").join("Artist").join("file.png");
    assert_eq!(from_stored_path(root, "Fandom/Artist/file.png").unwrap(), nested);
    assert_eq!(
        from_stored_path(root, "Fandom\\Artist\\file.png").unwrap(),
        nested,
        "backslashes are separators too"
    );
    assert_eq!(
        from_stored_path(root, "Fandom///Artist\\\\file.png").unwrap(),
        nested,
        "separator runs collapse"
    );
    assert_eq!(
        from_stored_path(root, "a/../b.png").unwrap(),
        root.join("b.png"),
        "an internal '..' that stays inside is fine"
    );

    for stored in ["../secret.png", "a/../../secret.png", "..", "../"] {
        assert_eq!(
            from_stored_path(root, stored),
            Err("Path escapes archive root".to_string()),
            "stored path {stored:?} must be rejected"
        );
    }
    assert_eq!(
        from_stored_path(root, if cfg!(windows) { r"C:\elsewhere\file.png" } else { "/elsewhere/file.png" }),
        Err("Path escapes archive root".to_string()),
        "absolute paths outside the root are rejected"
    );
}

#[test]
fn to_stored_path_round_trips_and_escapes_are_refused() {
    let root = test_root();
    for stored in ["Fandom/Artist/file.png", "a/../b.png"] {
        let absolute = from_stored_path(root, stored).unwrap();
        let back = to_stored_path(root, &absolute);
        assert_eq!(back, if stored == "a/../b.png" { "b.png" } else { stored });
        assert_eq!(from_stored_path(root, &back).unwrap(), absolute);
    }
    assert_eq!(to_stored_path(root, &root.join("Fandom")), "Fandom");

    let outside = if cfg!(windows) {
        Path::new(r"C:\elsewhere\file.png").to_path_buf()
    } else {
        Path::new("/elsewhere/file.png").to_path_buf()
    };
    let relative = to_stored_path(root, &outside);
    assert_eq!(relative, "../elsewhere/file.png");
    assert_eq!(
        from_stored_path(root, &relative),
        Err("Path escapes archive root".to_string()),
        "a round-trip cannot reopen an escape"
    );
}

/* ------------------------------------------------------------------ */
/* search: query operators, aliases and sub-parsers                   */
/* ------------------------------------------------------------------ */

#[test]
fn filter_items_all_field_operator_aliases() {
    let db = fixture_db();
    // artist / artisttag (artist field or artist-category tag)
    assert_eq!(id_set(&db, "q=artist:alice"), sv(&["i1", "i3"]));
    assert_eq!(id_set(&db, "q=artisttag:alice"), sv(&["i1", "i3"]));
    assert_eq!(id_set(&db, "q=artist:bob"), sv(&["i2"]));
    // copyright family: series / fandom / copy / copyright (wiki alias resolves)
    for key in ["series", "fandom", "copy", "copyright"] {
        assert_eq!(
            id_set(&db, &format!("q={key}:genshin")),
            sv(&["i1", "i2"]),
            "{key}: resolves the Genshin alias to the copyright tag"
        );
    }
    assert_eq!(id_set(&db, "q=fandom:original"), sv(&["i3", "i4"]));
    // character family: char / character, wiki alias + tagCategories override
    assert_eq!(id_set(&db, "q=char:diana"), sv(&["i5"]));
    assert_eq!(id_set(&db, "q=character:diana"), sv(&["i5"]));
    assert_eq!(id_set(&db, "q=char:di"), sv(&["i5"]), "wiki alias");
    assert_eq!(id_set(&db, "q=char:water"), sv(&["i3"]), "tagCategories override");
    // general family: general / tag / tags
    for key in ["general", "tag", "tags"] {
        assert_eq!(id_set(&db, &format!("q={key}:sunset")), sv(&["i1", "i5"]));
    }
    // rating family: s/q/e plus long aliases
    for key in ["rating", "contentrating"] {
        assert_eq!(id_set(&db, &format!("q={key}:s")), sv(&["i1", "i4"]));
        assert_eq!(id_set(&db, &format!("q={key}:safe")), sv(&["i1", "i4"]));
        assert_eq!(id_set(&db, &format!("q={key}:q")), sv(&["i2", "i5"]));
        assert_eq!(id_set(&db, &format!("q={key}:suggestive")), sv(&["i2", "i5"]));
        assert_eq!(id_set(&db, &format!("q={key}:e")), sv(&["i3"]));
        assert_eq!(id_set(&db, &format!("q={key}:explicit")), sv(&["i3"]));
    }
    // fav family: yes/true/1 vs no/false/0
    for key in ["fav", "favorite"] {
        for value in ["yes", "true", "1"] {
            assert_eq!(
                id_set(&db, &format!("q={key}:{value}")),
                sv(&["i1", "i3", "i5"])
            );
        }
        for value in ["no", "false", "0"] {
            assert_eq!(id_set(&db, &format!("q={key}:{value}")), sv(&["i2", "i4"]));
        }
    }
    // collection / pool, by id and by lowercased collection name
    assert_eq!(id_set(&db, "q=collection:col1"), sv(&["i1", "i3"]));
    assert_eq!(id_set(&db, "q=pool:col1"), sv(&["i1", "i3"]));
    // name lookup is keyed by collection id, so a bare display name does not resolve
    assert_eq!(id_set(&db, "q=collection:favorites"), Vec::<String>::new());
    assert_eq!(id_set(&db, "q=pool:favorites"), Vec::<String>::new());
    // source / src / handle search sourceUrl + sourceHandle (and sourceAuthor)
    for key in ["source", "src", "handle"] {
        assert_eq!(id_set(&db, &format!("q={key}:example.com")), sv(&["i2"]));
        assert_eq!(id_set(&db, &format!("q={key}:@alice_art")), sv(&["i1"]));
    }
    // type matches kind or a mime substring
    assert_eq!(id_set(&db, "q=type:image"), sv(&["i1", "i2", "i4", "i5"]));
    assert_eq!(id_set(&db, "q=type:video"), sv(&["i3"]));
    assert_eq!(id_set(&db, "q=type:mp4"), sv(&["i3"]));
}

#[test]
fn filter_items_size_operators_and_units() {
    let db = fixture_db();
    // fixture sizes: i1=100, i2=3000, i3=5000, i4=50, i5=2000
    assert_eq!(id_set(&db, "q=size:>=100"), sv(&["i1", "i2", "i3", "i5"]));
    assert_eq!(id_set(&db, "q=size:>100"), sv(&["i2", "i3", "i5"]));
    assert_eq!(id_set(&db, "q=size:<=100"), sv(&["i1", "i4"]));
    assert_eq!(id_set(&db, "q=size:<100"), sv(&["i4"]));
    assert_eq!(id_set(&db, "q=size:=3000"), sv(&["i2"]));
    assert_eq!(id_set(&db, "q=size:3000"), sv(&["i2", "i3"]), "bare number is >=");
    // 1024-based, case-insensitive units
    assert_eq!(id_set(&db, "q=size:1kb"), sv(&["i2", "i3", "i5"]));
    assert_eq!(id_set(&db, "q=size:>=2kb"), sv(&["i2", "i3"]), "2048 bytes");
    assert_eq!(id_set(&db, "q=size:<=2KB"), sv(&["i1", "i4", "i5"]));
    assert_eq!(id_set(&db, "q=size:>=1.5kb"), sv(&["i2", "i3", "i5"]), "1536 bytes");
    assert_eq!(id_set(&db, "q=size:1mb"), Vec::<String>::new(), "no item >= 1 MiB");
    assert_eq!(id_set(&db, "q=size:1gb"), Vec::<String>::new());
    assert_eq!(id_set(&db, "q=size:1tb"), Vec::<String>::new());
    // aliases
    assert_eq!(id_set(&db, "q=filesize:>=100"), sv(&["i1", "i2", "i3", "i5"]));
    assert_eq!(id_set(&db, "q=bytes:>4000"), sv(&["i3"]));
    // malformed predicates match nothing
    for value in ["10.", "abc", ">=1xb", ">=", "1.5.5mb", "-100"] {
        assert_eq!(
            id_set(&db, &format!("q=size:{value}")),
            Vec::<String>::new(),
            "size:{value}"
        );
    }
}

#[test]
fn filter_items_date_boundaries_and_aliases() {
    let db = fixture_db();
    // addedAt: i3=2022-06-01, i5=2023-01-01, i1=2024-01-01, i2=2024-03-01, i4=2025-01-01
    for key in ["after", "since"] {
        assert_eq!(id_set(&db, &format!("q={key}:2024-01-01")), sv(&["i1", "i2", "i4"]));
        assert_eq!(id_set(&db, &format!("q={key}:2024/01/01")), sv(&["i1", "i2", "i4"]));
    }
    for key in ["before", "until"] {
        assert_eq!(
            id_set(&db, &format!("q={key}:2024-01-01")),
            sv(&["i1", "i3", "i5"]),
            "i5 (2023-01-01) is also on or before the boundary"
        );
        assert_eq!(id_set(&db, &format!("q={key}:2022-06-01")), sv(&["i3"]));
    }
    // an impossible date matches nothing in either direction
    assert_eq!(id_set(&db, "q=after:2023-02-29"), Vec::<String>::new());
    assert_eq!(id_set(&db, "q=before:2023-02-29"), Vec::<String>::new());
    // compact and 1-digit forms normalize the same way
    assert_eq!(id_set(&db, "q=after:20240101"), sv(&["i1", "i2", "i4"]));
    assert_eq!(id_set(&db, "q=since:2024-1-1"), sv(&["i1", "i2", "i4"]));
}

#[test]
fn filter_items_malformed_unknown_and_negated_tokens() {
    let db = fixture_db();
    let all = sv(&["i1", "i2", "i3", "i4", "i5"]);
    // unknown keys fall through to the free-text haystack using the value
    assert_eq!(id_set(&db, "q=foobar:sunset"), sv(&["i1", "i5"]));
    // a leading colon is not a key:value separator (colon > 0 guard)
    assert_eq!(id_set(&db, "q=%3Asunset"), Vec::<String>::new());
    // empty values match before negation, for every key kind
    for query in ["q=artist:", "q=tag:", "q=size:", "q=unknown:"] {
        assert_eq!(id_set(&db, query), all, "empty value in {query}");
    }
    // unterminated quote still produces a text token
    assert_eq!(id_set(&db, "q=%22moonlit"), sv(&["i2"]));
    // quoted key:value tokens, including negation
    assert_eq!(id_set(&db, "q=%22rating:s%22"), sv(&["i1", "i4"]));
    assert_eq!(id_set(&db, "q=-%22rating:s%22"), sv(&["i2", "i3", "i5"]));
    // negation across key types
    assert_eq!(id_set(&db, "q=-rating:s"), sv(&["i2", "i3", "i5"]));
    assert_eq!(id_set(&db, "q=-type:video"), sv(&["i1", "i2", "i4", "i5"]));
    assert_eq!(id_set(&db, "q=-collection:col1"), sv(&["i2", "i4", "i5"]));
    assert_eq!(id_set(&db, "q=-source:example.com"), sv(&["i1", "i3", "i4", "i5"]));
    assert_eq!(id_set(&db, "q=-size:%3E100+-fav:yes"), sv(&["i4"]));
    // multiple tokens are ANDed
    assert_eq!(id_set(&db, "q=artist:alice+rating:s"), sv(&["i1"]));
}

#[test]
fn normalize_search_date_formats_leap_years_and_rollover() {
    let cases: &[(&str, Option<&str>)] = &[
        ("2024-01-01", Some("2024-01-01")),
        ("2024/01/01", Some("2024-01-01")),
        ("2024.01.01", Some("2024-01-01")),
        ("20240101", Some("2024-01-01")),
        ("2024-2-3", Some("2024-02-03")),
        ("2024-1-1", Some("2024-01-01")),
        ("2024-12", Some("2024-01-02")), // greedy month backtracks to 1/2
        ("2024-02-29", Some("2024-02-29")),
        ("2000-02-29", Some("2000-02-29")), // century leap year
        ("0100-01-01", Some("0100-01-01")), // year 100 is the first that round-trips
        (" 2024-01-01 ", Some("2024-01-01")),
        ("2023-02-29", None), // non-leap year
        ("1900-02-29", None), // century non-leap year
        ("2024-02-30", None), // rollover is rejected
        ("2024-13-01", None),
        ("2024-00-10", None),
        ("2024-01-00", None),
        ("0099-01-01", None), // JS maps years 0-99 to 1900+ so it cannot round-trip
        ("2024", None),
        ("2024-01-011", None),
        ("abcd-01-01", None),
        ("", None),
    ];
    for (raw, expected) in cases {
        assert_eq!(
            normalize_search_date(raw).as_deref(),
            *expected,
            "normalize_search_date({raw:?})"
        );
    }
}

/* ------------------------------------------------------------------ */
/* paths: template rendering + sanitization                           */
/* ------------------------------------------------------------------ */

#[test]
fn safe_segment_sanitizes_separators_dots_reserved_and_length() {
    assert_eq!(safe_segment("  Alice  ", "FB"), "Alice");
    assert_eq!(safe_segment("a/b\\c:d", "FB"), "a_b_c_d");
    assert_eq!(safe_segment("a<b>c\"d|e?f*g", "FB"), "a_b_c_d_e_f_g");
    assert_eq!(safe_segment("a\u{0001}b\u{001f}c", "FB"), "a_b_c");
    assert_eq!(safe_segment("..", "FB"), "FB");
    assert_eq!(safe_segment(".", "FB"), "FB");
    assert_eq!(safe_segment("   ", "FB"), "FB");
    assert_eq!(safe_segment("", "FB"), "FB");
    assert_eq!(safe_segment("file...", "FB"), "file");
    assert_eq!(safe_segment("  a   b  ", "FB"), "a b", "whitespace runs collapse");
    assert_eq!(safe_segment("\u{feff}hello", "FB"), "hello", "BOM is whitespace");
    for reserved in ["CON", "con.txt", "PRN", "AUX", "NUL", "COM1", "com9.log", "LPT1", "lpt9"] {
        assert_eq!(
            safe_segment(reserved, "FB"),
            format!("_{reserved}"),
            "Windows device name {reserved}"
        );
    }
    for not_reserved in ["CONSOLE", "COM0", "LPTX", "auxiliary"] {
        assert_eq!(safe_segment(not_reserved, "FB"), not_reserved);
    }
    let long = "a".repeat(100);
    assert_eq!(safe_segment(&long, "FB"), "a".repeat(90), "truncate to 90 chars");
}

#[test]
fn tokens_for_derives_every_non_time_token() {
    let cfg = Config {
        defaultFandom: "Untagged".to_string(),
        defaultArtist: "Unknown".to_string(),
        defaultContentRating: "safe".to_string(),
        ..Config::default()
    };
    let meta = json!({
        "fandom": "Genshin Impact",
        "artist": "Alice",
        "title": "Sunset Sketch",
        "tags": ["red_hair", "Alice", "Genshin Impact"],
        "rating": 5,
        "contentRating": "explicit"
    });
    let t = tokens_for(&meta, "My Photo.PNG", &cfg);
    assert_eq!(t.filename, "My Photo.PNG");
    assert_eq!(t.name, "My Photo");
    assert_eq!(t.ext, "png");
    assert_eq!(t.fandom, "Genshin Impact");
    assert_eq!(t.artist, "Alice");
    assert_eq!(t.title, "Sunset Sketch");
    assert_eq!(t.tag, "red_hair");
    assert_eq!(t.tags, "red_hair-Alice-Genshin Impact");
    assert_eq!(t.rating, "5");
    assert_eq!(t.content_rating, "explicit");
    assert_eq!(t.kind, "Images");
    // Time tokens are variable; only their shape is stable (no fixed date here).
    assert_eq!(t.year.len(), 4);
    assert_eq!(t.month.len(), 2);
    assert_eq!(t.day.len(), 2);
    assert_eq!(t.date.len(), 10);
    assert_eq!(&t.date[4..5], "-");
    assert_eq!(&t.date[7..8], "-");

    let video = tokens_for(&json!({}), "clip.MP4", &cfg);
    assert_eq!(video.ext, "mp4");
    assert_eq!(video.kind, "Videos");
    assert_eq!(video.filename, "clip.MP4");
    assert_eq!(video.name, "clip");
    assert_eq!(video.fandom, "Untagged", "empty fandom uses the configured fallback");
    assert_eq!(video.artist, "Unknown");
    assert_eq!(video.content_rating, "safe", "missing contentRating uses the default");
    assert_eq!(video.rating, "0", "missing/falsy rating is 0");
    assert_eq!(video.tag, "");
    assert_eq!(video.tags, "");

    let no_ext = tokens_for(&json!({}), "noext", &cfg);
    assert_eq!(no_ext.ext, "bin");
    assert_eq!(no_ext.filename, "noext");
}

#[test]
fn relative_path_for_renders_templates_and_sanitizes_parts() {
    let cfg = Config {
        organizeTemplate: String::new(),
        defaultFandom: "Untagged".to_string(),
        defaultArtist: "Unknown".to_string(),
        ..Config::default()
    };
    let meta = json!({
        "fandom": "Genshin Impact",
        "artist": "Alice",
        "title": "Sunset Sketch",
        "tags": ["red_hair", "Alice", "Genshin Impact"],
        "rating": 5
    });
    assert_eq!(
        relative_path_for(&meta, "My Photo.PNG", &cfg),
        "Genshin Impact/Alice/My Photo.PNG",
        "default template"
    );

    let custom = |template: &str| Config {
        organizeTemplate: template.to_string(),
        ..cfg.clone()
    };
    assert_eq!(
        relative_path_for(&meta, "My Photo.PNG", &custom("{fandom}/{artist}/{title}/{tag}/{name}.{ext}")),
        "Genshin Impact/Alice/Sunset Sketch/red_hair/My Photo.png"
    );
    assert_eq!(
        relative_path_for(&meta, "My Photo.PNG", &custom("{fandom}/{name}")),
        "Genshin Impact/My Photo.png",
        "a missing extension on the last part is appended"
    );
    // unknown and unterminated tokens stay literal
    assert_eq!(
        relative_path_for(&meta, "My Photo.PNG", &custom("{bogus}/{fandom}/{filename}")),
        "{bogus}/Genshin Impact/My Photo.PNG"
    );
    assert_eq!(
        relative_path_for(&meta, "My Photo.PNG", &custom("{fandom/{filename}")),
        "{fandom/My Photo.PNG"
    );
    // '..' parts are dropped and reserved device names are prefixed
    assert_eq!(
        relative_path_for(&meta, "My Photo.PNG", &custom("../{fandom}/../{filename}")),
        "Genshin Impact/My Photo.PNG"
    );
    assert_eq!(
        relative_path_for(&meta, "My Photo.PNG", &custom("CON/{filename}")),
        "_CON/My Photo.PNG"
    );
    // every time token renders (format only; no fixed date asserted)
    let dated = relative_path_for(&meta, "My Photo.PNG", &custom("{year}/{month}/{day}/{date}/{filename}"));
    let parts: Vec<&str> = dated.split('/').collect();
    assert_eq!(parts.len(), 5);
    assert_eq!(parts[0].len(), 4);
    assert_eq!(parts[1].len(), 2);
    assert_eq!(parts[2].len(), 2);
    assert_eq!(parts[3].len(), 10);
    assert_eq!(parts[4], "My Photo.PNG");
}

/* ------------------------------------------------------------------ */
/* media: phash helpers + duplicate groups                            */
/* ------------------------------------------------------------------ */

#[test]
fn phash_hex_parsing_and_hamming_distance() {
    assert!(phash_hex_valid("0123456789abcdef"));
    assert!(phash_hex_valid("0000000000000000"));
    assert!(!phash_hex_valid("0123456789ABCDEF"), "uppercase is invalid");
    assert!(!phash_hex_valid("0123456789abcde"), "15 digits");
    assert!(!phash_hex_valid("0123456789abcdef0"), "17 digits");
    assert!(!phash_hex_valid("zzzzzzzzzzzzzzzz"));
    assert!(!phash_hex_valid(""));

    assert_eq!(phash_value("0123456789abcdef"), Some(0x0123_4567_89ab_cdef));
    assert_eq!(phash_value("ffffffffffffffff"), Some(u64::MAX));
    assert_eq!(phash_value("0000000000000000"), Some(0));
    assert_eq!(phash_value("abcdef"), None);
    assert_eq!(phash_value("0123456789ABCDEF"), None);

    assert_eq!(phash_distance(0, 0), 0);
    assert_eq!(phash_distance(0, u64::MAX), 64);
    assert_eq!(phash_distance(u64::MAX, u64::MAX), 0);
    assert_eq!(phash_distance(0x01, 0x11), 1);
    assert_eq!(phash_distance(0xf0, 0x0f), 8, "boundary: still a near duplicate");
    assert_eq!(phash_distance(0x1ff, 0), 9, "just over the near-duplicate threshold");
}

#[test]
fn find_duplicate_groups_exact_hash_grouping_and_keep() {
    let db = make_db_with(
        vec![
            item_json("d1", json!({"hash": "aaa", "size": 100, "width": 100, "height": 100, "addedAt": "2024-01-01T00:00:00.000Z"})),
            item_json("d2", json!({"hash": "aaa", "size": 200, "width": 200, "height": 200, "addedAt": "2024-02-01T00:00:00.000Z"})),
            item_json("d3", json!({"hash": "bbb", "size": 50})),
            item_json("d4", json!({"hash": "aaa", "size": 300, "width": 300, "height": 300, "addedAt": "2024-03-01T00:00:00.000Z"})),
            item_json("d5", json!({"hash": "", "size": 10})),
        ],
        Vec::new(),
        Vec::new(),
        json!({}),
    );
    let report = find_duplicate_groups(&db);
    let exact = report["exact"].as_array().unwrap();
    assert_eq!(exact.len(), 1, "only the 'aaa' hash has two or more members");
    let group = &exact[0];
    let members: Vec<&str> = group["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["id"].as_str().unwrap())
        .collect();
    assert_eq!(members, vec!["d1", "d2", "d4"], "first-seen hash order");
    assert_eq!(group["keepId"], json!("d4"));
    assert_eq!(group["keepReason"], json!("largest file"));
    assert_eq!(report["near"], json!([]), "no phashes -> no near groups");
    assert_eq!(report["missing"], json!(5), "every image still lacks a fingerprint");
}

#[test]
fn find_duplicate_groups_near_phashes_and_missing_count() {
    let db = make_db_with(
        vec![
            item_json("n1", json!({"hash": "", "phash": "0000000000000000", "size": 10})),
            item_json("n2", json!({"hash": "", "phash": "0000000000000001", "size": 20})),
            item_json("n3", json!({"hash": "", "phash": "ffffffffffffff00", "size": 30})),
            item_json("n4", json!({"hash": "", "phash": "ffffffffffffff01", "size": 40})),
            item_json("n5", json!({"hash": "", "phash": "000000000000ffff", "size": 50})),
            item_json("n6", json!({"hash": "", "size": 60})),
        ],
        Vec::new(),
        Vec::new(),
        json!({}),
    );
    let report = find_duplicate_groups(&db);
    assert_eq!(report["exact"], json!([]));
    let near = report["near"].as_array().unwrap();
    assert_eq!(near.len(), 2, "two clusters; n5 is a singleton and n6 has no phash");
    fn members(group: &Value) -> Vec<&str> {
        group["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["id"].as_str().unwrap())
            .collect()
    }
    assert_eq!(members(&near[0]), vec!["n1", "n2"]);
    assert_eq!(near[0]["keepId"], json!("n2"));
    assert_eq!(members(&near[1]), vec!["n3", "n4"]);
    assert_eq!(near[1]["keepId"], json!("n4"));
    assert_eq!(report["missing"], json!(1), "only n6 still needs a fingerprint");
}

/* ------------------------------------------------------------------ */
/* media: panorama tile combination                                   */
/* ------------------------------------------------------------------ */

/// Generate a tiny solid-color PNG with the `image` crate for combine tests.
fn test_png(dir: &Path, name: &str, width: u32, height: u32, color: image::Rgba<u8>) -> PathBuf {
    let path = dir.join(name);
    image::RgbaImage::from_pixel(width, height, color)
        .save(&path)
        .expect("write generated test PNG");
    path
}

#[test]
fn combine_images_concatenates_horizontally_and_normalizes_sizes() {
    let tmp = TempArchive::new("combine-horizontal");
    let red = test_png(tmp.root(), "red.png", 4, 2, image::Rgba([255, 0, 0, 255]));
    let blue = test_png(tmp.root(), "blue.png", 2, 1, image::Rgba([0, 0, 255, 255]));

    // Common height is the largest one (2); the 2x1 tile scales up to 4x2.
    let combined = combine_images(&[red, blue], false).expect("horizontal combine");
    assert_eq!((combined.width(), combined.height()), (8, 2));
    let rgba = combined.to_rgba8();
    assert_eq!(*rgba.get_pixel(1, 1), image::Rgba([255, 0, 0, 255]), "first tile stays first");
    assert_eq!(*rgba.get_pixel(6, 1), image::Rgba([0, 0, 255, 255]), "second tile follows");
}

#[test]
fn combine_images_concatenates_vertically_and_normalizes_sizes() {
    let tmp = TempArchive::new("combine-vertical");
    let red = test_png(tmp.root(), "red.png", 2, 4, image::Rgba([255, 0, 0, 255]));
    let blue = test_png(tmp.root(), "blue.png", 1, 2, image::Rgba([0, 0, 255, 255]));

    // Common width is the largest one (2); the 1x2 tile scales up to 2x4.
    let combined = combine_images(&[red, blue], true).expect("vertical combine");
    assert_eq!((combined.width(), combined.height()), (2, 8));
    let rgba = combined.to_rgba8();
    assert_eq!(*rgba.get_pixel(1, 1), image::Rgba([255, 0, 0, 255]));
    assert_eq!(*rgba.get_pixel(1, 6), image::Rgba([0, 0, 255, 255]));
}

#[test]
fn combine_images_rejects_empty_input() {
    let err = combine_images(&[], false).expect_err("empty input fails");
    assert!(err.contains("No images"), "{err}");
}

#[test]
fn combine_images_rejects_output_over_the_dimension_cap() {
    let tmp = TempArchive::new("combine-cap");
    let a = test_png(tmp.root(), "a.png", 9_000, 1, image::Rgba([1, 2, 3, 255]));
    let b = test_png(tmp.root(), "b.png", 9_000, 1, image::Rgba([4, 5, 6, 255]));

    // 18000 > 16384: the cap is reported instead of allocating a huge canvas.
    let err = combine_images(&[a, b], false).expect_err("over-cap combine fails");
    assert!(err.contains("16384"), "{err}");
}

#[test]
fn combine_images_reports_decode_errors_with_the_file_name() {
    let tmp = TempArchive::new("combine-broken");
    let broken = tmp.write("broken.png", b"not a real png");

    let err = combine_images(&[broken], false).expect_err("broken image fails");
    assert!(err.contains("broken.png"), "{err}");
}

/* ------------------------------------------------------------------ */
/* store: backup naming (public helpers, no I/O)                      */
/* ------------------------------------------------------------------ */

#[test]
fn backup_name_regex_accepts_only_timestamped_json_names() {
    assert!(backup_name_re("archive-20240101-120000.json"));
    assert!(backup_name_re("archive-20240229-235959.json"));
    for bad in [
        "archive-20240101-12000.json",
        "archive-20240101-120000.txt",
        "archive-2024-01-01-120000.json",
        "backup-20240101-120000.json",
        "archive-2024010a-120000.json",
        "archive-20240101-12a000.json",
        "archive-20240101-120000.json.bak",
        "archive-20240101-120000.JSON",
    ] {
        assert!(!backup_name_re(bad), "reject {bad}");
    }
}

#[test]
fn parse_backup_stamp_ms_matches_local_calendar_and_rejects_bad_dates() {
    let expected = |year, month, day, hour, minute, second| {
        let naive = chrono::NaiveDate::from_ymd_opt(year, month, day)
            .unwrap()
            .and_hms_opt(hour, minute, second)
            .unwrap();
        chrono::Local
            .from_local_datetime(&naive)
            .single()
            .unwrap()
            .timestamp_millis()
    };
    assert_eq!(
        parse_backup_stamp_ms("archive-20240101-120000.json"),
        Some(expected(2024, 1, 1, 12, 0, 0))
    );
    assert_eq!(
        parse_backup_stamp_ms("archive-20240229-235959.json"),
        Some(expected(2024, 2, 29, 23, 59, 59))
    );
    assert_eq!(
        parse_backup_stamp_ms("archive-20200101-000000.json"),
        Some(expected(2020, 1, 1, 0, 0, 0))
    );
    assert_eq!(
        parse_backup_stamp_ms("archive-20000229-120000.json"),
        Some(expected(2000, 2, 29, 12, 0, 0)),
        "2000 is a leap year"
    );
    assert_eq!(parse_backup_stamp_ms("archive-20240230-120000.json"), None);
    assert_eq!(parse_backup_stamp_ms("archive-20230229-120000.json"), None);
    assert_eq!(parse_backup_stamp_ms("archive-19000229-120000.json"), None);
    assert_eq!(parse_backup_stamp_ms("not-a-backup.json"), None);
}

/* ------------------------------------------------------------------ */
/* remote: link URL parsing + FxTwitter payload                       */
/* ------------------------------------------------------------------ */

#[test]
fn parse_tweet_url_accepts_all_bases_aliases_and_short_links() {
    let parse = |raw: &str| Url::parse(raw).ok().and_then(|url| parse_tweet_url(&url));
    for host in [
        "twitter.com",
        "x.com",
        "fxtwitter.com",
        "fixupx.com",
        "vxtwitter.com",
        "fixvx.com",
    ] {
        assert!(
            parse(&format!("https://{host}/Alice/status/1234567890")).is_some(),
            "host {host}"
        );
        assert!(
            parse(&format!("https://www.{host}/Alice/status/1234567890")).is_some(),
            "www.{host}"
        );
        assert!(
            parse(&format!("https://sub.{host}/Alice/status/1234567890")).is_some(),
            "subdomain of {host}"
        );
    }
    assert!(parse("https://X.com/Alice/statuses/123").is_some(), "statuses alias + case");
    // short links deliberately have no host restriction (server.js parity);
    // the short grammar is /i/<web|status>/<digits>
    assert!(parse("https://example.org/i/web/98765").is_some());
    assert!(parse("https://example.org/i/status/98765").is_some());
    for bad in [
        "https://youtube.com/Alice/status/123",
        "https://x.com/Alice/status/abc",
        "https://x.com/Alice/status/",
        "https://x.com/",
        "https://x.com/i/web/abc",
        "https://example.org/i/web/status/",
        "https://example.org/i/web/status/98765", // "status" is not the id segment
        "https://x.com/Alice/retweet/123",
    ] {
        assert!(parse(bad).is_none(), "reject {bad}");
    }
}

#[test]
fn media_url_for_rewrites_twitter_name_param_only() {
    assert_eq!(
        media_url_for("https://pbs.twimg.com/media/abc?name=small&format=jpg"),
        "https://pbs.twimg.com/media/abc?name=orig&format=jpg"
    );
    assert_eq!(
        media_url_for("https://pbs.twimg.com/media/abc?format=jpg"),
        "https://pbs.twimg.com/media/abc?format=jpg",
        "no name param -> unchanged"
    );
    assert_eq!(
        media_url_for("https://example.com/img?name=small"),
        "https://example.com/img?name=small",
        "other host -> unchanged"
    );
    assert_eq!(media_url_for("not a url"), "not a url");
}

#[test]
fn fxtwitter_link_info_maps_photos_gifs_and_mp4_formats() {
    let tweet =
        parse_tweet_url(&Url::parse("https://x.com/Alice/status/1234567890").unwrap()).unwrap();
    let payload = json!({
        "author": {"screen_name": "realhandle", "name": "Real Name"},
        "text": "hello world",
        "created_at": "2024-01-01T00:00:00Z",
        "media": {
            "photos": [
                {"url": "https://pbs.twimg.com/media/abc?name=small", "type": "photo",
                 "width": 100, "height": 200, "altText": "a photo"},
                {"url": "https://example.com/gif.gif", "type": "gif"}
            ],
            "all": [
                {"url": "https://pbs.twimg.com/media/abc?name=small", "type": "photo"}
            ],
            "videos": [
                {"url": "https://example.com/fallback.mov",
                 "thumbnail_url": "https://example.com/thumb.jpg",
                 "formats": [
                     {"container": "m3u8", "url": "https://example.com/hls.m3u8"},
                     {"container": "mp4", "url": "https://example.com/video.mp4"}
                 ],
                 "width": 640, "height": 360}
            ]
        }
    });
    let info = fxtwitter_link_info(&payload, &tweet);
    assert_eq!(info.platform(), "twitter");
    assert_eq!(info.source_url(), "https://x.com/Alice/status/1234567890");
    assert_eq!(info.handle(), "realhandle", "payload author overrides the URL handle");
    assert_eq!(info.author_name(), "Real Name");
    assert_eq!(info.text(), "hello world");
    assert_eq!(info.posted_at(), "2024-01-01T00:00:00Z");
    assert_eq!(info.resolver(), "fxtwitter");

    let images = info.images();
    assert_eq!(images.len(), 3, "duplicate photo URL is deduped");
    assert_eq!(images[0]["url"], json!("https://pbs.twimg.com/media/abc?name=orig"));
    assert_eq!(images[0]["kind"], json!("image"));
    assert_eq!(images[0]["thumb"], json!("https://pbs.twimg.com/media/abc?name=small"));
    assert_eq!(images[0]["width"], json!(100));
    assert_eq!(images[0]["alt"], json!("a photo"));
    assert_eq!(images[1]["url"], json!("https://example.com/gif.gif"));
    assert_eq!(images[1]["kind"], json!("image"));
    assert_eq!(images[1]["alt"], json!(""));
    assert_eq!(images[2]["url"], json!("https://example.com/video.mp4"), "mp4 format preferred");
    assert_eq!(images[2]["kind"], json!("video"));
    assert_eq!(images[2]["thumb"], json!("https://example.com/thumb.jpg"));
    assert_eq!(images[2]["alt"], json!(""));

    // no author/created_at: fall back to the handle from the URL
    let bare = fxtwitter_link_info(&json!({"media": {"photos": []}}), &tweet);
    assert_eq!(bare.handle(), "Alice");
    assert_eq!(bare.author_name(), "");
    assert_eq!(bare.posted_at(), "");
    assert!(bare.images().is_empty());
}

/* ------------------------------------------------------------------ */
/* desktop_files + store: file-mutating paths (T-01 / T-02)             */
/* ------------------------------------------------------------------ */

/// A unique temp directory used as an absolute `archiveRoot`. Every path the
/// file-mutating helpers see is under here, never under `paths::root()`; `Drop`
/// removes the tree even if a test panics.
struct TempArchive {
    root: std::path::PathBuf,
}

impl TempArchive {
    fn new(unique: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "mobilis-test-{}-{}",
            std::process::id(),
            unique
        ));
        // Clear a stale tree from an earlier crashed run with the same pid.
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("create unique test archive root");
        Self { root }
    }

    fn root(&self) -> &Path {
        &self.root
    }

    /// Create a file at a path relative to the temp root, with parents.
    fn write(&self, relative: &str, content: &[u8]) -> std::path::PathBuf {
        let full = self.root().join(relative);
        if let Some(parent) = full.parent() {
            std::fs::create_dir_all(parent).expect("create test file parent");
        }
        std::fs::write(&full, content).expect("write test file");
        full
    }

    /// A `Db` whose archive root is this temp directory (absolute paths win in
    /// `resolve_archive_root`, so the exe-relative app root is never involved).
    fn db(&self) -> Db {
        let mut db = Db::default();
        db.config.archiveRoot = self.root().to_string_lossy().into_owned();
        db
    }
}

impl Drop for TempArchive {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// An item whose stored file lives inside a temp archive.
fn disk_item(id: &str, filename: &str, stored: &str, title: &str) -> Item {
    Item::from_lossy(item_json(id, json!({
        "filename": filename,
        "path": stored,
        "fandom": "Fandom A",
        "artist": "Alice",
        "title": title,
    })))
}

#[test]
fn move_file_creates_parents_removes_source_and_preserves_bytes() {
    let tmp = TempArchive::new("move-basic");
    let source = tmp.root().join("incoming").join("photo.png");
    let destination = tmp.root().join("a").join("b").join("photo.png");
    tmp.write("incoming/photo.png", b"PNG bytes");

    move_file(&source, &destination).expect("move succeeds");

    assert!(!source.exists(), "source is gone after the move");
    assert!(destination.is_file(), "destination exists");
    assert_eq!(std::fs::read(&destination).unwrap(), b"PNG bytes".to_vec());
    assert!(
        destination.parent().unwrap().is_dir(),
        "missing destination parents were created"
    );
    // The copy fallback uses a hidden .moving-<pid> temp name; none may remain.
    let leftovers: Vec<String> = std::fs::read_dir(destination.parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(leftovers, vec!["photo.png".to_string()]);
}

#[test]
fn move_file_missing_source_is_an_error_and_leaves_no_destination() {
    let tmp = TempArchive::new("move-missing");
    let source = tmp.root().join("incoming").join("absent.png");
    let destination = tmp.root().join("out").join("absent.png");

    let error = move_file(&source, &destination).expect_err("missing source fails");
    assert!(!error.is_empty(), "the OS error message is propagated");
    assert!(!source.exists());
    assert!(!destination.exists(), "no orphan destination is created");
}

#[test]
fn rename_preview_renders_tokens_and_suffixes_collisions() {
    let tmp = TempArchive::new("preview-collide");
    let mut db = tmp.db();
    // A file already occupying the name the template renders to.
    tmp.write("Folder/Sunset.png", b"original");
    for (id, name) in [("r1", "a.png"), ("r2", "b.png"), ("r3", "c.png")] {
        tmp.write(&format!("Folder/{name}"), b"data");
        db.items.push(disk_item(id, name, &format!("Folder/{name}"), "Sunset"));
    }

    // Known tokens (including {id}) expand; unknown keys are kept verbatim.
    let rows = rename_preview(&db, "{id}_{artist}_{title}.{ext}");
    assert_eq!(
        rows.iter().map(|row| row.new_name.as_str()).collect::<Vec<_>>(),
        vec!["r1_Alice_Sunset.png", "r2_Alice_Sunset.png", "r3_Alice_Sunset.png"]
    );
    assert_eq!(
        rows.iter().map(|row| row.old_name.as_str()).collect::<Vec<_>>(),
        vec!["a.png", "b.png", "c.png"]
    );
    assert!(rows.iter().all(|row| row.error.is_none()));

    let rows = rename_preview(&db, "{bogus}_{name}.{ext}");
    assert_eq!(rows[0].new_name, "{bogus}_a.png", "unknown tokens stay literal");

    // "Sunset.png" exists on disk; earlier rows claim -1/-2, so the next items
    // are pushed to the following free suffix. Preview must not touch disk.
    let rows = rename_preview(&db, "{title}.{ext}");
    assert_eq!(
        rows.iter().map(|row| row.new_name.as_str()).collect::<Vec<_>>(),
        vec!["Sunset-1.png", "Sunset-2.png", "Sunset-3.png"]
    );
    assert!(!tmp.root().join("Folder/Sunset-1.png").exists());
    assert!(tmp.root().join("Folder/a.png").exists());
}

#[test]
fn rename_preview_flags_error_rows_and_unchanged_rows() {
    let tmp = TempArchive::new("preview-errors");
    let mut db = tmp.db();
    tmp.write("Folder/Sunset.png", b"x");
    // Already named correctly: rendered name == current filename.
    db.items.push(disk_item("u1", "Sunset.png", "Folder/Sunset.png", "Sunset"));
    // On-disk file is absent.
    db.items.push(disk_item("m1", "gone.png", "Folder/gone.png", "Sunset"));
    // Stored path escapes the archive root.
    db.items.push(disk_item("b1", "bad.png", "../escape.png", "Sunset"));

    let rows = rename_preview(&db, "{title}.{ext}");
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].old_name, "Sunset.png");
    assert_eq!(rows[0].new_name, "Sunset.png");
    assert_eq!(rows[0].error, None, "a same-name row is not an error");
    assert_eq!(rows[1].error.as_deref(), Some("File missing on disk"));
    assert_eq!(rows[1].new_name, "Sunset.png");
    assert_eq!(rows[2].error.as_deref(), Some("Stored path is invalid"));

    let empty = rename_preview(&db, "  ");
    assert!(empty
        .iter()
        .all(|row| row.error.as_deref() == Some("A filename template is required")));
    assert!(empty.iter().all(|row| row.new_name.is_empty()));
}

#[test]
fn rename_apply_moves_files_updates_metadata_and_counts_unchanged() {
    let tmp = TempArchive::new("apply-basic");
    let mut db = tmp.db();
    tmp.write("Folder/Sunset.png", b"original");
    for (id, name, content) in [("a1", "a.png", "A"), ("b1", "b.png", "B")] {
        tmp.write(&format!("Folder/{name}"), content.as_bytes());
        db.items.push(disk_item(id, name, &format!("Folder/{name}"), "Sunset"));
    }

    let rows = rename_preview(&db, "{title}.{ext}");
    assert_eq!(rows[0].new_name, "Sunset-1.png");
    assert_eq!(rows[1].new_name, "Sunset-2.png");

    let report = rename_apply(&mut db, &rows);
    assert_eq!(report.moved, 2);
    assert_eq!(report.unchanged, 0);
    assert!(report.errors.is_empty());
    assert_eq!(
        std::fs::read(tmp.root().join("Folder/Sunset-1.png")).unwrap(),
        b"A".to_vec()
    );
    assert_eq!(
        std::fs::read(tmp.root().join("Folder/Sunset-2.png")).unwrap(),
        b"B".to_vec()
    );
    assert!(!tmp.root().join("Folder/a.png").exists());
    assert!(!tmp.root().join("Folder/b.png").exists());
    assert_eq!(db.items[0].filename, "Sunset-1.png");
    assert_eq!(db.items[0].path, "Folder/Sunset-1.png");
    assert_eq!(db.items[1].filename, "Sunset-2.png");
    assert_eq!(db.items[1].path, "Folder/Sunset-2.png");

    // Re-applying the same preview is a no-op: each target is now its source.
    let report = rename_apply(&mut db, &rows);
    assert_eq!(report.moved, 0);
    assert_eq!(report.unchanged, 2);
    assert!(report.errors.is_empty());
}

#[test]
fn rename_apply_skips_error_rows_and_reports_conflicts() {
    let tmp = TempArchive::new("apply-errors");
    let mut db = tmp.db();
    tmp.write("Folder/a.png", b"A");
    tmp.write("Folder/i2.png", b"I2");
    tmp.write("Folder/taken.png", b"TAKEN");
    db.items.push(disk_item("a1", "a.png", "Folder/a.png", "Sunset"));
    db.items.push(disk_item("i2", "i2.png", "Folder/i2.png", "Sunset"));

    let rows = vec![
        RenameRow {
            id: "a1".into(),
            old_name: "a.png".into(),
            new_name: "taken.png".into(),
            error: None,
        },
        RenameRow {
            id: "a1".into(),
            old_name: "a.png".into(),
            new_name: "ignored.png".into(),
            error: None,
        },
        RenameRow {
            id: "a1".into(),
            old_name: "a.png".into(),
            new_name: "bad.png".into(),
            error: Some("File missing on disk".into()),
        },
        RenameRow {
            id: "ghost".into(),
            old_name: "x.png".into(),
            new_name: "y.png".into(),
            error: None,
        },
        RenameRow {
            id: "i2".into(),
            old_name: "i2.png".into(),
            new_name: "a/b.png".into(),
            error: None,
        },
    ];

    let report = rename_apply(&mut db, &rows);
    assert_eq!(report.moved, 0);
    assert_eq!(report.unchanged, 0);
    assert_eq!(
        report.errors,
        vec![
            "a.png: destination already exists".to_string(),
            "ghost: Item not found".to_string(),
            "i2.png: Invalid filename".to_string(),
        ]
    );
    assert!(tmp.root().join("Folder/a.png").exists(), "failed rows leave media alone");
    assert_eq!(db.items[0].filename, "a.png");
    assert_eq!(db.items[1].filename, "i2.png");
}

#[test]
fn reorganize_moves_files_updates_metadata_and_records_missing() {
    let tmp = TempArchive::new("reorganize-basic");
    let mut db = tmp.db();
    // Shared fandom/artist so every desired path is in the same folder.
    for (id, name, present) in [
        ("o1", "o1.png", true),
        ("o2", "o2.png", true),
        ("o3", "o3.png", false),
    ] {
        if present {
            tmp.write(&format!("incoming/{name}"), id.as_bytes());
        }
        db.items.push(disk_item(id, name, &format!("incoming/{name}"), "Title"));
    }
    // Already at the desired path: counted unchanged even though it exists.
    tmp.write("Fandom A/Alice/o4.png", b"o4");
    db.items.push(disk_item(
        "o4",
        "o4.png",
        "Fandom A/Alice/o4.png",
        "Title",
    ));
    // The desired path is occupied: unique_destination appends "-1".
    tmp.write("incoming/o5.png", b"o5");
    tmp.write("Fandom A/Alice/o5.png", b"occupied");
    db.items.push(disk_item("o5", "o5.png", "incoming/o5.png", "Title"));

    let report = reorganize(&mut db);
    assert_eq!(report.moved, 3, "o1, o2, and the collision-suffixed o5");
    assert_eq!(report.unchanged, 1, "o4 was already at its target");
    assert_eq!(report.errors, vec!["o3.png: file missing on disk".to_string()]);

    let root = tmp.root();
    assert_eq!(
        std::fs::read(root.join("Fandom A/Alice/o1.png")).unwrap(),
        b"o1".to_vec()
    );
    assert_eq!(
        std::fs::read(root.join("Fandom A/Alice/o2.png")).unwrap(),
        b"o2".to_vec()
    );
    assert_eq!(
        std::fs::read(root.join("Fandom A/Alice/o5.png")).unwrap(),
        b"occupied".to_vec(),
        "an existing destination is never overwritten"
    );
    assert_eq!(
        std::fs::read(root.join("Fandom A/Alice/o5-1.png")).unwrap(),
        b"o5".to_vec()
    );
    for name in ["o1.png", "o2.png", "o5.png"] {
        assert!(!root.join("incoming").join(name).exists(), "source {name} is gone");
    }

    assert_eq!(db.items[0].path, "Fandom A/Alice/o1.png");
    assert_eq!(db.items[1].path, "Fandom A/Alice/o2.png");
    assert_eq!(db.items[2].path, "incoming/o3.png", "failed item keeps its path");
    assert_eq!(db.items[3].path, "Fandom A/Alice/o4.png");
    assert_eq!(db.items[4].path, "Fandom A/Alice/o5-1.png");
    assert_eq!(db.items[4].filename, "o5-1.png", "filename follows the stored path");
}

#[test]
fn unique_destination_appends_suffixes_and_refuses_escapes() {
    let tmp = TempArchive::new("unique-dest");
    let root = tmp.root();

    let free = unique_destination(root, "Fandom/file.png").unwrap();
    assert_eq!(free, root.join("Fandom/file.png"));
    assert!(!free.exists(), "unique_destination creates nothing");

    tmp.write("Fandom/file.png", b"1");
    assert_eq!(
        unique_destination(root, "Fandom/file.png").unwrap(),
        root.join("Fandom/file-1.png")
    );
    tmp.write("Fandom/file-1.png", b"2");
    tmp.write("Fandom/file-2.png", b"3");
    assert_eq!(
        unique_destination(root, "Fandom/file.png").unwrap(),
        root.join("Fandom/file-3.png")
    );
    // The suffix goes before the last extension, also for extensionless names.
    tmp.write("Fandom/a.b.png", b"4");
    assert_eq!(
        unique_destination(root, "Fandom/a.b.png").unwrap(),
        root.join("Fandom/a.b-1.png")
    );
    tmp.write("Fandom/noext", b"5");
    assert_eq!(
        unique_destination(root, "Fandom/noext").unwrap(),
        root.join("Fandom/noext-1")
    );
    assert_eq!(
        unique_destination(root, "../outside.png"),
        Err("Path escapes archive root".to_string())
    );
}

#[test]
fn file_name_to_string_round_trips_utf8_and_rejects_invalid_utf16() {
    use std::ffi::OsStr;

    assert_eq!(
        file_name_to_string(OsStr::new("photo.png")).as_deref(),
        Ok("photo.png")
    );
    assert_eq!(
        file_name_to_string(OsStr::new("日本語 🖼️.png")).as_deref(),
        Ok("日本語 🖼️.png")
    );
    assert_eq!(file_name_to_string(OsStr::new("")).as_deref(), Ok(""));

    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt;
        // A lone high surrogate has no UTF-8 encoding, so `OsStr::to_str`
        // returns None and the helper must report an error, not U+FFFD.
        let wide = [0xD800u16, '.' as u16, 'p' as u16, 'n' as u16, 'g' as u16];
        let os = std::ffi::OsString::from_wide(&wide);
        assert_eq!(
            file_name_to_string(os.as_os_str()),
            Err("File name is not valid UTF-8; rename it before importing".to_string())
        );
    }
}
