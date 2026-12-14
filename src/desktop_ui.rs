//! Native desktop GUI for MOBILIS (egui / eframe).
//!
//! This module is launched from `main()` with `--desktop` (or `--gui`). It is
//! deliberately a thin view over the *real* backend modules: the archive is
//! loaded with `store::load_state()`, filtering/sorting goes through
//! `search::filter_items` with a `router::Query`, item records are the actual
//! `models::Item` type, wiki data comes from `wiki_core` helpers, and stored
//! paths are resolved with `paths::from_stored_path`.
//! Nothing here redefines the on-disk schema or reimplements search.
//!
//! The window mirrors the browser dashboard (same palette, sidebar, top bar,
//! toolbar, cards and detail panel), but every widget is native Rust. Unlike
//! the browser, the filtered result list, sidebar facets and decoded textures
//! are cached and only recomputed when their inputs change, so browsing a
//! large archive does not re-run the search pipeline on every frame.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use eframe::egui;
use egui::{pos2, vec2, Color32, Rect, RichText, Vec2};
use serde_json::Value;

use crate::models::{Collection, Item, CONTENT_RATINGS};
use crate::router::Query;
use crate::search::{category_context, filter_items, tag_category};
use crate::state::Db;
use crate::{jsutil, paths, store, wiki_core};

/// Edge length, in logical points, of one thumbnail cell in the grid.
const THUMB_SIZE: f32 = 190.0;
/// Gap between cards, matching the browser grid's 16px.
const CARD_GAP: f32 = 14.0;
/// Id of the search box, used to focus it from the keyboard shortcuts.
const SEARCH_FIELD: &str = "desktop_search_field";

/* ------------------------------------------------------------------ */
/* Palette — copied from public/styles.css :root                        */
/* ------------------------------------------------------------------ */

const BG: Color32 = Color32::from_rgb(0x0d, 0x0f, 0x14);
const SIDEBAR_BG: Color32 = Color32::from_rgb(0x12, 0x15, 0x1c);
const PANEL: Color32 = Color32::from_rgb(0x17, 0x1b, 0x24);
const PANEL_2: Color32 = Color32::from_rgb(0x1d, 0x22, 0x2d);
const BORDER: Color32 = Color32::from_rgb(0x26, 0x2c, 0x39);
const TEXT: Color32 = Color32::from_rgb(0xe8, 0xeb, 0xf2);
const MUTED: Color32 = Color32::from_rgb(0x8b, 0x93, 0xa7);
const MUTED_2: Color32 = Color32::from_rgb(0x62, 0x6b, 0x7e);
const ACCENT: Color32 = Color32::from_rgb(0x8b, 0x6c, 0xff);
const ACCENT_2: Color32 = Color32::from_rgb(0xff, 0x6b, 0x9d);
const ACCENT_TEXT: Color32 = Color32::from_rgb(0xc7, 0xb8, 0xff);
const GOLD: Color32 = Color32::from_rgb(0xff, 0xc8, 0x57);
const DANGER: Color32 = Color32::from_rgb(0xff, 0x5c, 0x7a);
const GREEN: Color32 = Color32::from_rgb(0x4e, 0xcb, 0x8f);
const STAR_OFF: Color32 = Color32::from_rgb(0x3b, 0x41, 0x50);

fn accent_bg(alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(0x8b, 0x6c, 0xff, alpha)
}

fn rating_color(rating: &str) -> Color32 {
    match rating {
        "safe" => GREEN,
        "suggestive" => GOLD,
        "explicit" => DANGER,
        _ => MUTED,
    }
}

/* ------------------------------------------------------------------ */
/* Theme                                                               */
/* ------------------------------------------------------------------ */

/// Browser-matching dark theme: palette, rounding, compact spacing, and the
/// system UI font when it is available (Segoe UI on Windows).
fn install_theme(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    #[cfg(target_os = "windows")]
    {
        // The browser uses the system UI font; use the same one when present.
        if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
            fonts
                .font_data
                .insert("segoe".to_owned(), egui::FontData::from_owned(bytes));
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "segoe".to_owned());
        }
        // CJK fallbacks: fan-art titles are often Japanese or Chinese and the
        // browser silently borrows the system fonts for them. Yu Gothic covers
        // Japanese, Microsoft YaHei covers simplified Chinese.
        for (name, file) in [
            ("cjk-yu-gothic", r"C:\Windows\Fonts\YuGothR.ttc"),
            ("cjk-yahei", r"C:\Windows\Fonts\msyh.ttc"),
        ] {
            if let Ok(bytes) = std::fs::read(file) {
                fonts
                    .font_data
                    .insert(name.to_owned(), egui::FontData::from_owned(bytes));
                fonts
                    .families
                    .entry(egui::FontFamily::Proportional)
                    .or_default()
                    .push(name.to_owned());
            }
        }
    }
    ctx.set_fonts(fonts);

    let mut visuals = egui::Visuals::dark();
    visuals.override_text_color = Some(TEXT);
    visuals.panel_fill = BG;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = BG;
    visuals.faint_bg_color = PANEL_2;
    visuals.hyperlink_color = ACCENT;
    visuals.selection.bg_fill = accent_bg(90);
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, BORDER);
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, TEXT);
    visuals.widgets.inactive.bg_fill = PANEL;
    visuals.widgets.inactive.weak_bg_fill = PANEL;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, BORDER);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, MUTED);
    visuals.widgets.hovered.bg_fill = PANEL_2;
    visuals.widgets.hovered.weak_bg_fill = PANEL_2;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, TEXT);
    visuals.widgets.active.bg_fill = accent_bg(120);
    visuals.widgets.active.weak_bg_fill = accent_bg(120);
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, ACCENT_TEXT);
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.rounding = egui::Rounding::same(8.0);
    }
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = vec2(8.0, 7.0);
    style.spacing.button_padding = vec2(10.0, 5.0);
    style.spacing.interact_size.y = 26.0;
    style.spacing.scroll = egui::style::ScrollStyle::solid();
    style.text_styles.insert(
        egui::TextStyle::Heading,
        egui::FontId::new(20.0, egui::FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Body,
        egui::FontId::new(13.5, egui::FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Button,
        egui::FontId::new(13.0, egui::FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Small,
        egui::FontId::new(11.0, egui::FontFamily::Proportional),
    );
    ctx.set_style(style);
}

/* ------------------------------------------------------------------ */
/* Small view-model types                                              */
/* ------------------------------------------------------------------ */

/// Which major page the center area shows. Collections are a sidebar filter,
/// like in the browser, not a separate page.
#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Media,
    Wiki,
}

/// The browser's primary navigation, derived from the active filters.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Nav {
    All,
    Favorites,
    Images,
    Videos,
    Wiki,
}

/// Which backend query key a sidebar facet maps to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum BrowseKind {
    /// `fandom` is the backend alias for "series".
    Series,
    Artist,
}

impl BrowseKind {
    fn key(self) -> &'static str {
        match self {
            BrowseKind::Series => "fandom",
            BrowseKind::Artist => "artist",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LayoutMode {
    Grid,
    List,
}

/// Sort orders understood by `search::filter_items`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SortMode {
    Newest,
    Oldest,
    Title,
    Rating,
    Fandom,
    Size,
}

impl SortMode {
    const ALL: [SortMode; 6] = [
        SortMode::Newest,
        SortMode::Oldest,
        SortMode::Title,
        SortMode::Rating,
        SortMode::Fandom,
        SortMode::Size,
    ];

    fn label(self) -> &'static str {
        match self {
            SortMode::Newest => "Newest first",
            SortMode::Oldest => "Oldest first",
            SortMode::Title => "Title A–Z",
            SortMode::Rating => "Highest rated",
            SortMode::Fandom => "Series",
            SortMode::Size => "Largest file",
        }
    }

    /// Value of the `sort` key handed to `filter_items`.
    fn key(self) -> &'static str {
        match self {
            SortMode::Newest => "newest",
            SortMode::Oldest => "oldest",
            SortMode::Title => "title",
            SortMode::Rating => "rating",
            SortMode::Fandom => "fandom",
            SortMode::Size => "size",
        }
    }
}

/// One row of the wiki index, read from `wiki_core::wiki_with_counts` (the
/// same `{ ..., total }` shape the `/api/wiki` endpoint returns).
struct WikiRow {
    id: String,
    name: String,
    kind: String,
    aliases: Vec<String>,
    notes: String,
    total: usize,
}

#[derive(Clone)]
struct CollectionRow {
    id: String,
    name: String,
    total: usize,
}#[derive(Default, Clone, Copy)]
struct Counts {
    total: usize,
    favorites: usize,
    images: usize,
    videos: usize,
    wiki: usize,
}

