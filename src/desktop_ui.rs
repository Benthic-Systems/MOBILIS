//! Native desktop GUI for MOBILIS (egui / eframe).
//!
//! This module is launched from `main()` with `--desktop` (or `--gui`). It is
//! deliberately a thin view over the *real* backend modules: the archive is
//! loaded with `store::load_state()`, filtering/sorting goes through
//! `search::filter_items` with a `router::Query`, item records are the actual
//! `models::Item` type, wiki data comes from `wiki_core` helpers, and stored
//! paths are resolved with `paths::from_stored_path`.
//! Nothing here redefines the on-disk schema or reimplements search.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Display;
use std::path::Path;
use std::str::FromStr;

use eframe::egui;
use egui::{ColorImage, TextureHandle, Vec2};
use serde_json::Value;

use crate::models::{Collection, Item, CONTENT_RATINGS};
use crate::router::Query;
use crate::search::{category_context, filter_items, tag_category};
use crate::state::Db;
use crate::{jsutil, paths, store, wiki_core};

/// Edge length, in logical points, of one thumbnail cell in the grid.
const THUMB_SIZE: f32 = 144.0;

/// Id of the search box, used to focus it from the keyboard shortcuts.
const SEARCH_FIELD: &str = "desktop_search_field";

/// Which major view the window shows. Switching views changes the sidebar
/// content and the scope of the center grid (the grid itself is always there).
#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Media,
    Wiki,
    Collections,
}

impl View {
    const ALL: [View; 3] = [View::Media, View::Wiki, View::Collections];

    fn label(self) -> &'static str {
        match self {
            View::Media => "Media",
            View::Wiki => "Wiki",
            View::Collections => "Collections",
        }
    }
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
            SortMode::Newest => "Newest",
            SortMode::Oldest => "Oldest",
            SortMode::Title => "Title",
            SortMode::Rating => "Rating",
            SortMode::Fandom => "Fandom",
            SortMode::Size => "Size",
        }
    }

    /// Value of the `sort` key handed to `filter_items`. "newest" is not a
    /// special case in the backend: it is the default branch, which is fine.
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

