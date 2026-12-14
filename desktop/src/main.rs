//! Art Archive — native desktop viewer/editor (eframe + egui).
//!
//! Layout: top search bar, left browse sidebar, center thumbnail grid,
//! right details editor. All data comes from the archive root's JSON files.

use art_archive_desktop::model;

use eframe::egui;
use egui::{ColorImage, TextureHandle, Vec2};
use model::{
    archive_root, distinct_values, filter_items, load_archive, load_config, save_archive,
    thumb_path, ArchiveData, Config, SortMode,
};
use std::collections::{HashMap, HashSet};
use std::fmt::Display;
use std::path::PathBuf;
use std::str::FromStr;

/// Size of each thumbnail cell in the grid.
const THUMB_SIZE: f32 = 144.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum BrowseKind {
    Series,
    Artist,
}

impl BrowseKind {
    /// Query operator used when this sidebar entry is active.
    fn op(self) -> &'static str {
        match self {
            BrowseKind::Series => "series",
            BrowseKind::Artist => "artist",
        }
    }
}

struct ArtArchiveApp {
    root: PathBuf,
    config: Config,
    data: ArchiveData,
    query: String,
    sort: SortMode,
    /// Selected item is tracked by id (indices can change after sorting).
    selected_id: Option<String>,
    /// Optional filter coming from a sidebar click.
    browse: Option<(BrowseKind, String)>,
    /// Editable copy of the selected item's tags (comma separated).
    tags_edit: String,
    /// Lazily loaded textures; `None` means "tried and failed / missing".
    textures: HashMap<String, Option<TextureHandle>>,
    error: Option<String>,
    status: Option<String>,
}

impl ArtArchiveApp {
    fn new() -> Self {
        let root = archive_root();
        let mut error = None;
        let config = match load_config(&root) {
            Ok(config) => config,
            Err(err) => {
                error = Some(err);
                Config::default()
            }
        };
        let data = match load_archive(&root) {
            Ok(data) => data,
            Err(err) => {
                error = Some(err);
                ArchiveData::default()
            }
        };
        Self {
            root,
            config,
            data,
            query: String::new(),
            sort: SortMode::Newest,
            selected_id: None,
            browse: None,
            tags_edit: String::new(),
            textures: HashMap::new(),
            error,
            status: None,
        }
    }

    /// Reload config and archive from disk, keeping the search state.
    fn rescan(&mut self) {
        match load_config(&self.root) {
            Ok(config) => self.config = config,
            Err(err) => self.error = Some(err),
        }
        match load_archive(&self.root) {
            Ok(data) => {
                self.data = data;
                self.error = None;
                let live: HashSet<&str> = self.data.items.iter().map(|i| i.id.as_str()).collect();
                self.textures.retain(|id, _| live.contains(id.as_str()));
                if self
                    .selected_id
                    .as_ref()
                    .is_some_and(|id| !live.contains(id.as_str()))
                {
                    self.selected_id = None;
                    self.tags_edit.clear();
                }
                self.status = Some(format!("Rescanned: {} items", self.data.items.len()));
            }
            Err(err) => self.error = Some(err),
        }
    }

    /// Query including the active sidebar filter, e.g.
    /// `artist:foo series:"Fate/Grand Order"`.
    fn effective_query(&self) -> String {
        match &self.browse {
            Some((kind, value)) => format!(
                "{} {}:\"{}\"",
                self.query,
                kind.op(),
                value.replace('"', "")
            ),
            None => self.query.clone(),
        }
    }

    fn select(&mut self, id: &str) {
        if self.selected_id.as_deref() != Some(id) {
            self.selected_id = Some(id.to_string());
            self.tags_edit = self
                .data
                .items
                .iter()
                .find(|item| item.id == id)
                .map(|item| item.tags.join(", "))
                .unwrap_or_default();
        }
    }