/// Everything derived from the archive that does not depend on the query.
/// Rebuilt only when the database changes, never per frame.
#[derive(Default)]
struct Facets {
    series: Vec<(String, usize)>,
    artists: Vec<(String, usize)>,
    characters: Vec<(String, usize)>,
    general: Vec<(String, usize)>,
    collections: Vec<CollectionRow>,
    wiki: Vec<WikiRow>,
    /// Tag name -> category, from the same context the backend uses.
    categories: HashMap<String, String>,
    counts: Counts,
}

#[derive(Clone)]
struct DupGroup {
    kind: &'static str,
    keep_id: String,
    items: Vec<(String, String)>,
}

/* ------------------------------------------------------------------ */
/* App                                                                 */
/* ------------------------------------------------------------------ */

struct DesktopApp {
    /// The exact in-memory state the axum server uses.
    db: Db,
    view: View,
    /// Free-text search, passed to the backend as the `q` query parameter.
    query: String,
    sort: SortMode,
    layout: LayoutMode,
    /// Selected item is tracked by id (indices change when the sort changes).
    selected_id: Option<String>,
    /// Optional facet filter coming from a sidebar click.
    browse: Option<(BrowseKind, String)>,
    /// Collection id filter, handed to the backend as the `collection` param.
    collection: Option<String>,
    /// Selected wiki entry; the grid is scoped to its related item ids.
    wiki_entry: Option<String>,
    related_ids: Option<HashSet<String>>,
    /// A `char:` / `tag:` token picked in the sidebar.
    tag_filter: Option<String>,
    /// Quick filters appended to `q` / query params.
    favorites_only: bool,
    rating_filter: Option<String>,
    content_filter: Option<String>,
    kind_filter: Option<String>,
    star_filter: u8,
    /// Editable copy of the selected item's tags (comma separated).
    tags_edit: String,
    /// Lazily decoded thumbnails; `None` means "missing or undecodable".
    textures: HashMap<String, Option<egui::TextureHandle>>,
    /// Lazily decoded cached wiki images, keyed by wiki entry id.
    wiki_textures: HashMap<String, Option<egui::TextureHandle>>,
    facets: Facets,
    /// Cached result of the last `filter_items` run.
    matches: Vec<Item>,
    /// Fingerprint of every input that feeds `matches`.
    match_key: String,
    /// Bumped whenever the archive changes; invalidates facets + matches.
    db_revision: u64,
    facets_revision: u64,
    show_settings: bool,
    show_duplicates: bool,
    duplicate_groups: Vec<DupGroup>,
    error: Option<String>,
    status: Option<String>,
}

impl DesktopApp {
    fn new() -> Self {
        let (db, error, status) = match store::load_state() {
            Ok(db) => {
                let status = Some(format!("Loaded {} items", db.items.len()));
                (db, None, status)
            }
            Err(err) => (
                Db::default(),
                Some(format!("Could not load archive: {err}")),
                None,
            ),
        };
        let mut app = Self {
            db,
            view: View::Media,
            query: String::new(),
            sort: SortMode::Newest,
            layout: LayoutMode::Grid,
            selected_id: None,
            browse: None,
            collection: None,
            wiki_entry: None,
            related_ids: None,
            tag_filter: None,
            favorites_only: false,
            rating_filter: None,
            content_filter: None,
            kind_filter: None,
            star_filter: 0,
            tags_edit: String::new(),
            textures: HashMap::new(),
            wiki_textures: HashMap::new(),
            facets: Facets::default(),
            matches: Vec::new(),
            match_key: String::new(),
            db_revision: 1,
            facets_revision: 0,
            show_settings: false,
            show_duplicates: false,
            duplicate_groups: Vec::new(),
            error,
            status,
        };
        app.sync();
        app
    }

    /// Recompute the cached views when their inputs changed. This is the whole
    /// performance story: facets are O(archive) only when the database
    /// changed, and the result list only when the query changed.
    fn sync(&mut self) {
        if self.facets_revision != self.db_revision {
            self.facets = build_facets(&self.db);
            self.facets_revision = self.db_revision;
        }
        let key = self.match_key_string();
        if key != self.match_key {
            self.match_key = key;
            self.matches = self.compute_matches();
        }
    }

    fn match_key_string(&self) -> String {
        let browse = self
            .browse
            .as_ref()
            .map(|(kind, value)| format!("{}={value}", kind.key()))
            .unwrap_or_default();
        [
            self.db_revision.to_string(),
            self.query.clone(),
            self.sort.key().to_string(),
            browse,
            self.collection.clone().unwrap_or_default(),
            self.wiki_entry.clone().unwrap_or_default(),
            self.tag_filter.clone().unwrap_or_default(),
            self.favorites_only.to_string(),
            self.rating_filter.clone().unwrap_or_default(),
            self.content_filter.clone().unwrap_or_default(),
            self.kind_filter.clone().unwrap_or_default(),
            self.star_filter.to_string(),
        ]
        .join("\u{1f}")
    }

    /// Quick-filter widgets become ordinary search tokens / params, so
    /// `filter_items` remains the single source of truth.
    fn effective_query(&self) -> Query {
        let mut q = self.query.clone();
        let mut quick = Vec::new();
        if self.favorites_only {
            quick.push("fav:yes".to_string());
        }
        if let Some(rating) = &self.rating_filter {
            quick.push(format!("rating:{rating}"));
        }
        if let Some(kind) = &self.kind_filter {
            quick.push(format!("type:{kind}"));
        }
        if let Some(token) = &self.tag_filter {
            quick.push(token.clone());
        }
        for token in quick {
            if !q.is_empty() {
                q.push(' ');
            }
            q.push_str(&token);
        }
        let mut pairs = vec![format!("q={}", form_encode(&q))];
        if let Some((kind, value)) = &self.browse {
            pairs.push(format!("{}={}", kind.key(), form_encode(value)));
        }
        if let Some(id) = &self.collection {
            pairs.push(format!("collection={}", form_encode(id)));
        }
        if let Some(content) = &self.content_filter {
            pairs.push(format!("contentRating={}", form_encode(content)));
        }
        if self.star_filter > 0 {
            pairs.push(format!("minRating={}", self.star_filter));
        }
        pairs.push(format!("sort={}", self.sort.key()));
        Query::parse(Some(&pairs.join("&")))
    }

    fn compute_matches(&self) -> Vec<Item> {
        let mut items = filter_items(&self.db, &self.effective_query());
        if let Some(ids) = &self.related_ids {
            items.retain(|item| ids.contains(&item.id));
        }
        items
    }

    /// Re-read config + archive from disk, keeping the current view settings.
    fn rescan(&mut self) {
        match store::load_state() {
            Ok(db) => {
                let live: HashSet<&str> = db.items.iter().map(|item| item.id.as_str()).collect();
                self.textures.retain(|id, _| live.contains(id.as_str()));
                let live_wiki: HashSet<&str> =
                    db.wiki.iter().map(|entry| entry.id.as_str()).collect();
                self.wiki_textures
                    .retain(|id, _| live_wiki.contains(id.as_str()));
                if self
                    .selected_id
                    .as_ref()
                    .is_some_and(|id| !live.contains(id.as_str()))
                {
                    self.selected_id = None;
                    self.tags_edit.clear();
                }
                self.status = Some(format!("Rescanned: {} items", db.items.len()));
                self.error = None;
                self.db = db;
                self.db_revision += 1;
                let wiki_id = self.wiki_entry.clone();
                if wiki_id
                    .as_ref()
                    .is_some_and(|id| !self.select_wiki(id))
                {
                    self.wiki_entry = None;
                    self.related_ids = None;
                }
                if self
                    .collection
                    .as_ref()
                    .is_some_and(|id| !self.db.collections.iter().any(|c| &c.id == id))
                {
                    self.collection = None;
                }
            }
            Err(err) => self.error = Some(format!("Could not rescan archive: {err}")),
        }
    }

    fn nav(&self) -> Nav {
        if self.view == View::Wiki {
            Nav::Wiki
        } else if self.favorites_only {
            Nav::Favorites
        } else if self.kind_filter.as_deref() == Some("image") {
            Nav::Images
        } else if self.kind_filter.as_deref() == Some("video") {
            Nav::Videos
        } else {
            Nav::All
        }
    }

    fn set_nav(&mut self, nav: Nav) {
        self.view = if nav == Nav::Wiki {
            View::Wiki
        } else {
            View::Media
        };
        self.favorites_only = nav == Nav::Favorites;
        self.kind_filter = match nav {
            Nav::Images => Some("image".to_string()),
            Nav::Videos => Some("video".to_string()),
            _ => None,
        };
    }