struct DesktopApp {
    /// The exact in-memory state the axum server uses.
    db: Db,
    view: View,
    /// Free-text search, passed to the backend as the `q` query parameter.
    query: String,
    sort: SortMode,
    /// Selected item is tracked by id (indices change when the sort changes).
    selected_id: Option<String>,
    /// Optional facet filter coming from a sidebar click.
    browse: Option<(BrowseKind, String)>,
    /// Collection id filter, handed to the backend as the `collection` param.
    collection: Option<String>,
    /// Selected wiki entry; the grid is scoped to its related item ids.
    wiki_entry: Option<String>,
    related_ids: Option<HashSet<String>>,
    /// Quick filters appended to `q` as real search tokens.
    favorites_only: bool,
    rating_filter: Option<String>,
    kind_filter: Option<String>,
    /// Editable copy of the selected item's tags (comma separated).
    tags_edit: String,
    /// Lazily decoded thumbnails; `None` means "missing or undecodable".
    textures: HashMap<String, Option<TextureHandle>>,
    /// Lazily decoded cached wiki images, keyed by wiki entry id.
    wiki_textures: HashMap<String, Option<TextureHandle>>,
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
        Self {
            db,
            view: View::Media,
            query: String::new(),
            sort: SortMode::Newest,
            selected_id: None,
            browse: None,
            collection: None,
            wiki_entry: None,
            related_ids: None,
            favorites_only: false,
            rating_filter: None,
            kind_filter: None,
            tags_edit: String::new(),
            textures: HashMap::new(),
            wiki_textures: HashMap::new(),
            error,
            status,
        }
    }

    /// Re-read config + archive from disk, keeping the current view settings.
    fn rescan(&mut self) {
        match store::load_state() {
            Ok(db) => {
                let live: HashSet<&str> = db.items.iter().map(|item| item.id.as_str()).collect();
                self.textures.retain(|id, _| live.contains(id.as_str()));
                // Wiki images are cached by entry id, so stale entries are
                // dropped here too: both texture caches stay bounded.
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
                // Recompute the wiki scope from the fresh archive.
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

    /// Quick-filter widgets become ordinary `q` tokens (`fav:yes`, `rating:`,
    /// `type:`), so `filter_items` remains the single source of truth.
    fn quick_tokens(&self) -> Vec<String> {
        let mut tokens = Vec::new();
        if self.favorites_only {
            tokens.push("fav:yes".to_string());
        }
        if let Some(rating) = &self.rating_filter {
            tokens.push(format!("rating:{rating}"));
        }
        if let Some(kind) = &self.kind_filter {
            tokens.push(format!("type:{kind}"));
        }
        tokens
    }

    /// Build the query consumed by the real `search::filter_items` pipeline.
    /// Values are form-encoded because `Query::parse` uses URLSearchParams
    /// semantics (so a value containing `&` or `=` stays a single value).
    fn effective_query(&self) -> Query {
        let mut q = self.query.clone();
        for token in self.quick_tokens() {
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
        pairs.push(format!("sort={}", self.sort.key()));
        Query::parse(Some(&pairs.join("&")))
    }

    /// `filter_items` does the filtering and sorting; a selected wiki entry
    /// only narrows the resulting list to its related ids (order preserved).
    fn filtered(&self) -> Vec<Item> {
        let mut items = filter_items(&self.db, &self.effective_query());
        if let Some(ids) = &self.related_ids {
            items.retain(|item| ids.contains(&item.id));
        }
        items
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
        self.status = Some(match &self.collection {
            Some(id) => format!("Filtering by collection {id}"),
            None => "Cleared collection filter".to_string(),
        });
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
        self.selected_id = None;
        self.tags_edit.clear();
        self.status = Some("Cleared sidebar filters and selection".to_string());
    }

    /// Decode `<archive root>/data/thumbs/<id>.jpg` once per id and cache it.
    fn thumbnail(&mut self, ctx: &egui::Context, id: &str) -> Option<TextureHandle> {
        if let Some(cached) = self.textures.get(id) {
            return cached.clone();
        }
        let loaded = load_thumbnail(ctx, id);
        self.textures.insert(id.to_string(), loaded.clone());
        loaded
    }

    /// Decode the selected wiki entry's cached image (if any) the same way as
    /// thumbnails. Cached by entry id; the cache is pruned on rescan.
    fn wiki_image(&mut self, ctx: &egui::Context, id: &str) -> Option<TextureHandle> {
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

    /// Category for every tag currently in the editor, via the real
    /// `category_context` / `tag_category` lookups.
    fn tag_categories(&self) -> HashMap<String, String> {
        let ctx = category_context(&self.db);
        let mut result = HashMap::new();
        for tag in parse_tags(&self.tags_edit) {
            result
                .entry(tag.to_string())
                .or_insert_with(|| tag_category(&self.db, &ctx, tag));
        }
        result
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
        match result {
            Ok(()) => {
                self.error = None;
                self.status = Some(format!("Saved {} items", self.db.items.len()));
            }
            Err(err) => self.error = Some(format!("Could not save archive: {err}")),
        }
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

    /// Arrow keys / J K move the selection in the visible grid order, read
    /// through `ui.input` inside the center panel.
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

    fn ui(&mut self, ctx: &egui::Context) {
        let matches = self.filtered();
        let series = distinct_values(&self.db.items, |item| item.fandom.as_str());
        let artists = distinct_values(&self.db.items, |item| item.artist.as_str());
        let wiki_rows = wiki_rows(&self.db);
        let collections = collection_rows(&self.db);
        let tag_categories = self.tag_categories();
        let quick_tokens = self.quick_tokens();
        let typing = ctx.memory(|mem| mem.focused().is_some());

        self.handle_shortcuts(ctx, typing);

        // ---------- Top bar: view tabs, search, quick filters, banners ----------
        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("MOBILIS");
                ui.separator();
                for view in View::ALL {
                    ui.selectable_value(&mut self.view, view, view.label());
                }
                ui.separator();
                ui.label("Search");
                ui.add(
                    egui::TextEdit::singleline(&mut self.query)
                        .id(egui::Id::new(SEARCH_FIELD))
                        .desired_width(300.0)
                        .hint_text("artist:name tag:foo -fav:no"),
                );
                ui.label(format!("{} / {} items", matches.len(), self.db.items.len()));
                if ui.button("Rescan").clicked() {
                    self.rescan();
                }
                egui::ComboBox::from_label("Sort")
                    .selected_text(self.sort.label())
                    .show_ui(ui, |ui| {
                        for mode in SortMode::ALL {
                            ui.selectable_value(&mut self.sort, mode, mode.label());
                        }
                    });
            });
            ui.horizontal(|ui| {
                ui.weak("Quick filters");
                ui.checkbox(&mut self.favorites_only, "Favorites");
                egui::ComboBox::from_id_salt("quick_rating")
                    .selected_text(self.rating_filter.as_deref().unwrap_or("Any rating"))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.rating_filter, None, "Any rating");
                        for option in CONTENT_RATINGS {
                            ui.selectable_value(
                                &mut self.rating_filter,
                                Some(option.to_string()),
                                option,
                            );
                        }
                    });
                egui::ComboBox::from_id_salt("quick_kind")
                    .selected_text(self.kind_filter.as_deref().unwrap_or("Any kind"))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.kind_filter, None, "Any kind");
                        for option in ["image", "video"] {
                            ui.selectable_value(
                                &mut self.kind_filter,
                                Some(option.to_string()),
                                option,
                            );
                        }
                    });
                if !quick_tokens.is_empty() {
                    ui.weak(format!("q: {}", quick_tokens.join(" ")));
                }
                if ui.button("Clear filters").clicked() {
                    self.clear_filters();
                }
                ui.weak("Keys: / or Ctrl+F, Esc, arrows / J K");
            });
            ui.horizontal(|ui| {
                if let Some(error) = &self.error {
                    ui.colored_label(egui::Color32::RED, error);
                } else if let Some(status) = &self.status {
                    ui.colored_label(egui::Color32::GREEN, status);
                } else {
                    ui.weak(format!(
                        "Files: {}  •  backend: {}",
                        paths::resolve_archive_root(&self.db.config).display(),
                        self.db.config.backend
                    ));
                }
            });
        });

        // ---------- Left sidebar: facets / wiki entries / collections ----------
        egui::SidePanel::left("browse_sidebar")
            .resizable(true)
            .default_width(230.0)
            .show(ctx, |ui| match self.view {
                View::Media => {
                    ui.heading("Browse");
                    if ui.button("Clear filter").clicked() {
                        self.browse = None;
                    }
                    ui.separator();
                    ui.collapsing(format!("Series / Fandom ({})", series.len()), |ui| {
                        for (name, count) in &series {
                            let active = self.browse.as_ref()
                                == Some(&(BrowseKind::Series, name.clone()));
                            if ui
                                .selectable_label(active, format!("{name} ({count})"))
                                .clicked()
                            {
                                self.toggle_browse(BrowseKind::Series, name);
                            }
                        }
                    });
                    ui.collapsing(format!("Artists ({})", artists.len()), |ui| {
                        for (name, count) in &artists {
                            let active =
                                self.browse.as_ref() == Some(&(BrowseKind::Artist, name.clone()));
                            if ui
                                .selectable_label(active, format!("{name} ({count})"))
                                .clicked()
                            {
                                self.toggle_browse(BrowseKind::Artist, name);
                            }
                        }
                    });
                }
                View::Wiki => self.wiki_sidebar(ctx, ui, &wiki_rows),
                View::Collections => self.collections_sidebar(ui, &collections),
            });

        // ---------- Center: scrollable thumbnail grid ----------
        egui::CentralPanel::default().show(ctx, |ui| {
            self.grid_shortcuts(ui, &matches, typing);
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    match self.view {
                        View::Media => {}
                        View::Wiki => {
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
                        }
                        View::Collections => {
                            ui.heading("Collections");
                            let name = self
                                .collection
                                .as_ref()
                                .and_then(|id| self.db.collections.iter().find(|c| &c.id == id))
                                .map(collection_name);
                            match name {
                                Some(name) => ui.label(format!("{name} — {} items", matches.len())),
                                None => ui.weak("Select a collection to filter the grid."),
                            };
                        }
                    }
                    let columns =
                        ((ui.available_width() / (THUMB_SIZE + 16.0)).floor() as usize).clamp(1, 8);
                    egui::Grid::new("thumbnail_grid")
                        .num_columns(columns)
                        .spacing([12.0, 12.0])
                        .show(ui, |ui| {
                            for item in &matches {
                                let id = item.id.clone();
                                let title = if item.title.is_empty() {
                                    item.filename.clone()
                                } else {
                                    item.title.clone()
                                };
                                let artist = item.artist.clone();
                                let selected = self.selected_id.as_deref() == Some(id.as_str());
                                let texture = self.thumbnail(ctx, &id);

                                let clicked = match &texture {
                                    Some(texture) => {
                                        let image = egui::Image::new((
                                            texture.id(),
                                            Vec2::splat(THUMB_SIZE),
                                        ));
                                        ui.add(
                                            egui::ImageButton::new(image)
                                                .selected(selected)
                                                .frame(true),
                                        )
                                        .clicked()
                                    }
                                    None => ui
                                        .add(
                                            egui::Button::new(format!(
                                                "No thumbnail\n{}",
                                                short_id(&id)
                                            ))
                                            .min_size(Vec2::splat(THUMB_SIZE)),
                                        )
                                        .clicked(),
                                };
                                if clicked {
                                    self.select(&id);
                                }
                                ui.label(egui::RichText::new(title).small().strong());
                                ui.label(egui::RichText::new(artist).small().weak());
                                ui.end_row();
                            }
                        });
                    if matches.is_empty() {
                        ui.label("No matching items.");
                    }
                });
        });

        // ---------- Right panel: editable details for the selected item ----------
        egui::SidePanel::right("details_panel")
            .resizable(true)
            .default_width(340.0)
            .show(ctx, |ui| {
                ui.heading("Details");
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let selected_id = self.selected_id.clone();
                    let mut save_clicked = false;
                    let mut reveal_path = None;
                    if let Some(id) = selected_id {
                        if let Some(item) = self.db.items.iter_mut().find(|item| item.id == id) {
                            ui.label(egui::RichText::new(&item.title).heading());
                            ui.separator();
                            text_field(ui, "Title", &mut item.title);
                            text_field(ui, "Artist", &mut item.artist);
                            text_field(ui, "Fandom", &mut item.fandom);
                            ui.horizontal(|ui| {
                                ui.label("Content rating");
                                egui::ComboBox::from_id_salt("content_rating")
                                    .selected_text(item.contentRating.clone())
                                    .show_ui(ui, |ui| {
                                        for option in CONTENT_RATINGS {
                                            ui.selectable_value(
                                                &mut item.contentRating,
                                                option.to_string(),
                                                option,
                                            );
                                        }
                                    });
                            });
                            ui.horizontal(|ui| {
                                ui.label("Star rating");
                                number_field(ui, &mut item.rating);
                            });
                            ui.checkbox(&mut item.favorite, "Favorite");
                            ui.label("Tags (comma separated)");
                            ui.add(
                                egui::TextEdit::multiline(&mut self.tags_edit)
                                    .desired_rows(2)
                                    .desired_width(f32::INFINITY),
                            );
                            tag_chips(ui, &self.tags_edit, &tag_categories);
                            ui.separator();
                            ui.label("Note");
                            ui.add(
                                egui::TextEdit::multiline(&mut item.note)
                                    .desired_rows(3)
                                    .desired_width(f32::INFINITY),
                            );
                            ui.separator();
                            ui.label("Source");
                            text_field(ui, "URL", &mut item.sourceUrl);
                            text_field(ui, "Handle", &mut item.sourceHandle);
                            text_field(ui, "Author", &mut item.sourceAuthor);
                            text_field(ui, "Text", &mut item.sourceText);
                            text_field(ui, "Path", &mut item.sourcePath);
                            ui.separator();
                            ui.weak(format!("ID: {}", item.id));
                            if ui.button("Show in folder").clicked() {
                                reveal_path = Some(item.path.clone());
                            }
                            save_clicked = ui.button("Save").clicked();
                        } else {
                            ui.label("Selected item is no longer in the archive.");
                        }
                    } else {
                        ui.label("Select an item in the grid to view its details.");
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

    /// Wiki view sidebar: entries from `wiki_core::wiki_with_counts` plus the
    /// selected entry's details and cached image.
    fn wiki_sidebar(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, rows: &[WikiRow]) {
        ui.heading(format!("Wiki ({})", rows.len()));
        if ui.button("Clear wiki filter").clicked() {
            self.wiki_entry = None;
            self.related_ids = None;
        }
        ui.separator();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for row in rows {
                    let active = self.wiki_entry.as_deref() == Some(row.id.as_str());
                    let label = egui::RichText::new(format!("{} ({})", row.name, row.total))
                        .color(category_color(&row.kind));
                    if ui.selectable_label(active, label).clicked() {
                        self.toggle_wiki(&row.id);
                    }
                    let aliases = if row.aliases.is_empty() {
                        "no aliases".to_string()
                    } else {
                        row.aliases.join(", ")
                    };
                    ui.weak(format!("{} • {}", row.kind, truncate(&aliases, 80)));
                    if !row.notes.is_empty() {
                        ui.weak(truncate(&row.notes, 100));
                    }
                }
                ui.separator();
                self.wiki_details(ctx, ui);
            });
    }

    fn wiki_details(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let Some(id) = self.wiki_entry.clone() else {
            ui.label("Select an entry for details and its related items.");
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
        ui.label(egui::RichText::new(entry.name.as_str()).heading());
        ui.label(format!("Type: {}   Items: {total}", entry.r#type));
        if !entry.aliases.is_empty() {
            ui.label(format!("Aliases: {}", entry.aliases.join(", ")));
        }
        if !entry.notes.is_empty() {
            ui.label(entry.notes.as_str());
        }
        match self.wiki_image(ctx, &id) {
            Some(texture) => {
                let max = ui.available_width().min(200.0);
                let size = texture.size_vec2();
                let scale = (max / size.x.max(1.0)).min(max / size.y.max(1.0));
                ui.add(egui::Image::new((texture.id(), size * scale)));
            }
            None => {
                ui.weak("No cached wiki image.");
            }
        }
    }

    /// Collections view sidebar: `Collection` has no name field, so the
    /// display name comes from `extra["name"]`. Counts match the backend's
    /// `collection` filter (`item.collectionIds`).
    fn collections_sidebar(&mut self, ui: &mut egui::Ui, rows: &[CollectionRow]) {
        ui.heading(format!("Collections ({})", rows.len()));
        if ui.button("Clear collection filter").clicked() {
            self.collection = None;
        }
        ui.separator();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if rows.is_empty() {
                    ui.label("No collections yet.");
                }
                for row in rows {
                    let active = self.collection.as_deref() == Some(row.id.as_str());
                    if ui
                        .selectable_label(active, format!("{} ({})", row.name, row.total))
                        .clicked()
                    {
                        self.toggle_collection(&row.id);
                    }
                    ui.weak(truncate(&row.id, 24));
                }
            });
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
            .with_inner_size([1400.0, 900.0]),
        ..Default::default()
    };
    eframe::run_native(
        "MOBILIS",
        options,
        Box::new(|_cc| Ok(Box::new(DesktopApp::new()))),
    )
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
                total: map
                    .get("total")
                    .and_then(Value::as_u64)
                    .unwrap_or(0) as usize,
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

struct CollectionRow {
    id: String,
    name: String,
    total: usize,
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
            egui::Frame::none()
                .fill(category_color(category))
                .rounding(4.0)
                .inner_margin(egui::vec2(5.0, 2.0))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(tag)
                            .small()
                            .color(egui::Color32::BLACK),
                    );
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

/// Short id used by the "no thumbnail" placeholder button.
fn short_id(id: &str) -> &str {
    id.get(..8).unwrap_or(id)
}

/// Decode an image file into an egui texture (used for thumbs and wiki images).
fn decode_image(ctx: &egui::Context, path: &Path, label: &str) -> Option<TextureHandle> {
    let bytes = std::fs::read(path).ok()?;
    let decoded = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let size = [decoded.width() as usize, decoded.height() as usize];
    let color = ColorImage::from_rgba_unmultiplied(size, decoded.as_flat_samples().as_slice());
    Some(ctx.load_texture(
        label.to_string(),
        color,
        egui::TextureOptions::LINEAR,
    ))
}

/// Decode `<archive root>/data/thumbs/<id>.jpg` into an egui texture.
fn load_thumbnail(ctx: &egui::Context, id: &str) -> Option<TextureHandle> {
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

/// Label + single-line editor bound to an in-memory string field.
fn text_field(ui: &mut egui::Ui, label: &str, value: &mut String) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(egui::TextEdit::singleline(value).desired_width(f32::INFINITY));
    });
}

/// Editable numeric field: commits only when the text parses.
fn number_field<T: Display + FromStr + Copy>(ui: &mut egui::Ui, value: &mut T) {
    let mut text = value.to_string();
    if ui
        .add(egui::TextEdit::singleline(&mut text).desired_width(70.0))
        .changed()
    {
        if let Ok(parsed) = text.parse::<T>() {
            *value = parsed;
        }
    }
}

/// Keep long wiki notes/alias lists from stretching the sidebar.
fn truncate(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}
