//! Unit tests for the pure backend logic. Fixtures are built in memory from
//! `serde_json::json!` + `from_lossy`; nothing here touches the real data
//! directory (`paths::root()` is exe-relative).

use std::path::Path;

use serde_json::{json, Value};

use crate::models::{Collection, Config, Item, WikiEntry};
use crate::paths::{from_stored_path, to_stored_path};
use crate::router::Query;
use crate::search::filter_items;
use crate::state::Db;
use crate::stats::stats_from;
use crate::wiki_core::{find_wiki, wiki_key, wiki_with_counts};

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
    let mut db = Db::default();
    db.items = items.into_iter().map(Item::from_lossy).collect();
    db.wiki = wiki.into_iter().map(WikiEntry::from_lossy).collect();
    db.collections = collections
        .into_iter()
        .map(Collection::from_lossy)
        .collect();
    db.config.tagCategories = categories.as_object().cloned().unwrap_or_default();
    db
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
/* router::Query                                                      */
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
/* stats::stats_from                                                  */
/* ------------------------------------------------------------------ */

#[test]
fn stats_from_totals_favorites_and_content_ratings() {
    let s = stats_from(&fixture_db());
    assert_eq!(s["total"], json!(5));
    assert_eq!(s["favorites"], json!(3));
    assert_eq!(s["videos"], json!(1));
    assert_eq!(s["contentRatings"], json!({"safe": 2, "suggestive": 2, "explicit": 1}));
}

#[test]
fn stats_from_fandom_and_artist_counts() {
    let s = stats_from(&fixture_db());
    assert_eq!(
        s["fandoms"],
        json!([
            {"name": "Genshin Impact", "total": 2},
            {"name": "Original", "total": 2},
            {"name": "Blue Archive", "total": 1}
        ]),
        "count desc, then localeCompare on name"
    );
    assert_eq!(
        s["artists"],
        json!([
            {"name": "Alice", "total": 2},
            {"name": "Bob", "total": 1},
            {"name": "Carol", "total": 1},
            {"name": "Dave", "total": 1}
        ])
    );

    // Empty names become "Untagged" in both breakdowns.
    let db = make_db_with(
        vec![
            item_json("u1", json!({"fandom": "", "artist": ""})),
            item_json("u2", json!({"fandom": "", "artist": ""})),
        ],
        Vec::new(),
        Vec::new(),
        json!({}),
    );
    let s = stats_from(&db);
    assert_eq!(s["fandoms"], json!([{"name": "Untagged", "total": 2}]));
    assert_eq!(s["artists"], json!([{"name": "Untagged", "total": 2}]));
}

#[test]
fn stats_from_tag_categories_and_collections() {
    let s = stats_from(&fixture_db());
    assert_eq!(
        s["tags"],
        json!([
            {"name": "Alice", "total": 2, "category": "artist"},
            {"name": "portrait", "total": 2, "category": "general"},
            {"name": "sunset", "total": 2, "category": "general"},
            {"name": "blue_eyes", "total": 1, "category": "general"},
            {"name": "Bob", "total": 1, "category": "artist"},
            {"name": "Diana", "total": 1, "category": "character"},
            {"name": "Genshin Impact", "total": 1, "category": "copyright"},
            {"name": "red_hair", "total": 1, "category": "general"},
            {"name": "water", "total": 1, "category": "character"}
        ])
    );
    assert_eq!(
        s["artistTags"],
        json!([
            {"name": "Alice", "total": 2, "category": "artist"},
            {"name": "Bob", "total": 1, "category": "artist"}
        ])
    );
    assert_eq!(
        s["copyrightTags"],
        json!([{"name": "Genshin Impact", "total": 1, "category": "copyright"}])
    );
    assert_eq!(
        s["characterTags"],
        json!([
            {"name": "Diana", "total": 1, "category": "character"},
            {"name": "water", "total": 1, "category": "character"}
        ]),
        "wiki type and tagCategories override both apply"
    );
    assert_eq!(
        s["generalTags"],
        json!([
            {"name": "portrait", "total": 2, "category": "general"},
            {"name": "sunset", "total": 2, "category": "general"},
            {"name": "blue_eyes", "total": 1, "category": "general"},
            {"name": "red_hair", "total": 1, "category": "general"}
        ])
    );
    let categories = ["artistTags", "copyrightTags", "characterTags", "generalTags"];
    let partitioned: usize = categories
        .iter()
        .map(|key| s[key].as_array().unwrap().len())
        .sum();
    assert_eq!(partitioned, s["tags"].as_array().unwrap().len());
    assert_eq!(
        s["collections"],
        json!([{"id": "col1", "name": "Favorites", "total": 2}]),
        "collection totals count items carrying the id"
    );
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