    fn page_title(&self) -> String {
        if self.view == View::Wiki {
            let name = self
                .wiki_entry
                .as_ref()
                .and_then(|id| self.db.wiki.iter().find(|entry| &entry.id == id))
                .map(|entry| entry.name.clone());
            return match name {
                Some(name) => format!("Wiki · {name}"),
                None => "Wiki".to_string(),
            };
        }
        if let Some(id) = &self.collection {
            if let Some(collection) = self.db.collections.iter().find(|c| &c.id == id) {
                return collection_name(collection);
            }
        }
        if self.favorites_only {
            "Favorites".to_string()
        } else if self.kind_filter.as_deref() == Some("image") {
            "Images".to_string()
        } else if self.kind_filter.as_deref() == Some("video") {
            "Videos".to_string()
        } else {
            "All media".to_string()
        }
    }

    fn select(&mut self, id: &str) {
        if self.selected_id.as_deref() != Some(id) {
            self.selected_id = Some(id.to_string());
            self.tags_edit = self
                .db
                .items
                .iter()
                .find(|item| item.id == id)
                .map(|item| item.tags.join(", "))
                .unwrap_or_default();
        }
    }

    fn toggle_browse(&mut self, kind: BrowseKind, name: &str) {
        let same = self.browse.as_ref() == Some(&(kind, name.to_string()));
        self.browse = if same {
            None
        } else {
            Some((kind, name.to_string()))
        };
    }

    fn toggle_collection(&mut self, id: &str) {
        self.collection = if self.collection.as_deref() == Some(id) {
            None
        } else {
            Some(id.to_string())
        };
        self.view = View::Media;
        self.wiki_entry = None;
        self.related_ids = None;
        self.status = Some(match &self.collection {
            Some(id) => format!("Filtering by collection {id}"),
            None => "Cleared collection filter".to_string(),
        });
    }

    fn toggle_tag_filter(&mut self, token: String) {
        self.tag_filter = if self.tag_filter.as_deref() == Some(token.as_str()) {
            None
        } else {
            Some(token)
        };
    }

    /// Limit the grid to `wiki_related_items` for the given wiki entry.
    /// Returns false when the entry no longer exists (e.g. after a rescan).
    fn select_wiki(&mut self, id: &str) -> bool {
        let Some(entry) = self.db.wiki.iter().find(|entry| entry.id == id) else {
            return false;
        };
        let name = entry.name.clone();
        let ids: HashSet<String> = wiki_core::wiki_related_items(&self.db, entry)
            .into_iter()
            .map(|item| item.id)
            .collect();
        self.wiki_entry = Some(id.to_string());
        self.related_ids = Some(ids.clone());
        self.error = None;
        self.status = Some(format!("Wiki: {name} — {} related items", ids.len()));
        true
    }

    fn toggle_wiki(&mut self, id: &str) {
        if self.wiki_entry.as_deref() == Some(id) {
            self.wiki_entry = None;
            self.related_ids = None;
            self.status = Some("Cleared wiki filter".to_string());
        } else {
            self.select_wiki(id);
        }
    }

    /// Escape: drop sidebar filters and the current selection.
    fn clear_filters(&mut self) {
        self.browse = None;
        self.collection = None;
        self.wiki_entry = None;
        self.related_ids = None;
        self.tag_filter = None;
        self.favorites_only = false;
        self.rating_filter = None;
        self.content_filter = None;
        self.kind_filter = None;
        self.star_filter = 0;
        self.selected_id = None;
        self.tags_edit.clear();
        self.status = Some("Cleared filters and selection".to_string());
    }

    /// Decode `<app root>/data/thumbs/<id>.jpg` once per id and cache it.
    fn thumbnail(&mut self, ctx: &egui::Context, id: &str) -> Option<egui::TextureHandle> {
        if let Some(cached) = self.textures.get(id) {
            return cached.clone();
        }
        let loaded = load_thumbnail(ctx, id);
        self.textures.insert(id.to_string(), loaded.clone());
        loaded
    }

    /// Decode the selected wiki entry's cached image (if any) the same way as
    /// thumbnails. Cached by entry id; the cache is pruned on rescan.
    fn wiki_image(&mut self, ctx: &egui::Context, id: &str) -> Option<egui::TextureHandle> {
        if let Some(cached) = self.wiki_textures.get(id) {
            return cached.clone();
        }
        let loaded = self
            .db
            .wiki
            .iter()
            .find(|entry| entry.id == id)
            .and_then(wiki_core::wiki_image_file)
            .and_then(|path| decode_image(ctx, &path, &format!("wiki/{id}")));
        self.wiki_textures.insert(id.to_string(), loaded.clone());
        loaded
    }

    /// Apply the tag editor to the live item, then persist the whole archive.
    fn save(&mut self) {
        if let Some(id) = self.selected_id.clone() {
            if let Some(item) = self.db.items.iter_mut().find(|item| item.id == id) {
                item.tags = parse_tags(&self.tags_edit)
                    .into_iter()
                    .map(str::to_string)
                    .collect();
            }
        }

        // The GUI runs on a blocking event loop, so call the synchronous
        // store primitives rather than the async `store::save_data`. These
        // are the very same helpers `save_data` uses, so the JSON/SQLite
        // schema is identical.
        store::rotate_backup(&self.db.items, &self.db.collections, &self.db.wiki);
        let result = if self.db.config.backend == "sqlite" {
            store::sqlite_write_all(&self.db.items, &self.db.collections, &self.db.wiki)
        } else {
            let payload = store::state_payload(&self.db.items, &self.db.collections, &self.db.wiki);
            store::write_json(&paths::data_file(), &payload).map_err(|err| err.to_string())
        };
        self.db_revision += 1;
        match result {
            Ok(()) => {
                self.error = None;
                self.status = Some(format!("Saved {} items", self.db.items.len()));
            }
            Err(err) => self.error = Some(format!("Could not save archive: {err}")),
        }
    }

    fn toggle_favorite(&mut self, id: &str) {
        if let Some(item) = self.db.items.iter_mut().find(|item| item.id == id) {
            item.favorite = !item.favorite;
        }
        self.save();
    }

    /// Resolve a stored path safely and reveal the file in Explorer. All
    /// failures land in the error banner (the top-bar status line).
    fn reveal(&mut self, stored: &str) {
        let root = paths::resolve_archive_root(&self.db.config);
        let full = match paths::from_stored_path(&root, stored) {
            Ok(full) => full,
            Err(err) => {
                self.error = Some(format!("Could not resolve stored path: {err}"));
                return;
            }
        };
        if !full.exists() {
            self.error = Some(format!("File missing: {}", full.display()));
            return;
        }
        match reveal_in_explorer(&full) {
            Ok(()) => {
                self.error = None;
                self.status = Some(format!("Revealed {}", full.display()));
            }
            Err(err) => self.error = Some(format!("Could not show in folder: {err}")),
        }
    }

    /// Global shortcuts, read through `egui::Context::input`.
    /// Ignored while a text field has focus (except Ctrl/Cmd+F).
    fn handle_shortcuts(&mut self, ctx: &egui::Context, typing: bool) {
        let (focus_search, escape) = ctx.input(|input| {
            let focus_search = (input.modifiers.command && input.key_pressed(egui::Key::F))
                || (!typing && input.key_pressed(egui::Key::Slash));
            let escape = !typing && input.key_pressed(egui::Key::Escape);
            (focus_search, escape)
        });

        if focus_search {
            ctx.memory_mut(|mem| mem.request_focus(egui::Id::new(SEARCH_FIELD)));
        }
        if escape {
            self.clear_filters();
        }
    }

    /// Arrow keys / J K move the selection in the visible grid order.
    fn grid_shortcuts(&mut self, ui: &egui::Ui, matches: &[Item], typing: bool) {
        let step = ui.input(|input| {
            let plain = !typing
                && !input.modifiers.command
                && !input.modifiers.alt
                && !input.modifiers.shift;
            if !plain {
                0
            } else if input.key_pressed(egui::Key::ArrowRight)
                || input.key_pressed(egui::Key::ArrowDown)
                || input.key_pressed(egui::Key::K)
            {
                1
            } else if input.key_pressed(egui::Key::ArrowLeft)
                || input.key_pressed(egui::Key::ArrowUp)
                || input.key_pressed(egui::Key::J)
            {
                -1
            } else {
                0
            }
        });

        if step == 0 || matches.is_empty() {
            return;
        }
        let current = self
            .selected_id
            .as_ref()
            .and_then(|id| matches.iter().position(|item| &item.id == id));
        let next = match current {
            Some(index) => (index as i64 + step).clamp(0, matches.len() as i64 - 1) as usize,
            None if step > 0 => 0,
            None => matches.len() - 1,
        };
        self.select(&matches[next].id);
    }