    /// Load a thumbnail once per id and cache the resulting texture.
    fn thumbnail(&mut self, ctx: &egui::Context, id: &str) -> Option<TextureHandle> {
        if let Some(cached) = self.textures.get(id) {
            return cached.clone();
        }
        let loaded = load_thumbnail(&self.root, id, ctx);
        self.textures.insert(id.to_string(), loaded.clone());
        loaded
    }

    fn save(&mut self) {
        // Apply the comma-separated tag editor to the live item before saving.
        if let Some(id) = self.selected_id.clone() {
            if let Some(item) = self.data.items.iter_mut().find(|item| item.id == id) {
                item.tags = self
                    .tags_edit
                    .split(',')
                    .map(str::trim)
                    .filter(|tag| !tag.is_empty())
                    .map(str::to_string)
                    .collect();
            }
        }
        match save_archive(&self.root, &self.data) {
            Ok(()) => {
                self.error = None;
                self.status = Some(format!("Saved {}", self.root.join("data/archive.json").display()));
            }
            Err(err) => self.error = Some(err),
        }
    }

    fn ui(&mut self, ctx: &egui::Context) {
        let matches = filter_items(&self.data.items, &self.effective_query(), self.sort);
        let total = self.data.items.len();

        // ---------- Top bar ----------
        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Art Archive");
                ui.separator();
                ui.label("Search");
                ui.add(
                    egui::TextEdit::singleline(&mut self.query)
                        .desired_width(340.0)
                        .hint_text("artist:name tag:foo -fav:no"),
                );
                ui.label(format!("{} / {} items", matches.len(), total));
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
                if let Some(error) = &self.error {
                    ui.colored_label(egui::Color32::RED, error);
                } else if let Some(status) = &self.status {
                    ui.colored_label(egui::Color32::GREEN, status);
                } else {
                    ui.weak(format!(
                        "Archive root: {}  •  default artist: {}  •  default rating: {}",
                        self.root.display(),
                        self.config.default_artist,
                        self.config.default_content_rating
                    ));
                }
            });
        });

        // ---------- Left sidebar: browse by series / artist ----------
        let series = distinct_values(&self.data.items, |item| item.fandom.as_str());
        let artists = distinct_values(&self.data.items, |item| item.artist.as_str());
        egui::SidePanel::left("browse_sidebar")
            .resizable(true)
            .default_width(220.0)
            .show(ctx, |ui| {
                ui.heading("Browse");
                if ui.button("Clear filter").clicked() {
                    self.browse = None;
                }
                ui.separator();
                ui.collapsing(format!("Series ({})", series.len()), |ui| {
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
                        let active = self.browse.as_ref()
                            == Some(&(BrowseKind::Artist, name.clone()));
                        if ui
                            .selectable_label(active, format!("{name} ({count})"))
                            .clicked()
                        {
                            self.toggle_browse(BrowseKind::Artist, name);
                        }
                    }
                });
            });

        // ---------- Center: scrollable thumbnail grid ----------
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let columns = ((ui.available_width() / (THUMB_SIZE + 16.0)).floor() as usize)
                        .clamp(1, 8);
                    egui::Grid::new("thumbnail_grid")
                        .num_columns(columns)
                        .spacing([12.0, 12.0])
                        .show(ui, |ui| {
                            for &index in &matches {
                                let item = &self.data.items[index];
                                let id = item.id.clone();
                                let title = item.title.clone();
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
                                            egui::Button::new(format!("No thumbnail\n{}", short_id(&id)))
                                                .min_size(Vec2::splat(THUMB_SIZE)),
                                        )
                                        .clicked(),
                                };
                                if clicked {
                                    self.select(&id);
                                }
                                ui.label(
                                    egui::RichText::new(if title.is_empty() { &id } else { &title })
                                        .small()
                                        .strong(),
                                );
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
            .default_width(330.0)
            .show(ctx, |ui| {
                ui.heading("Details");
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let selected_id = self.selected_id.clone();
                    let mut save_clicked = false;
                    if let Some(id) = selected_id {
                        if let Some(item) = self.data.items.iter_mut().find(|item| item.id == id) {
                            ui.label(egui::RichText::new(&item.title).heading());
                            ui.separator();
                            text_field(ui, "Title", &mut item.title);
                            text_field(ui, "Artist", &mut item.artist);
                            text_field(ui, "Fandom", &mut item.fandom);
                            text_field(ui, "Content rating", &mut item.content_rating);
                            ui.horizontal(|ui| {
                                ui.label("Rating");
                                number_field(ui, &mut item.rating);
                            });
                            ui.checkbox(&mut item.favorite, "Favorite");
                            ui.label("Tags (comma separated)");
                            ui.add(
                                egui::TextEdit::multiline(&mut self.tags_edit)
                                    .desired_rows(2)
                                    .desired_width(f32::INFINITY),
                            );
                            ui.separator();
                            text_field(ui, "Date", &mut item.date);
                            text_field(ui, "Added at", &mut item.added_at);
                            ui.horizontal(|ui| {
                                ui.label("Width");
                                number_field(ui, &mut item.width);
                                ui.label("Height");
                                number_field(ui, &mut item.height);
                            });
                            ui.horizontal(|ui| {
                                ui.label("Size (bytes)");
                                number_field(ui, &mut item.size);
                            });
                            text_field(ui, "Kind", &mut item.kind);
                            text_field(ui, "MIME", &mut item.mime);
                            text_field(ui, "Filename", &mut item.filename);
                            text_field(ui, "Path", &mut item.path);
                            ui.separator();
                            ui.label("Note");
                            ui.add(
                                egui::TextEdit::multiline(&mut item.note)
                                    .desired_rows(3)
                                    .desired_width(f32::INFINITY),
                            );
                            ui.separator();
                            text_field(ui, "Source URL", &mut item.source_url);
                            text_field(ui, "Source handle", &mut item.source_handle);
                            text_field(ui, "Source author", &mut item.source_author);
                            text_field(ui, "Source text", &mut item.source_text);
                            text_field(ui, "Source path", &mut item.source_path);
                            ui.separator();
                            ui.weak(format!("ID: {}", item.id));
                            save_clicked = ui.button("Save").clicked();
                        } else {
                            ui.label("Selected item is no longer in the archive.");
                        }
                    } else {
                        ui.label("Select an item in the grid to view its details.");
                    }
                    // The mutable borrow of `self.data` ends above, so saving here is safe.
                    if save_clicked {
                        self.save();
                    }
                });
            });
    }

    fn toggle_browse(&mut self, kind: BrowseKind, name: &str) {
        let same = self.browse.as_ref() == Some(&(kind, name.to_string()));
        self.browse = if same {
            None
        } else {
            Some((kind, name.to_string()))
        };
    }
}

