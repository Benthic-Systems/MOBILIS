//! Native autocomplete engine for the desktop window — a pure-Rust port of the
//! tag/search suggestion code in `public/app.js` (`allSuggestions`,
//! `suggestMatches`, `tagToken`, `tokenInfo` and `updateAutocomplete`).
//!
//! All candidates come from the in-memory [`Db`] the caller already loaded;
//! nothing is read from disk or fetched over HTTP here. Categories are derived
//! with the same `search::category_context` / `search::tag_category` helpers the
//! axum backend uses, so the badges shown by the native UI match the browser.

use std::collections::{HashMap, HashSet};

use crate::search::{category_context, js_is_space, locale_cmp, tag_category};
use crate::state::Db;
use crate::wiki_core::{wiki_item_count, wiki_key};

/// One autocomplete row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    /// Text to insert into the input. [`suggest`] returns a tag name;
    /// [`suggest_search`] returns a whole replacement token such as
    /// `artist:yume` (or `-general:"blue dress"`).
    pub value: String,
    /// One of `artist`, `copyright`, `character`, `general` — the same values
    /// the browser's category badges use.
    pub category: String,
    /// How many archive items carry the name. Alias hits use the owning wiki
    /// entry's item count.
    pub count: usize,
}

/// A candidate before filtering and ranking.
///
/// `match_key` is the normalized form of the string the typed prefix is
/// compared against. For wiki aliases that is the alias, while `value` stays
/// the canonical entry name, mirroring `allSuggestions()` in app.js where an
/// alias row is `{ name: entry.name, alias, ... }`.
struct Candidate {
    value: String,
    category: String,
    count: usize,
    match_key: String,
}

/// First display spelling and item count for each normalized name in the
/// archive. An item contributes at most once per name even when the same name
/// appears in `artist`, `fandom` and `tags` at the same time.
fn item_names(db: &Db) -> HashMap<String, (String, usize)> {
    let mut names: HashMap<String, (String, usize)> = HashMap::new();
    for item in &db.items {
        let mut keys = HashSet::new();
        for value in std::iter::once(item.artist.as_str())
            .chain(std::iter::once(item.fandom.as_str()))
            .chain(item.tags.iter().map(String::as_str))
        {
            let key = wiki_key(value);
            if key.is_empty() {
                continue;
            }
            names
                .entry(key.clone())
                .or_insert_with(|| (value.to_string(), 0));
            keys.insert(key);
        }
        for key in keys {
            if let Some(entry) = names.get_mut(&key) {
                entry.1 += 1;
            }
        }
    }
    names
}

/// Shared implementation of [`suggest`] and the value-completion branch of
/// [`suggest_search`]. `category_filter` narrows the pool to one category.
fn suggest_inner(
    db: &Db,
    prefix: &str,
    exclude: &[String],
    limit: usize,
    category_filter: Option<&str>,
) -> Vec<Suggestion> {
    if limit == 0 {
        return Vec::new();
    }
    let ctx = category_context(db);
    let needle = wiki_key(prefix);
    let excluded: HashSet<String> = exclude.iter().map(|value| wiki_key(value)).collect();

    // Keyed by the normalized matched name, so the first source wins: names
    // actually used by items are inserted before wiki names and aliases.
    let mut pool: HashMap<String, Candidate> = HashMap::new();

    for (key, (display, count)) in item_names(db) {
        let category = tag_category(db, &ctx, &display);
        pool.insert(
            key.clone(),
            Candidate {
                value: display,
                category,
                count,
                match_key: key,
            },
        );
    }

    for entry in &db.wiki {
        let entry_key = wiki_key(&entry.name);
        let entry_count = wiki_item_count(db, entry);

        if !entry_key.is_empty() {
            let category = tag_category(db, &ctx, &entry.name);
            match pool.get_mut(&entry_key) {
                // Keep the spelling/category already used by items, but adopt
                // the larger total, exactly like `allSuggestions()` does.
                Some(existing) => existing.count = existing.count.max(entry_count),
                None => {
                    pool.insert(
                        entry_key.clone(),
                        Candidate {
                            value: entry.name.clone(),
                            category,
                            count: entry_count,
                            match_key: entry_key.clone(),
                        },
                    );
                }
            }
        }

        for alias in &entry.aliases {
            let alias_key = wiki_key(alias);
            if alias_key.is_empty() || alias_key == entry_key || pool.contains_key(&alias_key) {
                continue;
            }
            let category = tag_category(db, &ctx, alias);
            pool.insert(
                alias_key.clone(),
                Candidate {
                    value: entry.name.clone(),
                    category,
                    count: entry_count,
                    match_key: alias_key,
                },
            );
        }
    }

    let mut matched: Vec<(u8, Candidate)> = Vec::new();
    for candidate in pool.into_values() {
        if !candidate.match_key.starts_with(&needle) {
            continue;
        }
        if excluded.contains(&wiki_key(&candidate.value)) {
            continue;
        }
        if let Some(wanted) = category_filter {
            if candidate.category != wanted {
                continue;
            }
        }
        // `starts(s)` in `suggestMatches`: a direct name match outranks a row
        // that only matched through an alias.
        let tier = if wiki_key(&candidate.value).starts_with(&needle) {
            0
        } else {
            1
        };
        matched.push((tier, candidate));
    }

    matched.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| b.1.count.cmp(&a.1.count))
            .then_with(|| locale_cmp(&a.1.value, &b.1.value))
    });

    let mut seen: HashSet<String> = HashSet::new();
    let mut result = Vec::with_capacity(matched.len().min(limit));
    for (_, candidate) in matched {
        if !seen.insert(wiki_key(&candidate.value)) {
            continue;
        }
        result.push(Suggestion {
            value: candidate.value,
            category: candidate.category,
            count: candidate.count,
        });
        if result.len() >= limit {
            break;
        }
    }
    result
}