    /* -------------------------- frame ---------------------------- */

    fn ui(&mut self, ctx: &egui::Context) {
        self.sync();

        let typing = ctx.memory(|mem| mem.focused().is_some());
        self.handle_shortcuts(ctx, typing);

        self.top_bar(ctx);
        self.sidebar(ctx);
        self.details_panel(ctx);
        self.central(ctx, typing);
        self.windows(ctx);
    }

    fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top_bar")
            .frame(egui::Frame::none().fill(BG).inner_margin(vec2(26.0, 14.0)))
            .show(ctx, |ui| {
                // Search row.
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.query)
                            .id(egui::Id::new(SEARCH_FIELD))
                            .desired_width(560.0)
                            .hint_text(
                                "Search: char:sailor_moon artist:yume -rating:e \"blue dress\"",
                            ),
                    );
                    if !self.query.is_empty() && ui.button("×").clicked() {
                        self.query.clear();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Rescan").clicked() {
                            self.rescan();
                        }
                        ui.weak("Keys: / or Ctrl+F, Esc, arrows / J K");
                    });
                });

                ui.add_space(10.0);

                // Toolbar row: page title, result count, then filters on the right.
                ui.horizontal(|ui| {
                    ui.label(RichText::new(self.page_title()).size(22.0).strong());
                    ui.label(
                        RichText::new(format!("{} items", self.matches.len()))
                            .size(12.0)
                            .color(MUTED_2),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // Right-to-left: view toggle first (rightmost).
                        let grid = self.layout == LayoutMode::Grid;
                        if ui.selectable_label(grid, "Grid").clicked() {
                            self.layout = LayoutMode::Grid;
                        }
                        if ui.selectable_label(!grid, "List").clicked() {
                            self.layout = LayoutMode::List;
                        }
                        egui::ComboBox::from_id_salt("sort_combo")
                            .selected_text(self.sort.label())
                            .show_ui(ui, |ui| {
                                for mode in SortMode::ALL {
                                    ui.selectable_value(&mut self.sort, mode, mode.label());
                                }
                            });
                        egui::ComboBox::from_id_salt("content_combo")
                            .selected_text(self.content_filter.as_deref().unwrap_or("Any content"))
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.content_filter, None, "Any content");
                                for option in CONTENT_RATINGS {
                                    ui.selectable_value(
                                        &mut self.content_filter,
                                        Some(option.to_string()),
                                        option,
                                    );
                                }
                            });
                        egui::ComboBox::from_id_salt("stars_combo")
                            .selected_text(if self.star_filter == 0 {
                                "Any stars".to_string()
                            } else {
                                format!("{}+", "★".repeat(self.star_filter as usize))
                            })
                            .show_ui(ui, |ui| {
                                for value in 0..=5u8 {
                                    let label = if value == 0 {
                                        "Any stars".to_string()
                                    } else {
                                        format!("{}+", "★".repeat(value as usize))
                                    };
                                    ui.selectable_value(&mut self.star_filter, value, label);
                                }
                            });
                    });
                });

                // Active filter chips, like the browser's `.active-filters`.
                ui.add_space(4.0);
                self.active_filters(ui);

                // Status / error line.
                if let Some(error) = &self.error {
                    ui.colored_label(DANGER, error);
                } else if let Some(status) = &self.status {
                    ui.colored_label(GREEN, status);
                }
            });
    }

    fn active_filters(&mut self, ui: &mut egui::Ui) {
        let browse = self.browse.clone();
        let collection = self
            .collection
            .clone()
            .and_then(|id| self.db.collections.iter().find(|c| c.id == id).map(collection_name));
        let wiki = self.wiki_entry.clone().and_then(|id| {
            self.db
                .wiki
                .iter()
                .find(|entry| entry.id == id)
                .map(|entry| entry.name.clone())
        });
        let tag = self.tag_filter.clone();
        let rating = self.rating_filter.clone();
        let kind = self.kind_filter.clone();
        let content = self.content_filter.clone();
        let stars = self.star_filter;
        let favorites = self.favorites_only;

        let has_any = browse.is_some()
            || collection.is_some()
            || wiki.is_some()
            || tag.is_some()
            || rating.is_some()
            || kind.is_some()
            || content.is_some()
            || stars > 0
            || favorites;
        if !has_any {
            return;
        }

        ui.horizontal_wrapped(|ui| {
            if let Some((kind, name)) = &browse {
                if chip(ui, &format!("{}: {name}", kind.key())) {
                    self.browse = None;
                }
            }
            if let Some(name) = &collection {
                if chip(ui, &format!("collection: {name}")) {
                    self.collection = None;
                }
            }
            if let Some(name) = &wiki {
                if chip(ui, &format!("wiki: {name}")) {
                    self.wiki_entry = None;
                    self.related_ids = None;
                }
            }
            if let Some(token) = &tag {
                if chip(ui, token) {
                    self.tag_filter = None;
                }
            }
            if favorites && chip(ui, "favorites") {
                self.favorites_only = false;
            }
            if let Some(value) = &rating {
                if chip(ui, &format!("rating: {value}")) {
                    self.rating_filter = None;
                }
            }
            if let Some(value) = &content {
                if chip(ui, &format!("content: {value}")) {
                    self.content_filter = None;
                }
            }
            if let Some(value) = &kind {
                if chip(ui, &format!("type: {value}")) {
                    self.kind_filter = None;
                }
            }
            if stars > 0 && chip(ui, &format!("{}+ stars", "★".repeat(stars as usize))) {
                self.star_filter = 0;
            }
        });
    }

    fn sidebar(&mut self, ctx: &egui::Context) {
        let series = self.facets.series.clone();
        let artists = self.facets.artists.clone();
        let characters = self.facets.characters.clone();
        let general = self.facets.general.clone();
        let collections = self.facets.collections.clone();
        let counts = self.facets.counts;
        let nav = self.nav();
        let storage = paths::resolve_archive_root(&self.db.config).display().to_string();

        egui::SidePanel::left("browse_sidebar")
            .resizable(false)
            .exact_width(250.0)
            .frame(
                egui::Frame::none()
                    .fill(SIDEBAR_BG)
                    .inner_margin(vec2(14.0, 18.0)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.brand(ui);
                        ui.add_space(12.0);

                        if nav_row(ui, nav == Nav::All, "All media", Some(counts.total)) {
                            self.set_nav(Nav::All);
                        }
                        if nav_row(ui, nav == Nav::Favorites, "Favorites", Some(counts.favorites)) {
                            self.set_nav(Nav::Favorites);
                        }
                        if nav_row(ui, nav == Nav::Images, "Images", Some(counts.images)) {
                            self.set_nav(Nav::Images);
                        }
                        if nav_row(ui, nav == Nav::Videos, "Videos", Some(counts.videos)) {
                            self.set_nav(Nav::Videos);
                        }
                        if nav_row(ui, nav == Nav::Wiki, "Wiki", Some(counts.wiki)) {
                            self.set_nav(Nav::Wiki);
                        }

                        if self.view == View::Wiki {
                            self.wiki_sidebar(ui);
                        } else {
                        ui.add_space(18.0);
                        section_head(ui, "COLLECTIONS", None);
                        if collections.is_empty() {
                            empty_hint(ui, "No collections yet");
                        }
                        for row in &collections {
                            let active = self.collection.as_deref() == Some(row.id.as_str());
                            if filter_row(ui, active, GOLD, &row.name, row.total) {
                                self.toggle_collection(&row.id);
                            }
                        }

                        ui.add_space(18.0);
                        section_head(ui, "SERIES / COPYRIGHT", None);
                        if series.is_empty() {
                            empty_hint(ui, "No series yet");
                        }
                        for (name, count) in &series {
                            let active = self.browse.as_ref()
                                == Some(&(BrowseKind::Series, name.clone()));
                            if filter_row(ui, active, ACCENT, name, *count) {
                                self.toggle_browse(BrowseKind::Series, name);
                            }
                        }

                        ui.add_space(18.0);
                        section_head(ui, "CHARACTERS", None);
                        if characters.is_empty() {
                            empty_hint(ui, "No character tags yet");
                        }
                        for (name, count) in &characters {
                            let token = format!("char:{name}");
                            let active = self.tag_filter.as_deref() == Some(token.as_str());
                            if filter_row(ui, active, GREEN, name, *count) {
                                self.toggle_tag_filter(token);
                            }
                        }

                        ui.add_space(18.0);
                        section_head(ui, "ARTISTS", None);
                        if artists.is_empty() {
                            empty_hint(ui, "No artists yet");
                        }
                        for (name, count) in &artists {
                            let active = self.browse.as_ref()
                                == Some(&(BrowseKind::Artist, name.clone()));
                            if filter_row(ui, active, ACCENT_2, name, *count) {
                                self.toggle_browse(BrowseKind::Artist, name);
                            }
                        }

                        ui.add_space(18.0);
                        section_head(ui, "GENERAL TAGS", None);
                        if general.is_empty() {
                            empty_hint(ui, "No general tags yet");
                        }
                        for (name, count) in &general {
                            let token = format!("tag:{name}");
                            let active = self.tag_filter.as_deref() == Some(token.as_str());
                            if filter_row(ui, active, Color32::from_rgb(0x5a, 0xa9, 0xff), name, *count)
                            {
                                self.toggle_tag_filter(token);
                            }
                        }
                        }

                        ui.add_space(22.0);
                        ui.separator();
                        if footer_link(ui, "Duplicates") {
                            self.duplicate_groups = duplicate_groups(&self.db);
                            self.show_duplicates = true;
                        }
                        if footer_link(ui, "Settings") {
                            self.show_settings = true;
                        }
                        ui.add_space(4.0);
                        ui.label(RichText::new(storage).size(10.0).color(MUTED_2));
                    });
            });
    }

    fn brand(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            egui::Frame::none()
                .fill(ACCENT)
                .rounding(11.0)
                .inner_margin(vec2(10.0, 7.0))
                .show(ui, |ui| {
                    ui.label(RichText::new("✦").size(18.0).color(Color32::WHITE));
                });
            ui.vertical(|ui| {
                ui.label(RichText::new("MOBILIS").size(16.0).strong());
                ui.label(RichText::new("tag-first, local-only").size(11.0).color(MUTED_2));
            });
        });
    }

    /// Wiki view sidebar: entries from `wiki_with_counts` plus the selected
    /// entry's details and cached image.
    fn wiki_sidebar(&mut self, ui: &mut egui::Ui) {
        let rows: Vec<(String, String, String, Vec<String>, String, usize)> = self
            .facets
            .wiki
            .iter()
            .map(|row| {
                (
                    row.id.clone(),
                    row.name.clone(),
                    row.kind.clone(),
                    row.aliases.clone(),
                    row.notes.clone(),
                    row.total,
                )
            })
            .collect();

        ui.add_space(14.0);
        section_head(ui, &format!("WIKI ENTRIES ({})", rows.len()), None);
        if ui.button("Clear wiki filter").clicked() {
            self.wiki_entry = None;
            self.related_ids = None;
        }
        let mut clicked = None;
        for (id, name, kind, aliases, notes, total) in &rows {
            let active = self.wiki_entry.as_deref() == Some(id.as_str());
            let label = RichText::new(format!("{name} ({total})"))
                .size(12.5)
                .color(if active {
                    ACCENT_2
                } else {
                    category_color(kind)
                });
            if ui.selectable_label(active, label).clicked() {
                clicked = Some(id.clone());
            }
            let alias_text = if aliases.is_empty() {
                "no aliases".to_string()
            } else {
                aliases.join(", ")
            };
            ui.label(
                RichText::new(format!("{kind} • {}", truncate(&alias_text, 40)))
                    .size(10.0)
                    .color(MUTED_2),
            );
            if !notes.is_empty() {
                ui.label(
                    RichText::new(truncate(notes, 60))
                        .size(10.0)
                        .italics()
                        .color(MUTED_2),
                );
            }
        }
        if let Some(id) = clicked {
            self.toggle_wiki(&id);
        }

        ui.separator();
        let Some(id) = self.wiki_entry.clone() else {
            ui.label("Select an entry to preview it.");
            return;
        };
        let Some((entry, total)) = self
            .db
            .wiki
            .iter()
            .find(|entry| entry.id == id)
            .map(|entry| (entry.clone(), wiki_core::wiki_item_count(&self.db, entry)))
        else {
            ui.label("This wiki entry is no longer in the archive.");
            return;
        };
        ui.label(RichText::new(entry.name.as_str()).size(15.0).strong());
        ui.label(
            RichText::new(format!("Type: {}   Items: {total}", entry.r#type))
                .size(11.0)
                .color(MUTED),
        );
        if !entry.aliases.is_empty() {
            ui.label(
                RichText::new(format!("Aliases: {}", entry.aliases.join(", ")))
                    .size(11.0)
                    .color(MUTED_2),
            );
        }
        if !entry.notes.is_empty() {
            ui.label(RichText::new(entry.notes.as_str()).size(11.5).color(MUTED));
        }
        match self.wiki_image(ui.ctx(), &id) {
            Some(texture) => {
                let max = ui.available_width().min(200.0);
                let size = texture.size_vec2();
                let scale = (max / size.x.max(1.0)).min(max / size.y.max(1.0));
                ui.add(egui::Image::new((texture.id(), size * scale)));
            }
            None => {
                ui.label(RichText::new("No cached wiki image.").size(11.0).color(MUTED_2));
            }
        }
    }

    fn central(&mut self, ctx: &egui::Context, typing: bool) {
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(BG)
                    .inner_margin(vec2(26.0, 10.0)),
            )
            .show(ctx, |ui| {
                // Take the cached list so the render loop can borrow `self`
                // mutably (select / favorite) while iterating it. It is put
                // back at the end of the frame; a change bumps `db_revision`
                // and the next frame recomputes it in `sync()`.
                let matches = std::mem::take(&mut self.matches);
                self.grid_shortcuts(ui, &matches, typing);

                if self.view == View::Wiki {
                    ui.heading("Wiki");
                    let name = self
                        .wiki_entry
                        .as_ref()
                        .and_then(|id| self.db.wiki.iter().find(|e| &e.id == id))
                        .map(|e| e.name.as_str());
                    match name {
                        Some(name) => ui.label(format!(
                            "{} items related to {name}",
                            matches.len()
                        )),
                        None => ui.weak("Select a wiki entry to filter the grid."),
                    };
                    ui.separator();
                }

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.layout {
                        LayoutMode::Grid => self.grid(ui, &matches),
                        LayoutMode::List => self.list(ui, &matches),
                    });

                self.matches = matches;
            });
    }

    fn grid(&mut self, ui: &mut egui::Ui, matches: &[Item]) {
        if matches.is_empty() {
            ui.add_space(40.0);
            ui.vertical_centered(|ui| {
                ui.heading("No matching items");
                ui.weak("Try a different search or clear the filters.");
            });
            return;
        }
        let available = ui.available_width();
        let spacing = ui.spacing().item_spacing.x;
        let columns =
            (((available + spacing) / (THUMB_SIZE + spacing)).floor() as usize).max(1);
        // Stretch the cards to fill the row like the browser's
        // `repeat(auto-fill, minmax(190px, 1fr))`.
        let card_width =
            ((available - spacing * (columns.saturating_sub(1)) as f32) / columns as f32).floor();
        for chunk in matches.chunks(columns) {
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                for item in chunk {
                    self.card(ui, item, card_width);
                }
            });
            ui.add_space(CARD_GAP);
        }
    }

    fn list(&mut self, ui: &mut egui::Ui, matches: &[Item]) {
        if matches.is_empty() {
            ui.add_space(40.0);
            ui.vertical_centered(|ui| {
                ui.heading("No matching items");
            });
            return;
        }
        for item in matches {
            let selected = self.selected_id.as_deref() == Some(item.id.as_str());
            let texture = self.thumbnail(ui.ctx(), &item.id);
            let mut open = false;
            let mut toggle_fav = false;
            egui::Frame::none()
                .fill(PANEL)
                .stroke(egui::Stroke::new(1.0_f32, if selected { ACCENT } else { BORDER }))
                .rounding(10.0)
                .inner_margin(vec2(10.0, 7.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let (rect, response) =
                            ui.allocate_exact_size(vec2(54.0, 40.0), egui::Sense::click());
                        match &texture {
                            Some(texture) => {
                                ui.painter().image(
                                    texture.id(),
                                    rect,
                                    cover_uv(texture.size_vec2(), rect.size()),
                                    Color32::WHITE,
                                );
                            }
                            None => {
                                ui.painter().rect_filled(rect, 6.0, PANEL_2);
                                ui.painter().text(
                                    rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    "no preview",
                                    egui::FontId::proportional(10.0),
                                    MUTED_2,
                                );
                            }
                        }
                        if response.clicked() {
                            open = true;
                        }
                        ui.allocate_ui_with_layout(
                            vec2(260.0, 40.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                let title = display_title(item);
                                if ui
                                    .add(
                                        egui::Label::new(RichText::new(truncate(&title, 40)).strong())
                                            .sense(egui::Sense::click()),
                                    )
                                    .clicked()
                                {
                                    open = true;
                                }
                                ui.label(
                                    RichText::new(format!(
                                        "{} • {}",
                                        non_empty(&item.artist, "unknown artist"),
                                        non_empty(&item.fandom, "no series")
                                    ))
                                    .size(11.0)
                                    .color(MUTED_2),
                                );
                            },
                        );
                        ui.label(RichText::new(truncate(&item.tags.join(", "), 30)).size(11.0).color(MUTED));
                        ui.label(RichText::new(&item.contentRating).size(10.0).color(rating_color(&item.contentRating)));
                        stars(ui, item.rating.round().clamp(0.0, 5.0) as u8);
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("♥")
                                        .color(if item.favorite { ACCENT_2 } else { MUTED_2 }),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            toggle_fav = true;
                        }
                    });
                });
            if open {
                self.select(&item.id);
            }
            if toggle_fav {
                self.toggle_favorite(&item.id);
            }
        }
    }

    fn card(&mut self, ui: &mut egui::Ui, item: &Item, width: f32) {
        let selected = self.selected_id.as_deref() == Some(item.id.as_str());
        let texture = self.thumbnail(ui.ctx(), &item.id);
        let mut open = false;
        let mut toggle_fav = false;

        egui::Frame::none()
            .fill(PANEL)
            .stroke(egui::Stroke::new(1.0_f32, if selected { ACCENT } else { BORDER }))
            .rounding(14.0)
            .show(ui, |ui| {
                ui.set_width(width);
                // The parent row is a horizontal layout, so force the card's
                // own contents into a column: thumbnail on top, body below.
                ui.vertical(|ui| {
                    ui.set_width(width);
                let (rect, image_response) =
                    ui.allocate_exact_size(Vec2::splat(width), egui::Sense::click());
                ui.painter().rect_filled(rect, 0.0, PANEL_2);

                {
                    let painter = ui.painter();
                    match &texture {
                        Some(texture) => {
                            painter.image(
                                texture.id(),
                                rect,
                                cover_uv(texture.size_vec2(), rect.size()),
                                Color32::WHITE,
                            );
                        }
                        None => {
                            let (placeholder, font_size) = if is_video(item) {
                                ("▶", 34.0)
                            } else {
                                ("no preview", 11.0)
                            };
                            painter.text(
                                rect.center(),
                                egui::Align2::CENTER_CENTER,
                                placeholder,
                                egui::FontId::proportional(font_size),
                                MUTED_2,
                            );
                        }
                    }
                    if image_response.hovered() {
                        painter.rect_stroke(
                            rect,
                            0.0,
                            egui::Stroke::new(1.5_f32, ACCENT),
                        );
                    }
                    if item.favorite {
                        painter.text(
                            rect.left_top() + vec2(10.0, 7.0),
                            egui::Align2::LEFT_TOP,
                            "♥",
                            egui::FontId::proportional(17.0),
                            ACCENT_2,
                        );
                    }
                    if is_video(item) {
                        painter.text(
                            rect.right_top() + vec2(-10.0, 8.0),
                            egui::Align2::RIGHT_TOP,
                            "▶",
                            egui::FontId::proportional(13.0),
                            Color32::WHITE,
                        );
                    }
                    if !item.contentRating.is_empty() {
                        let color = rating_color(&item.contentRating);
                        let galley = painter.layout_no_wrap(
                            item.contentRating.to_uppercase(),
                            egui::FontId::proportional(9.0),
                            color,
                        );
                        let size = galley.size() + vec2(10.0, 3.0);
                        let pill = Rect::from_min_size(
                            rect.right_bottom() - vec2(size.x + 8.0, size.y + 8.0),
                            size,
                        );
                        painter.rect_filled(pill, 5.0, Color32::from_black_alpha(170));
                        painter.galley(pill.min + vec2(5.0, 1.5), galley, color);
                    }
                }

                if image_response.clicked() {
                    open = true;
                }

                egui::Frame::none()
                    .inner_margin(vec2(11.0, 9.0))
                    .show(ui, |ui| {
                        ui.set_width(width - 22.0);
                        let title = display_title(item);
                        if ui
                            .add(
                                egui::Label::new(
                                    RichText::new(truncate(&title, 26)).size(13.0).strong(),
                                )
                                .sense(egui::Sense::click()),
                            )
                            .clicked()
                        {
                            open = true;
                        }
                        ui.label(
                            RichText::new(format!(
                                "{} • {}",
                                non_empty(&item.artist, "unknown artist"),
                                non_empty(&item.fandom, "no series")
                            ))
                            .size(11.0)
                            .color(MUTED),
                        );
                        if !item.tags.is_empty() {
                            ui.horizontal_wrapped(|ui| {
                                for tag in item.tags.iter().take(3) {
                                    mini_tag(ui, tag);
                                }
                            });
                        }
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            stars(ui, item.rating.round().clamp(0.0, 5.0) as u8);
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("♥")
                                                    .size(15.0)
                                                    .color(if item.favorite {
                                                        ACCENT_2
                                                    } else {
                                                        MUTED_2
                                                    }),
                                            )
                                            .frame(false),
                                        )
                                        .clicked()
                                    {
                                        toggle_fav = true;
                                    }
                                },
                            );
                        });
                    });
            });
            });

        if open {
            self.select(&item.id);
        }
        if toggle_fav {
            self.toggle_favorite(&item.id);
        }
    }

    fn details_panel(&mut self, ctx: &egui::Context) {
        let categories = self.facets.categories.clone();
        egui::SidePanel::right("details_panel")
            .resizable(true)
            .default_width(340.0)
            .frame(
                egui::Frame::none()
                    .fill(SIDEBAR_BG)
                    .inner_margin(vec2(16.0, 14.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Details").size(17.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.selected_id.is_some() && ui.small_button("×").clicked() {
                            self.selected_id = None;
                            self.tags_edit.clear();
                        }
                    });
                });
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let selected_id = self.selected_id.clone();
                    let mut save_clicked = false;
                    let mut reveal_path = None;
                    if let Some(id) = selected_id {
                        if let Some(item) = self.db.items.iter_mut().find(|item| item.id == id) {
                            ui.label(
                                RichText::new(display_title(item)).heading().color(TEXT),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "{} • {} • {}",
                                    item.filename,
                                    format_size(item.size),
                                    if is_video(item) { "video" } else { "image" }
                                ))
                                .size(11.0)
                                .color(MUTED_2),
                            );
                            section_title(ui, "CONTENT RATING");
                            content_rating_pills(ui, &mut item.contentRating);
                            section_title(ui, "STAR RATING");
                            star_rating(ui, &mut item.rating);
                            ui.checkbox(&mut item.favorite, "Favorite");
                            section_title(ui, "METADATA");
                            field(ui, "Title", &mut item.title);
                            field(ui, "Artist", &mut item.artist);
                            field(ui, "Fandom", &mut item.fandom);
                            section_title(ui, "TAGS");
                            ui.add(
                                egui::TextEdit::multiline(&mut self.tags_edit)
                                    .desired_rows(2)
                                    .desired_width(f32::INFINITY)
                                    .hint_text("tag, tag, character:name"),
                            );
                            tag_chips(ui, &self.tags_edit, &categories);
                            section_title(ui, "NOTE");
                            ui.add(
                                egui::TextEdit::multiline(&mut item.note)
                                    .desired_rows(3)
                                    .desired_width(f32::INFINITY),
                            );
                            section_title(ui, "SOURCE");
                            field(ui, "URL", &mut item.sourceUrl);
                            field(ui, "Handle", &mut item.sourceHandle);
                            field(ui, "Author", &mut item.sourceAuthor);
                            field(ui, "Text", &mut item.sourceText);
                            field(ui, "Path", &mut item.sourcePath);
                            section_title(ui, "FILE");
                            egui::Frame::none()
                                .fill(BG)
                                .stroke(egui::Stroke::new(1.0_f32, BORDER))
                                .rounding(8.0)
                                .inner_margin(vec2(9.0, 7.0))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(&item.path).size(11.0).color(MUTED),
                                    );
                                });
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(format!("ID: {}", item.id))
                                    .size(10.0)
                                    .color(MUTED_2),
                            );
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                if ui.button("Show in folder").clicked() {
                                    reveal_path = Some(item.path.clone());
                                }
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Save").strong().color(Color32::WHITE),
                                        )
                                        .fill(ACCENT),
                                    )
                                    .clicked()
                                {
                                    save_clicked = true;
                                }
                            });
                        } else {
                            ui.label("Selected item is no longer in the archive.");
                        }
                    } else {
                        ui.add_space(10.0);
                        ui.label(RichText::new("Select an item in the grid to view its details.").color(MUTED));
                        ui.add_space(4.0);
                        ui.weak("Edits stay in memory until you press Save.");
                    }
                    // The mutable borrow of `self.db` above has ended here.
                    if save_clicked {
                        self.save();
                    }
                    if let Some(path) = reveal_path {
                        self.reveal(&path);
                    }
                });
            });
    }

    fn windows(&mut self, ctx: &egui::Context) {
        if self.show_settings {
            let mut open = self.show_settings;
            egui::Window::new("Settings")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(format!(
                        "Archive folder: {}",
                        paths::resolve_archive_root(&self.db.config).display()
                    ));
                    ui.label(format!("Storage backend: {}", self.db.config.backend));
                    ui.label(format!(
                        "{} items • {} collections • {} wiki entries",
                        self.db.items.len(),
                        self.db.collections.len(),
                        self.db.wiki.len()
                    ));
                    ui.separator();
                    ui.weak(
                        "Editing settings from the native window is not implemented yet. \
                         Use the browser dashboard for archive root, folder template, tag \
                         categories, duplicate handling, backend switching and the SauceNAO key.",
                    );
                });
            self.show_settings = open;
        }

        if self.show_duplicates {
            let mut open = self.show_duplicates;
            let groups = self.duplicate_groups.clone();
            let mut clicked_id: Option<String> = None;
            egui::Window::new("Duplicates")
                .open(&mut open)
                .collapsible(false)
                .resizable(true)
                .default_width(520.0)
                .show(ctx, |ui| {
                    if groups.is_empty() {
                        ui.label("No exact or near duplicates found.");
                    }
                    for group in &groups {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(format!(
                                "{} duplicates · {} items",
                                group.kind,
                                group.items.len()
                            ))
                            .strong(),
                        );
                        for (id, title) in &group.items {
                            ui.horizontal(|ui| {
                                if ui.link(truncate(title, 48)).clicked() {
                                    clicked_id = Some(id.clone());
                                }
                                if id == &group.keep_id {
                                    ui.label(
                                        RichText::new("KEEP")
                                            .size(9.0)
                                            .color(ACCENT_TEXT),
                                    );
                                }
                            });
                        }
                    }
                });
            self.show_duplicates = open;
            if let Some(id) = clicked_id {
                self.select(&id);
            }
        }
    }
}