impl eframe::App for ArtArchiveApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.ui(ctx);
    }
}

/// Shortened id for the "no thumbnail" placeholder button.
fn short_id(id: &str) -> &str {
    id.get(..8).unwrap_or(id)
}

/// Decode `<root>/data/thumbs/<id>.jpg` into an egui texture (called once/id).
fn load_thumbnail(root: &std::path::Path, id: &str, ctx: &egui::Context) -> Option<TextureHandle> {
    let path = thumb_path(root, id);
    let bytes = std::fs::read(&path).ok()?;
    let decoded = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let size = [decoded.width() as usize, decoded.height() as usize];
    let color = ColorImage::from_rgba_unmultiplied(size, decoded.as_flat_samples().as_slice());
    Some(ctx.load_texture(
        format!("thumb/{id}"),
        color,
        egui::TextureOptions::LINEAR,
    ))
}

/// Label + single-line text editor bound to an in-memory string field.
fn text_field(ui: &mut egui::Ui, label: &str, value: &mut String) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(egui::TextEdit::singleline(value).desired_width(f32::INFINITY));
    });
}

/// Editable text field for a number: only commits when the text parses.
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

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Art Archive")
            .with_inner_size([1400.0, 900.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Art Archive",
        options,
        Box::new(|_cc| Ok(Box::new(ArtArchiveApp::new()))),
    )
}