/// Suggestions for the token currently being typed in a tag editor.
///
/// Matches every known name (item tags, fandom, artist, wiki names and aliases)
/// case-insensitively by prefix. Exact-prefix names rank before alias-only
/// matches, then by item count descending and finally by name. Values already
/// in `exclude` are dropped (case-insensitively) and the result is capped at
/// `limit`.
pub fn suggest(db: &Db, prefix: &str, exclude: &[String], limit: usize) -> Vec<Suggestion> {
    suggest_inner(db, prefix, exclude, limit, None)
}

/// Search-key aliases accepted by the backend's tokenizer, mapped to the
/// category they filter (`PREFIX_CATEGORY` / `keyMap` in app.js).
fn key_category(key: &str) -> Option<&'static str> {
    match key {
        "artist" | "artisttag" => Some("artist"),
        "series" | "copyright" | "copy" | "fandom" => Some("copyright"),
        "char" | "character" => Some("character"),
        "tag" | "tags" | "general" => Some("general"),
        _ => None,
    }
}

/// Canonical replacement key (`applyAutocomplete` in app.js): every alias
/// collapses to one of the four keys the search pipeline understands.
fn canonical_key(key: &str) -> &'static str {
    match key {
        "artist" | "artisttag" => "artist",
        "series" | "copyright" | "copy" | "fandom" => "copyright",
        "char" | "character" => "character",
        _ => "general",
    }
}

/// Search keys offered as `key:` completions when the last token looks like
/// the start of a key.
const SEARCH_KEYS: [&str; 9] = [
    "artist", "series", "copyright", "copy", "fandom", "char", "character", "tag", "general",
];

/// Last whitespace-separated token of the input, matching
/// `value.split(/\s+/).pop()` in app.js.
fn last_token(input: &str) -> &str {
    let mut last = "";
    for part in input.split(js_is_space) {
        last = part;
    }
    last
}

/// Build a single search token. Values containing whitespace are quoted so the
/// backend tokenizer keeps them together, as `applyAutocomplete` does.
fn replacement_token(neg: bool, key: &str, value: &str) -> String {
    let body = if value.chars().any(js_is_space) {
        format!("\"{}\"", value)
    } else {
        value.to_string()
    };
    format!("{}{}:{}", if neg { "-" } else { "" }, key, body)
}

/// Autocomplete for the search box.
///
/// The last whitespace-separated token is inspected: with a `key:` prefix the
/// value is completed in that key's category and returned as a full token
/// (`series:...`, `char:...`, `tag:...`, ...). Without a colon, plain names are
/// returned as `general:name` rows, plus a few `key:` completions when the
/// token is the start of a known search key. A leading `-` is preserved.
pub fn suggest_search(db: &Db, input: &str, limit: usize) -> Vec<Suggestion> {
    if limit == 0 {
        return Vec::new();
    }
    let raw_token = last_token(input);
    if raw_token.is_empty() {
        return Vec::new();
    }
    let (neg, token) = match raw_token.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, raw_token),
    };
    if token.is_empty() {
        return Vec::new();
    }

    match token.find(':') {
        Some(colon) if colon > 0 => {
            let key = token[..colon].to_lowercase();
            let query = token[colon + 1..].trim().to_lowercase();
            let canonical = canonical_key(&key);
            suggest_inner(db, &query, &[], limit, key_category(&key))
                .into_iter()
                .map(|suggestion| Suggestion {
                    value: replacement_token(neg, canonical, &suggestion.value),
                    category: suggestion.category,
                    count: suggestion.count,
                })
                .collect()
        }
        _ => {
            let query = token.to_lowercase();
            let mut result: Vec<Suggestion> = Vec::new();

            // Key completions first, shortest/most obvious keys wins, capped
            // so a one-letter token cannot crowd out the name suggestions.
            let mut keys: Vec<&str> = SEARCH_KEYS
                .iter()
                .copied()
                .filter(|key| key.starts_with(&query))
                .collect();
            keys.sort_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
            for key in keys.into_iter().take(3) {
                result.push(Suggestion {
                    value: format!("{}{}:", if neg { "-" } else { "" }, key),
                    category: key_category(key).unwrap_or("general").to_string(),
                    count: 0,
                });
            }

            for suggestion in suggest_inner(db, &query, &[], limit, None) {
                if result.len() >= limit {
                    break;
                }
                result.push(Suggestion {
                    value: replacement_token(neg, "general", &suggestion.value),
                    category: suggestion.category,
                    count: suggestion.count,
                });
            }
            result.truncate(limit);
            result
        }
    }
}