impl eframe::App for DesktopApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.ui(ctx);
    }
}

/// Launch the native window. Called from `main()` for `--desktop` / `--gui`.
pub fn run() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("MOBILIS")
            .with_inner_size([1500.0, 940.0])
            .with_min_inner_size([900.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "MOBILIS",
        options,
        Box::new(|cc| {
            install_theme(&cc.egui_ctx);
            Ok(Box::new(DesktopApp::new()))
        }),
    )
}

/* ------------------------------------------------------------------ */
/* Derived data                                                        */
/* ------------------------------------------------------------------ */

fn build_facets(db: &Db) -> Facets {
    let context = category_context(db);
    let mut categories: HashMap<String, String> = HashMap::new();
    for item in &db.items {
        for tag in &item.tags {
            categories
                .entry(tag.clone())
                .or_insert_with(|| tag_category(db, &context, tag));
        }
    }
    for entry in &db.wiki {
        categories
            .entry(entry.name.clone())
            .or_insert_with(|| entry.r#type.clone());
    }

    let mut characters: BTreeMap<String, usize> = BTreeMap::new();
    let mut general: BTreeMap<String, usize> = BTreeMap::new();
    for item in &db.items {
        for tag in &item.tags {
            match categories.get(tag).map(String::as_str).unwrap_or("general") {
                "character" => *characters.entry(tag.clone()).or_default() += 1,
                "general" => *general.entry(tag.clone()).or_default() += 1,
                _ => {}
            }
        }
    }

    let counts = Counts {
        total: db.items.len(),
        favorites: db.items.iter().filter(|item| item.favorite).count(),
        images: db.items.iter().filter(|item| !is_video(item)).count(),
        videos: db.items.iter().filter(|item| is_video(item)).count(),
        wiki: db.wiki.len(),
    };

    Facets {
        series: distinct_values(&db.items, |item| item.fandom.as_str()),
        artists: distinct_values(&db.items, |item| item.artist.as_str()),
        characters: characters.into_iter().collect(),
        general: general.into_iter().collect(),
        collections: collection_rows(db),
        wiki: wiki_rows(db),
        categories,
        counts,
    }
}

fn wiki_rows(db: &Db) -> Vec<WikiRow> {
    let mut rows: Vec<WikiRow> = wiki_core::wiki_with_counts(db)
        .iter()
        .filter_map(|value| {
            let map = value.as_object()?;
            Some(WikiRow {
                id: map
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                name: map
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                kind: map
                    .get("type")
                    .and_then(Value::as_str)
                    .unwrap_or("general")
                    .to_string(),
                aliases: map
                    .get("aliases")
                    .and_then(Value::as_array)
                    .map(|list| {
                        list.iter()
                            .filter_map(|value| value.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default(),
                notes: map
                    .get("notes")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                total: map.get("total").and_then(Value::as_u64).unwrap_or(0) as usize,
            })
        })
        .collect();
    rows.sort_by(|a, b| {
        a.kind
            .cmp(&b.kind)
            .then(b.total.cmp(&a.total))
            .then_with(|| a.name.cmp(&b.name))
    });
    rows
}

fn collection_rows(db: &Db) -> Vec<CollectionRow> {
    db.collections
        .iter()
        .map(|collection| CollectionRow {
            id: collection.id.clone(),
            name: collection_name(collection),
            total: db
                .items
                .iter()
                .filter(|item| item.collectionIds.contains(&collection.id))
                .count(),
        })
        .collect()
}

/// There is no `name` field on `models::Collection`; it lives in `extra`.
fn collection_name(collection: &Collection) -> String {
    collection
        .extra
        .get("name")
        .map(jsutil::js_to_string)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| collection.id.clone())
}

fn duplicate_groups(db: &Db) -> Vec<DupGroup> {
    let value = crate::media::find_duplicate_groups(db);
    let mut groups = Vec::new();
    for (kind, key) in [("Exact", "exact"), ("Near", "near")] {
        let Some(list) = value.get(key).and_then(Value::as_array) else {
            continue;
        };
        for group in list {
            let keep_id = group
                .get("keepId")
                .map(jsutil::js_to_string)
                .unwrap_or_default();
            let mut items = Vec::new();
            if let Some(array) = group.get("items").and_then(Value::as_array) {
                for item in array {
                    let id = item.get("id").map(jsutil::js_to_string).unwrap_or_default();
                    let title = ["title", "filename"]
                        .iter()
                        .find_map(|key| item.get(*key).and_then(Value::as_str))
                        .unwrap_or("(untitled)")
                        .to_string();
                    items.push((id, title));
                }
            }
            groups.push(DupGroup {
                kind,
                keep_id,
                items,
            });
        }
    }
    groups
}

/* ------------------------------------------------------------------ */
/* Widgets                                                             */
/* ------------------------------------------------------------------ */

fn nav_row(
    ui: &mut egui::Ui,
    active: bool,
    label: &str,
    count: Option<usize>,
) -> bool {
    let response = egui::Frame::none()
        .fill(if active { accent_bg(40) } else { Color32::TRANSPARENT })
        .rounding(9.0)
        .inner_margin(vec2(11.0, 8.0))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                let color = if active { ACCENT_TEXT } else { MUTED };
                ui.label(RichText::new(label).size(13.5).color(color));
                if let Some(count) = count {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(count.to_string()).size(10.0).color(MUTED_2));
                    });
                }
            });
        })
        .response;
    response.interact(egui::Sense::click()).clicked()
}

fn section_head(ui: &mut egui::Ui, label: &str, trailing: Option<&str>) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .size(10.0)
                .strong()
                .color(MUTED_2),
        );
        if let Some(trailing) = trailing {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(trailing).size(12.0).color(MUTED_2));
            });
        }
    });
    ui.add_space(2.0);
}

fn filter_row(
    ui: &mut egui::Ui,
    active: bool,
    dot: Color32,
    name: &str,
    count: usize,
) -> bool {
    let response = egui::Frame::none()
        .fill(if active {
            Color32::from_rgba_unmultiplied(0xff, 0x6b, 0x9d, 22)
        } else {
            Color32::TRANSPARENT
        })
        .rounding(8.0)
        .inner_margin(vec2(11.0, 5.0))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(6.0), egui::Sense::hover());
                ui.painter().circle_filled(rect.center(), 3.0, dot);
                ui.label(
                    RichText::new(truncate(name, 26))
                        .size(12.5)
                        .color(if active { ACCENT_2 } else { MUTED }),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(count.to_string()).size(10.0).color(MUTED_2));
                });
            });
        })
        .response;
    response.interact(egui::Sense::click()).clicked()
}

fn footer_link(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add(
        egui::Button::new(RichText::new(label).size(13.0).color(MUTED))
            .frame(false)
            .min_size(vec2(ui.available_width(), 26.0)),
    )
    .clicked()
}

fn empty_hint(ui: &mut egui::Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .size(11.5)
            .italics()
            .color(MUTED_2),
    );
}

fn chip(ui: &mut egui::Ui, label: &str) -> bool {
    let response = egui::Frame::none()
        .fill(Color32::from_rgba_unmultiplied(0x8b, 0x6c, 0xff, 36))
        .stroke(egui::Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(0x8b, 0x6c, 0xff, 90),
        ))
        .rounding(20.0)
        .inner_margin(vec2(10.0, 3.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(label).size(12.0).color(ACCENT_TEXT));
                ui.label(RichText::new("×").size(14.0).color(ACCENT_TEXT));
            });
        })
        .response;
    response.interact(egui::Sense::click()).clicked()
}

fn mini_tag(ui: &mut egui::Ui, tag: &str) {
    egui::Frame::none()
        .fill(PANEL_2)
        .rounding(5.0)
        .inner_margin(vec2(6.0, 2.0))
        .show(ui, |ui| {
            ui.label(RichText::new(truncate(tag, 16)).size(10.0).color(MUTED));
        });
}

fn stars(ui: &mut egui::Ui, value: u8) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 1.0;
        for star in 1..=5u8 {
            let color = if star <= value { GOLD } else { STAR_OFF };
            ui.label(RichText::new("★").size(12.0).color(color));
        }
    });
}

fn section_title(ui: &mut egui::Ui, text: &str) {
    ui.add_space(10.0);
    ui.label(
        RichText::new(text)
            .size(10.5)
            .strong()
            .color(MUTED_2),
    );
    ui.add_space(2.0);
}

fn field(ui: &mut egui::Ui, label: &str, value: &mut String) {
    ui.add_space(5.0);
    ui.label(
        RichText::new(label.to_uppercase())
            .size(10.0)
            .strong()
            .color(MUTED),
    );
    ui.add(egui::TextEdit::singleline(value).desired_width(f32::INFINITY));
}

fn content_rating_pills(ui: &mut egui::Ui, value: &mut String) {
    ui.horizontal(|ui| {
        for option in CONTENT_RATINGS {
            let on = value == option;
            let button = egui::Button::new(
                RichText::new(option.to_uppercase())
                    .size(10.0)
                    .strong()
                    .color(if on { Color32::WHITE } else { MUTED }),
            )
            .fill(if on { rating_color(option) } else { BG })
            .stroke(egui::Stroke::new(1.0_f32, BORDER));
            if ui.add(button).clicked() {
                *value = option.to_string();
            }
        }
    });
}

fn star_rating(ui: &mut egui::Ui, value: &mut f64) {
    ui.horizontal(|ui| {
        for star in 1..=5u8 {
            let on = value.round().clamp(0.0, 5.0) as u8 >= star;
            if ui
                .add(
                    egui::Button::new(
                        RichText::new("★")
                            .size(22.0)
                            .color(if on { GOLD } else { STAR_OFF }),
                    )
                    .frame(false),
                )
                .clicked()
            {
                *value = if value.round() as u8 == star {
                    0.0
                } else {
                    star as f64
                };
            }
        }
        let mut text = format!("{value}");
        if ui
            .add(egui::TextEdit::singleline(&mut text).desired_width(48.0))
            .changed()
        {
            if let Ok(parsed) = text.parse::<f64>() {
                *value = parsed;
            }
        }
    });
}

/* ------------------------------------------------------------------ */
/* Helpers                                                             */
/* ------------------------------------------------------------------ */

/// Tag-category colors from the README: artist pink, copyright purple,
/// character green, general blue.
fn category_color(category: &str) -> egui::Color32 {
    match category {
        "artist" => egui::Color32::from_rgb(0xF4, 0x8F, 0xB1),
        "copyright" => egui::Color32::from_rgb(0xBA, 0x9C, 0xE8),
        "character" => egui::Color32::from_rgb(0x8B, 0xD0, 0x8D),
        _ => egui::Color32::from_rgb(0x7F, 0xB8, 0xEF),
    }
}

/// Colored chips for the tags currently in the details editor.
fn tag_chips(ui: &mut egui::Ui, tags_edit: &str, categories: &HashMap<String, String>) {
    let tags = parse_tags(tags_edit);
    if tags.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        for tag in tags {
            let category = categories.get(tag).map(String::as_str).unwrap_or("general");
            let color = category_color(category);
            egui::Frame::none()
                .fill(Color32::from_rgba_unmultiplied(
                    color.r(),
                    color.g(),
                    color.b(),
                    28,
                ))
                .stroke(egui::Stroke::new(
                    1.0_f32,
                    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 70),
                ))
                .rounding(6.0)
                .inner_margin(vec2(7.0, 2.0))
                .show(ui, |ui| {
                    ui.label(RichText::new(tag).size(11.0).color(color));
                });
        }
    });
}

fn parse_tags(tags_edit: &str) -> Vec<&str> {
    tags_edit
        .split(',')
        .map(str::trim)
        .filter(|tag| !tag.is_empty())
        .collect()
}

fn is_video(item: &Item) -> bool {
    item.kind == "video" || item.mime.starts_with("video/")
}

fn display_title(item: &Item) -> String {
    if item.title.is_empty() {
        item.filename.clone()
    } else {
        item.title.clone()
    }
}

fn non_empty<'a>(value: &'a str, fallback: &'a str) -> &'a str {
    if value.trim().is_empty() {
        fallback
    } else {
        value
    }
}

fn format_size(bytes: i64) -> String {
    let bytes = bytes.max(0) as f64;
    if bytes >= 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1} GB", bytes / (1024.0 * 1024.0 * 1024.0))
    } else if bytes >= 1024.0 * 1024.0 {
        format!("{:.1} MB", bytes / (1024.0 * 1024.0))
    } else if bytes >= 1024.0 {
        format!("{:.0} KB", bytes / 1024.0)
    } else {
        format!("{bytes:.0} B")
    }
}

/// UV rectangle that crops a texture to fill `target` like CSS `object-fit: cover`.
fn cover_uv(texture: Vec2, target: Vec2) -> Rect {
    if texture.x <= 0.0 || texture.y <= 0.0 {
        return Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    }
    let scale = (target.x / texture.x).max(target.y / texture.y);
    let visible = target / scale;
    Rect::from_center_size(
        pos2(0.5, 0.5),
        vec2(
            (visible.x / texture.x).min(1.0),
            (visible.y / texture.y).min(1.0),
        ),
    )
}

/// `explorer /select,"<abs path>"` — the same reveal command as `/api/reveal`.
#[cfg(target_os = "windows")]
fn reveal_in_explorer(full: &Path) -> Result<(), String> {
    let arg = format!("/select,\"{}\"", full.to_string_lossy().replace('"', "\\\""));
    std::process::Command::new("explorer")
        .arg(arg)
        .spawn()
        .map(|_| ())
        .map_err(|err| err.to_string())
}

#[cfg(not(target_os = "windows"))]
fn reveal_in_explorer(_full: &Path) -> Result<(), String> {
    Err("Show in folder is only supported on Windows".to_string())
}

/// URLSearchParams-style encoding for a single query value.
fn form_encode(value: &str) -> String {
    url::form_urlencoded::byte_serialize(value.as_bytes()).collect()
}

/// Decode an image file into an egui texture (used for thumbs and wiki images).
fn decode_image(
    ctx: &egui::Context,
    path: &Path,
    label: &str,
) -> Option<egui::TextureHandle> {
    let bytes = std::fs::read(path).ok()?;
    let decoded = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let size = [decoded.width() as usize, decoded.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, decoded.as_flat_samples().as_slice());
    Some(ctx.load_texture(
        label.to_string(),
        color,
        egui::TextureOptions::LINEAR,
    ))
}

/// Decode `<app root>/data/thumbs/<id>.jpg` into an egui texture.
fn load_thumbnail(ctx: &egui::Context, id: &str) -> Option<egui::TextureHandle> {
    decode_image(
        ctx,
        &paths::thumb_dir().join(format!("{id}.jpg")),
        &format!("thumb/{id}"),
    )
}

/// Distinct non-empty values with occurrence counts, sorted by value.
fn distinct_values(items: &[Item], field: impl Fn(&Item) -> &str) -> Vec<(String, usize)> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for item in items {
        let value = field(item).trim();
        if !value.is_empty() {
            *counts.entry(value.to_string()).or_insert(0) += 1;
        }
    }
    counts.into_iter().collect()
}

/// Keep long names/notes from stretching the sidebar.
fn truncate(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}
