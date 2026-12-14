//! Native desktop GUI for MOBILIS (egui / eframe).
//!
//! This module is launched from `main()`. It is deliberately a thin view over
//! the *real* backend modules: the archive is loaded with `store::load_state()`,
//! filtering/sorting goes through `search::filter_items` with a `query::Query`,
//! item records are the actual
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
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

use eframe::egui;
use egui::{pos2, vec2, Color32, Rect, RichText, Vec2};
use serde_json::Value;

use crate::desktop_bulk::{apply_bulk, parse_tag_list, BulkAction};
use crate::desktop_import::{import_files, scan_folder, ImportMeta, ImportOutcome, SourceInfo};
use crate::desktop_settings::{self, SettingsDraft};
use crate::models::{Collection, Config, Item, CONTENT_RATINGS};
use crate::query::Query;
use crate::search::{category_context, filter_items, tag_category};
use crate::state::Db;
use crate::{jsutil, media, paths, store, wiki_core};

/// Gap between rows of grid cards (the horizontal gap comes from item spacing).
const CARD_GAP: f32 = 16.0;
/// Id of the search box, used to focus it from the keyboard shortcuts.
const SEARCH_FIELD: &str = "desktop_search_field";
/// Resting width of the right-hand details panel. Its actual width is animated.
const DETAILS_WIDTH: f32 = 340.0;

/* ------------------------------------------------------------------ */
/* Palette — MOBILIS brand palettes                                   */
/* ------------------------------------------------------------------ */

/// Every theme-dependent colour the desktop UI draws.
///
/// `abyss()` reproduces the shipped "Abyss & bioluminescence" palette exactly
/// (same hex values as before, so the default theme stays pixel-identical).
/// `pearl()` implements the contrast-checked "pearl-light" tokens from
/// `assets/branding/palette.json`.
///
/// The four tag-category hues are deliberately identical in both palettes:
/// they are semantic and locked by the brand docs, not decorative colours.
struct Palette {
    /// True for Abyss, false for Pearl; selects egui's dark/light base visuals.
    dark: bool,
    bg: Color32,
    sidebar_bg: Color32,
    panel: Color32,
    panel_2: Color32,
    border: Color32,
    text: Color32,
    muted: Color32,
    muted_2: Color32,
    accent: Color32,
    accent_text: Color32,
    accent_2: Color32,
    gold: Color32,
    danger: Color32,
    green: Color32,
    /// Scroll-bar handle / faint foreground tint (no brand token; tuned per theme).
    scroll_handle: Color32,
    /// "General tags" facet dot (not a locked tag-category hue).
    general_facet: Color32,
    /// Badge background behind the rating label on a tile.
    pill_bg: Color32,
    /// Scrim behind the favourite heart on a tile.
    heart_bg: Color32,
    cat_artist: Color32,
    cat_copyright: Color32,
    cat_character: Color32,
    cat_general: Color32,
}

impl Palette {
    /// The shipped dark theme. Keep these values byte-for-byte unchanged.
    fn abyss() -> Self {
        Self {
            dark: true,
            bg: Color32::from_rgb(0x07, 0x10, 0x16),
            sidebar_bg: Color32::from_rgb(0x0a, 0x16, 0x1d),
            panel: Color32::from_rgb(0x0f, 0x1e, 0x26),
            panel_2: Color32::from_rgb(0x15, 0x27, 0x31),
            border: Color32::from_rgb(0x1f, 0x35, 0x40),
            text: Color32::from_rgb(0xe6, 0xee, 0xf2),
            muted: Color32::from_rgb(0x8f, 0xa4, 0xb0),
            muted_2: Color32::from_rgb(0x5f, 0x76, 0x84),
            accent: Color32::from_rgb(0x35, 0xd0, 0xc0),
            accent_text: Color32::from_rgb(0x9f, 0xf0, 0xe4),
            accent_2: Color32::from_rgb(0x7f, 0xe0, 0xc3),
            gold: Color32::from_rgb(0xff, 0xc8, 0x57),
            danger: Color32::from_rgb(0xff, 0x5c, 0x7a),
            green: Color32::from_rgb(0x4e, 0xcb, 0x8f),
            scroll_handle: Color32::from_rgb(0x2f, 0x6b, 0x70),
            general_facet: Color32::from_rgb(0x5a, 0xa9, 0xff),
            pill_bg: Color32::from_black_alpha(170),
            heart_bg: Color32::from_black_alpha(150),
            cat_artist: Color32::from_rgb(0xf4, 0x8f, 0xb1),
            cat_copyright: Color32::from_rgb(0xba, 0x9c, 0xe8),
            cat_character: Color32::from_rgb(0x8b, 0xd0, 0x8d),
            cat_general: Color32::from_rgb(0x7f, 0xb8, 0xef),
        }
    }

    /// The proposed light theme. The secondary teal is chosen as `accent-ink`
    /// (`#0a5c55`): a second, darker teal from the same palette that stays
    /// legible as text/tint on white surfaces. The tag hues stay locked to the
    /// Abyss values (see `cat_*`).
    fn pearl() -> Self {
        Self {
            dark: false,
            bg: Color32::from_rgb(0xf4, 0xf7, 0xf6),
            sidebar_bg: Color32::from_rgb(0xe9, 0xf0, 0xee),
            panel: Color32::from_rgb(0xff, 0xff, 0xff),
            panel_2: Color32::from_rgb(0xe2, 0xec, 0xea),
            border: Color32::from_rgb(0xc9, 0xd8, 0xd4),
            text: Color32::from_rgb(0x0a, 0x16, 0x1d),
            muted: Color32::from_rgb(0x3f, 0x56, 0x5f),
            muted_2: Color32::from_rgb(0x5f, 0x76, 0x80),
            // `accent-fill` equals `accent` in pearl-light.
            accent: Color32::from_rgb(0x0d, 0x7f, 0x76),
            // `accent-ink` — dark teal text for light/tinted surfaces.
            accent_text: Color32::from_rgb(0x0a, 0x5c, 0x55),
            // Second teal: the same `accent-ink` tone (documented above).
            accent_2: Color32::from_rgb(0x0a, 0x5c, 0x55),
            gold: Color32::from_rgb(0x8a, 0x5a, 0x00),
            danger: Color32::from_rgb(0xb6, 0x26, 0x47),
            green: Color32::from_rgb(0x18, 0x79, 0x53),
            scroll_handle: Color32::from_rgb(0x7a, 0xa6, 0x9f),
            general_facet: Color32::from_rgb(0x2c, 0x69, 0xa8),
            // Light scrims keep the dark rating/heart ink readable on tiles.
            pill_bg: Color32::from_white_alpha(225),
            heart_bg: Color32::from_white_alpha(215),
            cat_artist: Color32::from_rgb(0xf4, 0x8f, 0xb1),
            cat_copyright: Color32::from_rgb(0xba, 0x9c, 0xe8),
            cat_character: Color32::from_rgb(0x8b, 0xd0, 0x8d),
            cat_general: Color32::from_rgb(0x7f, 0xb8, 0xef),
        }
    }

    /// Brand `accent` with an alpha, for the translucent teal fills.
    fn accent_alpha(&self, alpha: u8) -> Color32 {
        Color32::from_rgba_unmultiplied(self.accent.r(), self.accent.g(), self.accent.b(), alpha)
    }

    /// Translucent secondary teal (the active filter-row fill).
    fn accent_2_alpha(&self, alpha: u8) -> Color32 {
        Color32::from_rgba_unmultiplied(
            self.accent_2.r(),
            self.accent_2.g(),
            self.accent_2.b(),
            alpha,
        )
    }
}

/* The active theme is process-wide: it is chosen from config.json before the
 * first frame and can be changed live from Settings. AtomicU8 keeps the
 * accessor lock-free; `u8::MAX` means "not loaded from disk yet". */

#[derive(Clone, Copy, PartialEq, Eq)]
enum Theme {
    Dark,
    Light,
}

impl Theme {
    const UNSET: u8 = u8::MAX;
    const DARK_ID: u8 = 0;
    const LIGHT_ID: u8 = 1;

    fn id(self) -> u8 {
        match self {
            Theme::Dark => Self::DARK_ID,
            Theme::Light => Self::LIGHT_ID,
        }
    }

    fn from_id(id: u8) -> Self {
        if id == Self::LIGHT_ID {
            Theme::Light
        } else {
            Theme::Dark
        }
    }

    /// `config.extra["theme"]`: only `"light"` selects Pearl; anything else
    /// (absent, `"dark"`, or a legacy typo) keeps the shipped dark default.
    fn from_config(config: &Config) -> Self {
        match config.extra.get("theme").and_then(Value::as_str) {
            Some("light") => Theme::Light,
            _ => Theme::Dark,
        }
    }
}

static THEME_ID: AtomicU8 = AtomicU8::new(Theme::UNSET);

struct Palettes {
    abyss: Palette,
    pearl: Palette,
}

static PALETTES: OnceLock<Palettes> = OnceLock::new();

fn palettes() -> &'static Palettes {
    PALETTES.get_or_init(|| Palettes {
        abyss: Palette::abyss(),
        pearl: Palette::pearl(),
    })
}

/// Read config.json directly so the palette is correct even before
/// `DesktopApp::new` has loaded the archive. Uses the same flattened extra map
/// the Settings window persists, and falls back to dark when unreadable.
fn theme() -> Theme {
    let id = THEME_ID.load(Ordering::Relaxed);
    if id != Theme::UNSET {
        return Theme::from_id(id);
    }
    let from_disk = std::fs::read_to_string(paths::config_file())
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        .map(|value| Theme::from_config(&crate::models::config_from_raw(&value)))
        .unwrap_or(Theme::Dark);
    let _ = THEME_ID.compare_exchange(
        Theme::UNSET,
        from_disk.id(),
        Ordering::Relaxed,
        Ordering::Relaxed,
    );
    Theme::from_id(THEME_ID.load(Ordering::Relaxed))
}

fn set_theme(new_theme: Theme) {
    THEME_ID.store(new_theme.id(), Ordering::Relaxed);
}

/// The palette for the current theme. Every UI draw calls this, so switching
/// the atomic in Settings recolours the whole app on the very next frame.
fn palette() -> &'static Palette {
    let set = palettes();
    if theme() == Theme::Light {
        &set.pearl
    } else {
        &set.abyss
    }
}

fn accent_bg(alpha: u8) -> Color32 {
    palette().accent_alpha(alpha)
}

fn rating_color(rating: &str) -> Color32 {
    let p = palette();
    match rating {
        "safe" => p.green,
        "suggestive" => p.gold,
        "explicit" => p.danger,
        _ => p.muted,
    }
}

/// "1 file" / "3 files".
fn count_label(n: usize, singular: &str) -> String {
    if n == 1 {
        format!("1 {singular}")
    } else {
        format!("{n} {singular}s")
    }
}

/* ------------------------------------------------------------------ */
/* Theme                                                               */
/* ------------------------------------------------------------------ */

/// Brand UI faces, embedded so the binary needs no runtime font downloads.
const INTER_REGULAR: &[u8] = include_bytes!("../assets/branding/fonts/Inter-Regular.ttf");
const INTER_MEDIUM: &[u8] = include_bytes!("../assets/branding/fonts/Inter-Medium.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/branding/fonts/Inter-SemiBold.ttf");
const INTER_BOLD: &[u8] = include_bytes!("../assets/branding/fonts/Inter-Bold.ttf");
/// Display faces, used only for the top-bar wordmark.
const FRAUNCES_REGULAR: &[u8] = include_bytes!("../assets/branding/fonts/Fraunces-Regular.ttf");
const FRAUNCES_SEMIBOLD: &[u8] = include_bytes!("../assets/branding/fonts/Fraunces-SemiBold.ttf");

/// Font for the top-bar title / main heading (the only user of the display
/// family); body text keeps the Proportional/Inter family.
fn display_font_id(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("display".into()))
}

/// Browser-matching dark theme: palette, rounding, compact spacing, and the
/// embedded Inter UI font (with system Segoe UI / CJK fallbacks on Windows).
fn install_theme(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    #[cfg(target_os = "windows")]
    {
        // The browser uses the system UI font; use the same one when present.
        // This runs before the Inter faces are prepended, so Segoe UI remains
        // a fallback rather than taking priority over the brand UI font.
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
        // Japanese, Microsoft YaHei covers simplified Chinese. These stay at
        // the end of the fallback list, after Inter and the egui defaults.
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

    // Inter is the UI family. A family is a per-glyph fallback list, so the
    // system fonts above and egui's defaults below stay reachable: anything
    // Inter lacks (notably CJK) keeps resolving as before.
    for (name, bytes) in [
        ("inter-regular", INTER_REGULAR),
        ("inter-medium", INTER_MEDIUM),
        ("inter-semibold", INTER_SEMIBOLD),
        ("inter-bold", INTER_BOLD),
    ] {
        fonts
            .font_data
            .insert(name.to_owned(), egui::FontData::from_static(bytes));
    }
    let proportional = fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default();
    // Insert in reverse so the final order is regular, medium, semibold, bold,
    // then the existing Segoe UI, egui defaults and CJK fallback faces.
    for name in ["inter-bold", "inter-semibold", "inter-medium", "inter-regular"] {
        proportional.insert(0, name.to_owned());
    }

    // Fraunces is registered as a named display family, used only by the
    // top-bar wordmark. SemiBold is the wordmark face; Regular is its fallback.
    for (name, bytes) in [
        ("display-regular", FRAUNCES_REGULAR),
        ("display-semibold", FRAUNCES_SEMIBOLD),
    ] {
        fonts
            .font_data
            .insert(name.to_owned(), egui::FontData::from_static(bytes));
    }
    fonts.families.insert(
        egui::FontFamily::Name("display".into()),
        vec!["display-semibold".to_owned(), "display-regular".to_owned()],
    );

    ctx.set_fonts(fonts);

    // Fonts and spacing are installed once; colours come from the active
    // palette and can be refreshed by Settings without rebuilding fonts.
    let mut style = (*ctx.style()).clone();
    // A little more air between controls; the window should feel de-crowded.
    style.spacing.item_spacing = vec2(10.0, 9.0);
    style.spacing.button_padding = vec2(12.0, 7.0);
    style.spacing.interact_size.y = 28.0;
    // Subtle, thin teal bars that grow on hover instead of hard gray gutters.
    let mut scroll = egui::style::ScrollStyle::thin();
    scroll.floating = true;
    scroll.bar_width = 9.0;
    scroll.floating_allocated_width = 4.0;
    scroll.foreground_color = true;
    scroll.dormant_handle_opacity = 0.30;
    scroll.active_handle_opacity = 0.55;
    scroll.interact_handle_opacity = 0.95;
    scroll.dormant_background_opacity = 0.0;
    scroll.active_background_opacity = 0.10;
    scroll.interact_background_opacity = 0.20;
    style.spacing.scroll = scroll;
    style.text_styles.insert(
        egui::TextStyle::Heading,
        egui::FontId::new(21.0, egui::FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Body,
        egui::FontId::new(14.0, egui::FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Button,
        egui::FontId::new(13.0, egui::FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Small,
        egui::FontId::new(11.5, egui::FontFamily::Proportional),
    );
    ctx.set_style(style);
    apply_visuals(ctx);
}

/// Apply the active palette to egui's base visuals. Called at startup from
/// `install_theme` and again from Settings when the theme changes, so the
/// switch is live — no restart required. Fonts and spacing are left alone.
fn apply_visuals(ctx: &egui::Context) {
    let p = palette();
    let mut visuals = if p.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.override_text_color = Some(p.text);
    visuals.panel_fill = p.bg;
    visuals.window_fill = p.panel;
    visuals.extreme_bg_color = p.bg;
    visuals.faint_bg_color = p.panel_2;
    visuals.hyperlink_color = p.accent;
    visuals.selection.bg_fill = p.accent_alpha(90);
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, p.accent);
    visuals.widgets.noninteractive.bg_fill = p.panel;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, p.border);
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
    visuals.widgets.inactive.bg_fill = p.panel;
    visuals.widgets.inactive.weak_bg_fill = p.panel;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, p.border);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, p.muted);
    // Scrollbar handles borrow the inactive foreground stroke when
    // `foreground_color` is set. `override_text_color` above keeps label text
    // unaffected, so this only tints the bars (and faint widget strokes).
    visuals.widgets.inactive.fg_stroke.color = p.scroll_handle;
    visuals.widgets.hovered.bg_fill = p.panel_2;
    visuals.widgets.hovered.weak_bg_fill = p.panel_2;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, p.accent);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, p.accent_text);
    visuals.widgets.active.bg_fill = p.accent_alpha(120);
    visuals.widgets.active.weak_bg_fill = p.accent_alpha(120);
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, p.accent);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, p.accent_text);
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
}

/// Point the process-wide palette at the persisted theme and repaint. Used by
/// Settings after a save (and after a backup restore, whose snapshot may carry
/// a config section), making the switch live without a restart.
fn sync_theme_from_config(ctx: &egui::Context, config: &Config) {
    set_theme(Theme::from_config(config));
    apply_visuals(ctx);
    ctx.request_repaint();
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

/// State of the native "Add media" window.
struct ImportDialogState {
    folder: String,
    recursive: bool,
    files: Vec<PathBuf>,
    fandom: String,
    artist: String,
    tags: String,
    content_rating: String,
    note: String,
}

impl ImportDialogState {
    fn new(default_rating: &str) -> Self {
        Self {
            folder: String::new(),
            recursive: true,
            files: Vec::new(),
            fandom: String::new(),
            artist: String::new(),
            tags: String::new(),
            content_rating: default_rating.to_string(),
            note: String::new(),
        }
    }
}

/// Messages from background network jobs back to the UI thread.
enum JobResult {
    LinkResolved(Result<crate::remote::LinkInfo, String>),
    LinkImage {
        url: String,
        result: Result<(Vec<u8>, String), String>,
    },
    Phash {
        id: String,
        phash: Option<String>,
    },
    UrlDownloaded {
        work_dir: PathBuf,
        code: Option<i32>,
        tail: String,
    },
    Sauce {
        id: String,
        result: Result<Value, String>,
    },
}

/// State of the native Link import window.
struct LinkDialogState {
    url: String,
    loading: bool,
    info: Option<crate::remote::LinkInfo>,
    selected: HashSet<String>,
    /// url -> (downloaded bytes, suggested filename)
    downloaded: HashMap<String, (Vec<u8>, String)>,
    pending: usize,
    importing: bool,
    errors: Vec<String>,
    fandom: String,
    artist: String,
    tags: String,
    content_rating: String,
    note: String,
}

impl LinkDialogState {
    fn new(default_rating: &str) -> Self {
        Self {
            url: String::new(),
            loading: false,
            info: None,
            selected: HashSet::new(),
            downloaded: HashMap::new(),
            pending: 0,
            importing: false,
            errors: Vec::new(),
            fandom: String::new(),
            artist: String::new(),
            tags: String::new(),
            content_rating: default_rating.to_string(),
            note: String::new(),
        }
    }
}

/// State of the native URL download window (`gallery-dl` / `yt-dlp`).
struct UrlDialogState {
    url: String,
    /// "auto", "gallery-dl" or "yt-dlp".
    tool: String,
    /// Tools found on PATH when the window was opened.
    tools: Vec<String>,
    running: bool,
    fandom: String,
    artist: String,
    tags: String,
    content_rating: String,
    note: String,
}

impl UrlDialogState {
    fn new(default_rating: &str, tools: Vec<String>) -> Self {
        Self {
            url: String::new(),
            tool: "auto".to_string(),
            tools,
            running: false,
            fandom: String::new(),
            artist: String::new(),
            tags: String::new(),
            content_rating: default_rating.to_string(),
            note: String::new(),
        }
    }

    /// The tool that will actually run: the explicit choice, or the first
    /// detected one.
    fn effective_tool(&self) -> Option<String> {
        if self.tool == "auto" {
            self.tools.first().cloned()
        } else {
            Some(self.tool.clone())
        }
    }
}

/* ------------------------------------------------------------------ */
/* App                                                                 */
/* ------------------------------------------------------------------ */

struct DesktopApp {
    /// The archive records loaded from the on-disk store.
    db: Db,
    view: View,
    /// Free-text search, passed to the backend as the `q` query parameter.
    query: String,
    sort: SortMode,
    layout: LayoutMode,
    /// Instagram-style grid density (3–5 columns).
    grid_columns: usize,
    /// Grid tiles are square and text-free until this is enabled.
    show_grid_details: bool,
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
    /// Editable copy of the selected item's tags (comma separated).
    tags_edit: String,
    /// Lazily decoded thumbnails; `None` means "missing or undecodable".
    textures: HashMap<String, Option<egui::TextureHandle>>,
    /// Lazily decoded cached wiki images, keyed by wiki entry id.
    wiki_textures: HashMap<String, Option<egui::TextureHandle>>,
    /// Single-entry cache for the selected item's full-size preview.
    preview: Option<(String, Option<egui::TextureHandle>)>,
    /// Add-media dialog state; `Some` while the window is open.
    import_dialog: Option<ImportDialogState>,
    /// Link-import window state.
    link_dialog: Option<LinkDialogState>,
    /// URL download window state.
    url_dialog: Option<UrlDialogState>,
    /// Tokio handle for network jobs; `None` outside an async runtime.
    runtime: Option<tokio::runtime::Handle>,
    jobs_tx: std::sync::mpsc::Sender<JobResult>,
    jobs_rx: std::sync::mpsc::Receiver<JobResult>,
    /// Fingerprint jobs still running in the background thread.
    phash_pending: usize,
    /// SauceNAO state: a lookup is in flight, and the last results.
    sauce_loading: bool,
    sauce_results: Option<(String, Value)>,
    /// Pending reverse-search awaiting the privacy confirmation:
    /// (item id, stored path, filename, mime).
    sauce_confirm: Option<(String, String, String, String)>,
    /// Bulk selection mode and its controls.
    select_mode: bool,
    selected_ids: HashSet<String>,
    bulk_tags: String,
    bulk_content: String,
    bulk_collection: Option<String>,
    bulk_confirm_delete: bool,
    /// Collection editor state.
    new_collection_name: String,
    collection_rename: String,
    /// Wiki editor state: the entry id plus the draft being edited.
    wiki_draft: Option<(String, crate::desktop_curation::WikiDraft)>,
    new_wiki_name: String,
    new_wiki_kind: String,
    /// Target tag name for the wiki "merge into" action.
    wiki_merge_target: String,
    /// Files window (reorganize / bulk rename).
    show_files: bool,
    reorganize_confirm: bool,
    rename_template: String,
    rename_rows: Vec<crate::desktop_files::RenameRow>,
    /// Destination path used by the backup / export / import actions.
    backup_path: String,
    /// Backup name awaiting a second click before restoring.
    restore_confirm: Option<String>,
    facets: Facets,
    /// Cached result of the last `filter_items` run.
    matches: Vec<Item>,
    /// Fingerprint of every input that feeds `matches`.
    match_key: String,
    /// Bumped whenever the archive changes; invalidates facets + matches.
    db_revision: u64,
    facets_revision: u64,
    show_settings: bool,
    settings_draft: Option<SettingsDraft>,
    /// User preference: never show the right-hand details panel.
    hide_details_panel: bool,
    show_duplicates: bool,
    duplicate_groups: Vec<DupGroup>,
    error: Option<String>,
    status: Option<String>,
}

impl DesktopApp {
    fn new(runtime: Option<tokio::runtime::Handle>) -> Self {
        let (db, error) = match store::load_state() {
            Ok(db) => (db, None),
            Err(err) => (
                Db::default(),
                Some(format!("Could not load the archive: {err}")),
            ),
        };
        // The item count already lives next to the page title. Starting with an
        // empty status line removes the old duplicated "Archive ready · N items".
        let status: Option<String> = None;
        let hide_details_panel = matches!(
            db.config.extra.get("hideDetailsPanel"),
            Some(Value::Bool(true))
        );
        let (jobs_tx, jobs_rx) = std::sync::mpsc::channel();
        let mut app = Self {
            db,
            view: View::Media,
            query: String::new(),
            sort: SortMode::Newest,
            layout: LayoutMode::Grid,
            grid_columns: 5,
            show_grid_details: false,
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
            tags_edit: String::new(),
            textures: HashMap::new(),
            wiki_textures: HashMap::new(),
            preview: None,
            import_dialog: None,
            link_dialog: None,
            url_dialog: None,
            runtime,
            jobs_tx,
            jobs_rx,
            phash_pending: 0,
            sauce_loading: false,
            sauce_results: None,
            sauce_confirm: None,
            select_mode: false,
            selected_ids: HashSet::new(),
            bulk_tags: String::new(),
            bulk_content: String::new(),
            bulk_collection: None,
            bulk_confirm_delete: false,
            new_collection_name: String::new(),
            collection_rename: String::new(),
            wiki_draft: None,
            new_wiki_name: String::new(),
            new_wiki_kind: "general".to_string(),
            wiki_merge_target: String::new(),
            show_files: false,
            reorganize_confirm: false,
            rename_template: String::new(),
            rename_rows: Vec::new(),
            backup_path: String::new(),
            restore_confirm: None,
            facets: Facets::default(),
            matches: Vec::new(),
            match_key: String::new(),
            db_revision: 1,
            facets_revision: 0,
            show_settings: false,
            settings_draft: None,
            hide_details_panel,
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

    /// Files dropped from Explorer become import candidates; dropping a folder
    /// scans it recursively. Opens the Add media window when needed.
    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .filter_map(|file| file.path.clone())
                .collect()
        });
        if dropped.is_empty() {
            return;
        }
        let default_rating = self.db.config.defaultContentRating.clone();
        let dialog = self
            .import_dialog
            .get_or_insert_with(|| ImportDialogState::new(&default_rating));
        for path in dropped {
            if path.is_dir() {
                dialog.files.extend(scan_folder(&path, true));
            } else {
                dialog.files.push(path);
            }
        }
        dialog.files.sort();
        dialog.files.dedup();
        let count = dialog.files.len();
        self.status = Some(format!("{} ready to import", count_label(count, "file")));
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
                self.status = Some(format!("Last scan · {}", clock_label()));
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
            Err(err) => self.error = Some(format!("Could not rescan the archive: {err}")),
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
        self.collection_rename = self
            .collection
            .as_ref()
            .and_then(|id| self.db.collections.iter().find(|c| &c.id == id))
            .map(collection_name)
            .unwrap_or_default();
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

    /// Decode the selected item's full-size media once and cache it (single
    /// entry, so browsing does not accumulate giant textures).
    fn preview_texture(&mut self, ctx: &egui::Context, id: &str) -> Option<egui::TextureHandle> {
        if let Some((cached, texture)) = &self.preview {
            if cached == id {
                return texture.clone();
            }
        }
        let mut preview_error: Option<String> = None;
        let loaded = self
            .db
            .items
            .iter()
            .find(|item| item.id == id)
            .and_then(|item| {
                let root = paths::resolve_archive_root(&self.db.config);
                let full = paths::from_stored_path(&root, &item.path).ok()?;
                if is_video(item) {
                    // Cached frame if present, otherwise one ffmpeg still.
                    match crate::desktop_video::frame_for(&item.id, &full) {
                        Ok(frame) => decode_image(ctx, &frame.path, &format!("preview/{id}")),
                        Err(err) => {
                            preview_error = Some(err);
                            None
                        }
                    }
                } else {
                    decode_preview(ctx, &full, &format!("preview/{id}"))
                }
            });
        if let Some(err) = preview_error {
            self.error = Some(err);
        }
        self.preview = Some((id.to_string(), loaded.clone()));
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

        // The desktop window is the only writer while it is open, so a failed
        // try-lock just means "try again".
        let Some(_guard) = store::try_save_lock() else {
            self.error = Some("A save is already in progress. Try again.".to_string());
            return;
        };
        store::rotate_backup(&self.db.items, &self.db.collections, &self.db.wiki);
        let result = if self.db.config.backend == "sqlite" {
            store::sqlite_write_all(&self.db.items, &self.db.collections, &self.db.wiki)
        } else {
            let payload = store::state_payload(&self.db.items, &self.db.collections, &self.db.wiki);
            store::write_json(&paths::data_file(), &payload).map_err(|err| err.to_string())
        };
        match result {
            Ok(()) => {
                self.db_revision += 1;
                self.error = None;
                self.status = Some(format!("Archive saved · {}", clock_label()));
            }
            Err(err) => self.error = Some(format!("Could not save the archive: {err}")),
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
                self.error = Some(format!("Could not resolve the stored path: {err}"));
                return;
            }
        };
        if !full.exists() {
            self.error = Some(format!("File not found: {}.", full.display()));
            return;
        }
        match reveal_in_explorer(&full) {
            Ok(()) => {
                self.error = None;
                self.status = Some(format!("Revealed {}.", full.display()));
            }
            Err(err) => self.error = Some(format!("Could not show the file in its folder: {err}")),
        }
    }

    /// Open the stored file with the OS default application (video playback,
    /// external viewer, etc.).
    fn open_file(&mut self, stored: &str) {
        let root = paths::resolve_archive_root(&self.db.config);
        let full = match paths::from_stored_path(&root, stored) {
            Ok(full) => full,
            Err(err) => {
                self.error = Some(format!("Could not resolve the stored path: {err}"));
                return;
            }
        };
        if !full.exists() {
            self.error = Some(format!("File not found: {}.", full.display()));
            return;
        }
        match open_with_default_app(&full) {
            Ok(()) => {
                self.error = None;
                self.status = Some(format!("Opened {}.", full.display()));
            }
            Err(err) => self.error = Some(format!("Could not open the file: {err}")),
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
        self.poll_jobs();
        self.handle_dropped_files(ctx);

        let typing = ctx.memory(|mem| mem.focused().is_some());
        self.handle_shortcuts(ctx, typing);

        self.top_bar(ctx);
        self.sidebar(ctx);
        self.details_panel(ctx);
        self.central(ctx, typing);
        self.windows(ctx);
    }

    /// Discord-style top bar: the mark alone on the left, actions on the right.
    /// No wordmark, no subtitle, and no search box up here any more.
    fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top_bar")
            .frame(
                egui::Frame::none()
                    .fill(palette().sidebar_bg)
                    .inner_margin(vec2(24.0, 12.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    egui::Frame::none()
                        .fill(palette().accent)
                        .rounding(12.0)
                        .inner_margin(vec2(9.0, 7.0))
                        .show(ui, |ui| {
                            ui.label(RichText::new("✦").size(20.0).color(Color32::WHITE));
                        });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // `Add media` is the primary action and stays rightmost.
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Add media").strong().color(Color32::WHITE),
                                )
                                .fill(palette().accent),
                            )
                            .clicked()
                        {
                            let default_rating = self.db.config.defaultContentRating.clone();
                            if self.import_dialog.is_none() {
                                self.import_dialog = Some(ImportDialogState::new(&default_rating));
                            }
                        }
                        ui.add_space(6.0);
                        if ui.button("Link import").clicked() {
                            let default_rating = self.db.config.defaultContentRating.clone();
                            if self.link_dialog.is_none() {
                                self.link_dialog = Some(LinkDialogState::new(&default_rating));
                            }
                        }
                        if ui.button("URL import").clicked() {
                            let default_rating = self.db.config.defaultContentRating.clone();
                            if self.url_dialog.is_none() {
                                let tools: Vec<String> = ["gallery-dl", "yt-dlp"]
                                    .iter()
                                    .filter(|tool| downloader_available(tool))
                                    .map(|tool| tool.to_string())
                                    .collect();
                                self.url_dialog = Some(UrlDialogState::new(&default_rating, tools));
                            }
                        }
                        if ui.button("Rescan").clicked() {
                            self.rescan();
                        }
                    });
                });
            });
    }

    /// The always-present header of the centre pane: title/count, search and
    /// filters on one baseline, plus reserved strips for chips and status so
    /// autocomplete or a new filter can never push the grid down.
    fn filter_bar(&mut self, ui: &mut egui::Ui, matches: &[Item]) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(self.page_title())
                    .font(display_font_id(21.0))
                    .color(palette().text),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!("{} items", matches.len()))
                    .size(12.0)
                    .color(palette().muted),
            );
            ui.add_space(14.0);

            // Reserve space for the controls (they are reclaimed from the old
            // "Any stars" combo) so the query is never visually truncated.
            let controls_width = if self.layout == LayoutMode::Grid {
                540.0
            } else {
                450.0
            };
            let search_width = (ui.available_width() - controls_width).max(140.0);
            // Only draw a hint while empty: no placeholder over a real query.
            let query_empty = self.query.is_empty();
            let mut field = egui::TextEdit::singleline(&mut self.query)
                .id(egui::Id::new(SEARCH_FIELD))
                .desired_width(search_width);
            if query_empty {
                field = field.hint_text(RichText::new("Search").italics().color(palette().muted_2));
            }
            let response = ui.add(field);
            response.on_hover_text(
                "Search tokens: char:, artist:, tag: …\nShortcuts: / or Ctrl+F focus · Esc clear · arrows / J K move selection",
            );
            if !self.query.is_empty() && ui.button("×").clicked() {
                self.query.clear();
            }
            let _ = ui
                .small_button("?")
                .on_hover_text(
                    "Shortcuts: / or Ctrl+F focus · Esc clear · arrows / J K move selection",
                )
                .clicked();

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Right-to-left: the view toggle stays at the far right.
                let grid = self.layout == LayoutMode::Grid;
                if ui.selectable_label(grid, "Grid").clicked() {
                    self.layout = LayoutMode::Grid;
                }
                if ui.selectable_label(!grid, "List").clicked() {
                    self.layout = LayoutMode::List;
                }
                if grid {
                    egui::ComboBox::from_id_salt("grid_columns")
                        .selected_text(format!("{} col", self.grid_columns))
                        .show_ui(ui, |ui| {
                            for count in [3_usize, 4, 5] {
                                ui.selectable_value(
                                    &mut self.grid_columns,
                                    count,
                                    format!("{count} columns"),
                                );
                            }
                        });
                    let details_fill = if self.show_grid_details {
                        accent_bg(64)
                    } else {
                        palette().panel_2
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Details")
                                    .size(12.0)
                                    .color(if self.show_grid_details {
                                        palette().accent_text
                                    } else {
                                        palette().muted
                                    }),
                            )
                            .fill(details_fill),
                        )
                        .on_hover_text("Show titles and tags on grid tiles")
                        .clicked()
                    {
                        self.show_grid_details = !self.show_grid_details;
                    }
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
                // "Select" is a real pill with a visible active state.
                let select_fill = if self.select_mode {
                    palette().accent
                } else {
                    palette().panel_2
                };
                let select_text = if self.select_mode {
                    Color32::WHITE
                } else {
                    palette().muted
                };
                if ui
                    .add(
                        egui::Button::new(RichText::new("Select").strong().color(select_text))
                            .fill(select_fill)
                            .stroke(egui::Stroke::new(
                                1.0_f32,
                                if self.select_mode { palette().accent } else { palette().border },
                            )),
                    )
                    .clicked()
                {
                    self.select_mode = !self.select_mode;
                    if !self.select_mode {
                        self.selected_ids.clear();
                    }
                }
            });
        });

        // Fixed-height strip: active chips and autocomplete share it, so
        // neither can shift the grid when they appear.
        ui.add_space(3.0);
        let search_focused = ui.memory(|mem| mem.has_focus(egui::Id::new(SEARCH_FIELD)));
        let suggestions: Vec<_> = if search_focused && !self.query.trim().is_empty() {
            crate::desktop_suggest::suggest_search(&self.db, &self.query, 10)
        } else {
            Vec::new()
        };
        let mut picked_suggestion: Option<String> = None;
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 20.0),
            egui::Layout::left_to_right(egui::Align::Min),
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    self.active_filters(ui);
                    for suggestion in &suggestions {
                        if ui.small_button(&suggestion.value).clicked() {
                            picked_suggestion = Some(suggestion.value.clone());
                        }
                    }
                });
            },
        );
        if let Some(value) = picked_suggestion {
            let mut parts: Vec<&str> = self.query.split_whitespace().collect();
            parts.pop();
            parts.push(&value);
            self.query = format!("{} ", parts.join(" "));
        }

        // Fixed-height status strip; the count is only shown by the title.
        ui.add_space(2.0);
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 18.0),
            egui::Layout::left_to_right(egui::Align::Min),
            |ui| {
                if let Some(error) = &self.error {
                    ui.colored_label(palette().danger, error);
                } else if let Some(status) = &self.status {
                    ui.colored_label(palette().green, status);
                }
            },
        );
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(6.0);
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
        let favorites = self.favorites_only;

        let has_any = browse.is_some()
            || collection.is_some()
            || wiki.is_some()
            || tag.is_some()
            || rating.is_some()
            || kind.is_some()
            || content.is_some()
            || favorites;
        if !has_any {
            return;
        }

        // Called inside the filter bar's fixed-height wrapped strip.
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
                    .fill(palette().sidebar_bg)
                    .inner_margin(vec2(14.0, 18.0)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // The mark now lives alone in the top bar, so the
                        // sidebar starts directly with navigation.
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
                        ui.horizontal(|ui| {
                            // An explicit dim italic hint reads as a placeholder
                            // rather than a filled-in value.
                            ui.add(
                                egui::TextEdit::singleline(&mut self.new_collection_name)
                                    .desired_width(170.0)
                                    .hint_text(
                                        RichText::new("New collection…")
                                            .italics()
                                            .color(palette().muted_2),
                                    ),
                            );
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Add").strong().color(Color32::WHITE),
                                    )
                                    .fill(palette().accent),
                                )
                                .clicked()
                            {
                                let name = self.new_collection_name.trim().to_string();
                                if !name.is_empty() {
                                    match crate::desktop_curation::create_collection(
                                        &mut self.db,
                                        &name,
                                    ) {
                                        Ok(_) => {
                                            self.new_collection_name.clear();
                                            self.save();
                                            self.db_revision += 1;
                                            self.status =
                                                Some("Collection created".to_string());
                                        }
                                        Err(err) => self.error = Some(err),
                                    }
                                }
                            }
                        });
                        if collections.is_empty() {
                            empty_hint(ui, "No collections");
                        }
                        for row in &collections {
                            let active = self.collection.as_deref() == Some(row.id.as_str());
                            if filter_row(ui, active, palette().gold, &row.name, row.total) {
                                self.toggle_collection(&row.id);
                            }
                        }
                        if let Some(id) = self.collection.clone() {
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.collection_rename)
                                        .desired_width(120.0),
                                );
                                if ui.small_button("Rename").clicked() {
                                    match crate::desktop_curation::rename_collection(
                                        &mut self.db,
                                        &id,
                                        &self.collection_rename,
                                    ) {
                                        Ok(()) => {
                                            self.save();
                                            self.db_revision += 1;
                                            self.status =
                                                Some("Collection renamed".to_string());
                                        }
                                        Err(err) => self.error = Some(err),
                                    }
                                }
                                if ui.small_button("Delete collection").clicked() {
                                    match crate::desktop_curation::delete_collection(
                                        &mut self.db,
                                        &id,
                                    ) {
                                        Ok(()) => {
                                            self.collection = None;
                                            self.save();
                                            self.db_revision += 1;
                                            self.status =
                                                Some("Collection deleted".to_string());
                                        }
                                        Err(err) => self.error = Some(err),
                                    }
                                }
                                if let Some(selected) = self.selected_id.clone() {
                                    if ui.small_button("Add selected").clicked() {
                                        let changed =
                                            crate::desktop_curation::set_collection_members(
                                                &mut self.db,
                                                &id,
                                                &[selected],
                                                true,
                                            );
                                        if changed > 0 {
                                            self.save();
                                            self.db_revision += 1;
                                            self.status =
                                                Some("Added to collection".to_string());
                                        }
                                    }
                                }
                            });
                        }

                        ui.add_space(18.0);
                        section_head(ui, "SERIES / COPYRIGHT", None);
                        if series.is_empty() {
                            empty_hint(ui, "No series");
                        }
                        for (name, count) in &series {
                            let active = self.browse.as_ref()
                                == Some(&(BrowseKind::Series, name.clone()));
                            if filter_row(ui, active, palette().accent, name, *count) {
                                self.toggle_browse(BrowseKind::Series, name);
                            }
                        }

                        ui.add_space(18.0);
                        section_head(ui, "CHARACTERS", None);
                        if characters.is_empty() {
                            empty_hint(ui, "No character tags");
                        }
                        for (name, count) in &characters {
                            let token = format!("char:{name}");
                            let active = self.tag_filter.as_deref() == Some(token.as_str());
                            if filter_row(ui, active, palette().green, name, *count) {
                                self.toggle_tag_filter(token);
                            }
                        }

                        ui.add_space(18.0);
                        section_head(ui, "ARTISTS", None);
                        if artists.is_empty() {
                            empty_hint(ui, "No artists");
                        }
                        for (name, count) in &artists {
                            let active = self.browse.as_ref()
                                == Some(&(BrowseKind::Artist, name.clone()));
                            if filter_row(ui, active, palette().accent_2, name, *count) {
                                self.toggle_browse(BrowseKind::Artist, name);
                            }
                        }

                        ui.add_space(18.0);
                        section_head(ui, "GENERAL TAGS", None);
                        if general.is_empty() {
                            empty_hint(ui, "No general tags");
                        }
                        for (name, count) in &general {
                            let token = format!("tag:{name}");
                            let active = self.tag_filter.as_deref() == Some(token.as_str());
                            if filter_row(ui, active, palette().general_facet, name, *count)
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
                        if footer_link(ui, "Files") {
                            self.show_files = true;
                        }
                        if footer_link(ui, "Settings") {
                            self.settings_draft = Some(SettingsDraft::from_config(&self.db.config));
                            self.show_settings = true;
                        }
                        ui.add_space(4.0);
                        ui.label(RichText::new(storage).size(10.0).color(palette().muted_2));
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
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.new_wiki_name)
                    .desired_width(120.0)
                    .hint_text("new entry"),
            );
            egui::ComboBox::from_id_salt("new_wiki_kind")
                .selected_text(self.new_wiki_kind.clone())
                .show_ui(ui, |ui| {
                    for option in crate::models::WIKI_TYPES {
                        ui.selectable_value(&mut self.new_wiki_kind, option.to_string(), option);
                    }
                });
            if ui.small_button("+").clicked() && !self.new_wiki_name.trim().is_empty() {
                let draft = crate::desktop_curation::WikiDraft {
                    name: self.new_wiki_name.trim().to_string(),
                    kind: self.new_wiki_kind.clone(),
                    aliases: Vec::new(),
                    notes: String::new(),
                };
                match crate::desktop_curation::create_wiki_entry(&mut self.db, &draft) {
                    Ok(new_id) => {
                        let _ = crate::desktop_import::save_archive(&self.db);
                        self.new_wiki_name.clear();
                        self.db_revision += 1;
                        self.select_wiki(&new_id);
                        self.status = Some("Wiki entry created".to_string());
                    }
                    Err(err) => self.error = Some(err),
                }
            }
        });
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
                    palette().accent_2
                } else {
                    category_color(kind)
                });
            if ui.selectable_label(active, label).clicked() {
                clicked = Some(id.clone());
            }
            let alias_text = if aliases.is_empty() {
                "No aliases".to_string()
            } else {
                aliases.join(", ")
            };
            ui.label(
                RichText::new(format!("{kind} • {}", truncate(&alias_text, 40)))
                    .size(10.0)
                    .color(palette().muted_2),
            );
            if !notes.is_empty() {
                ui.label(
                    RichText::new(truncate(notes, 60))
                        .size(10.0)
                        .italics()
                        .color(palette().muted_2),
                );
            }
        }
        if let Some(id) = clicked {
            self.toggle_wiki(&id);
        }

        ui.separator();
        let Some(id) = self.wiki_entry.clone() else {
            ui.label("Select a wiki entry to preview it.");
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
                .color(palette().muted),
        );
        if !entry.aliases.is_empty() {
            ui.label(
                RichText::new(format!("Aliases: {}", entry.aliases.join(", ")))
                    .size(11.0)
                    .color(palette().muted_2),
            );
        }
        if !entry.notes.is_empty() {
            ui.label(RichText::new(entry.notes.as_str()).size(11.5).color(palette().muted));
        }
        match self.wiki_image(ui.ctx(), &id) {
            Some(texture) => {
                let max = ui.available_width().min(200.0);
                let size = texture.size_vec2();
                let scale = (max / size.x.max(1.0)).min(max / size.y.max(1.0));
                ui.add(egui::Image::new((texture.id(), size * scale)));
            }
            None => {
                ui.label(RichText::new("No cached image.").size(11.0).color(palette().muted_2));
            }
        }

        // --- editor: same fields the browser wiki page edits -------------
        if self.wiki_draft.as_ref().map(|(draft_id, _)| draft_id.as_str())
            != Some(id.as_str())
        {
            self.wiki_draft = Some((
                id.clone(),
                crate::desktop_curation::WikiDraft {
                    name: entry.name.clone(),
                    kind: entry.r#type.clone(),
                    aliases: entry.aliases.clone(),
                    notes: entry.notes.clone(),
                },
            ));
        }
        ui.separator();
        let source_name = entry.name.clone();
        let mut merge_target = self.wiki_merge_target.clone();
        let mut save_entry = false;
        let mut delete_entry = false;
        let mut merge_entry = false;
        if let Some((_, draft)) = self.wiki_draft.as_mut() {
            field(ui, "Name", &mut draft.name);
            ui.horizontal(|ui| {
                ui.label("Type");
                egui::ComboBox::from_id_salt("wiki_kind")
                    .selected_text(draft.kind.clone())
                    .show_ui(ui, |ui| {
                        for option in crate::models::WIKI_TYPES {
                            ui.selectable_value(&mut draft.kind, option.to_string(), option);
                        }
                    });
            });
            ui.label(RichText::new("ALIASES").size(10.0).strong().color(palette().muted));
            let mut aliases = draft.aliases.join(", ");
            if ui
                .add(egui::TextEdit::singleline(&mut aliases).desired_width(f32::INFINITY))
                .changed()
            {
                draft.aliases = aliases
                    .split(',')
                    .map(str::trim)
                    .filter(|alias| !alias.is_empty())
                    .map(str::to_string)
                    .collect();
            }
            ui.label(RichText::new("NOTES").size(10.0).strong().color(palette().muted));
            ui.add(
                egui::TextEdit::multiline(&mut draft.notes)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            );
            ui.horizontal(|ui| {
                if ui.button("Save entry").clicked() {
                    save_entry = true;
                }
                if ui
                    .button(RichText::new("Delete wiki entry").color(palette().danger))
                    .clicked()
                {
                    delete_entry = true;
                }
            });
            ui.separator();
            ui.label(RichText::new("MERGE INTO ANOTHER TAG").size(10.0).strong().color(palette().muted));
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut merge_target)
                        .hint_text("canonical tag name")
                        .desired_width(180.0),
                );
                if ui
                    .add_enabled(!merge_target.trim().is_empty(), egui::Button::new("Merge"))
                    .on_hover_text(
                        "Rewrites every reference to this entry into the target tag and folds this entry's aliases into it.",
                    )
                    .clicked()
                {
                    merge_entry = true;
                }
            });
        }
        if save_entry {
            if let Some((_, draft)) = self.wiki_draft.clone() {
                match crate::desktop_curation::update_wiki_entry(&mut self.db, &id, &draft) {
                    Ok(()) => match crate::desktop_import::save_archive(&self.db) {
                        Ok(()) => {
                            self.db_revision += 1;
                            self.wiki_draft = None;
                            self.status = Some("Wiki entry saved".to_string());
                        }
                        Err(err) => self.error = Some(err),
                    },
                    Err(err) => self.error = Some(err),
                }
            }
        }
        if delete_entry {
            match crate::desktop_curation::delete_wiki_entry(&mut self.db, &id) {
                Ok(()) => {
                    let _ = crate::desktop_import::save_archive(&self.db);
                    self.wiki_entry = None;
                    self.related_ids = None;
                    self.wiki_draft = None;
                    self.db_revision += 1;
                    self.status = Some("Wiki entry deleted".to_string());
                }
                Err(err) => self.error = Some(err),
            }
        }
        self.wiki_merge_target = merge_target;
        if merge_entry {
            let target = self.wiki_merge_target.trim().to_string();
            if target.is_empty() || target == source_name {
                self.error = Some("Enter a different tag name to merge into".to_string());
            } else {
                let summary = crate::wiki_core::merge_tag(&mut self.db, &source_name, &target);
                match crate::desktop_import::save_archive(&self.db) {
                    Ok(()) => {
                        self.db_revision += 1;
                        self.wiki_entry = None;
                        self.related_ids = None;
                        self.wiki_draft = None;
                        self.wiki_merge_target.clear();
                        self.status = Some(format!(
                            "Merged {source_name} into {target} · {} items · {} aliases",
                            summary.items_changed, summary.aliases_added
                        ));
                    }
                    Err(err) => self.error = Some(err),
                }
            }
        }
    }

    fn central(&mut self, ctx: &egui::Context, typing: bool) {
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(palette().bg)
                    .inner_margin(vec2(26.0, 16.0)),
            )
            .show(ctx, |ui| {
                // Take the cached list so the render loop can borrow `self`
                // mutably (select / favorite) while iterating it. It is put
                // back at the end of the frame; a change bumps `db_revision`
                // and the next frame recomputes it in `sync()`.
                let matches = std::mem::take(&mut self.matches);
                self.grid_shortcuts(ui, &matches, typing);
                // The filter row is always present, with reserved strip space,
                // so focusing search or adding a chip never shifts the grid.
                self.filter_bar(ui, &matches);
                if self.select_mode {
                    self.bulk_bar(ui, &matches);
                }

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
                if self.db.items.is_empty() {
                    ui.heading("Your archive is empty.");
                    ui.weak("Use Add media in the top bar to import images, videos or a folder.");
                } else {
                    ui.heading("Nothing matches this view.");
                    ui.weak("Clear the filters or try a different search.");
                }
            });
            return;
        }
        let available = ui.available_width();
        let spacing = ui.spacing().item_spacing.x;
        // Fixed Instagram-style density; tiles are square via `card()`.
        let columns = self.grid_columns.max(1);
        let card_width =
            ((available - spacing * (columns.saturating_sub(1)) as f32) / columns as f32)
                .max(40.0)
                .floor();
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
                if self.db.items.is_empty() {
                    ui.heading("Your archive is empty.");
                    ui.weak("Use Add media in the top bar to import images, videos or a folder.");
                } else {
                    ui.heading("Nothing matches this view.");
                    ui.weak("Clear the filters or try a different search.");
                }
            });
            return;
        }
        for item in matches {
            let selected = self.selected_id.as_deref() == Some(item.id.as_str());
            let texture = self.thumbnail(ui.ctx(), &item.id);
            let mut open = false;
            let mut toggle_fav = false;
            egui::Frame::none()
                .fill(palette().panel)
                .stroke(egui::Stroke::new(1.0_f32, if selected { palette().accent } else { palette().border }))
                .rounding(10.0)
                .inner_margin(vec2(10.0, 7.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        if self.select_mode {
                            let mut checked = self.selected_ids.contains(&item.id);
                            if ui.checkbox(&mut checked, "").changed() {
                                self.toggle_selected(&item.id);
                            }
                        }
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
                                ui.painter().rect_filled(rect, 6.0, palette().panel_2);
                                ui.painter().text(
                                    rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    "no preview",
                                    egui::FontId::proportional(10.0),
                                    palette().muted_2,
                                );
                            }
                        }
                        if response.clicked() {
                            if self.select_mode {
                                self.toggle_selected(&item.id);
                            } else {
                                open = true;
                            }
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
                                    .color(palette().muted_2),
                                );
                            },
                        );
                        ui.label(RichText::new(truncate(&item.tags.join(", "), 30)).size(11.0).color(palette().muted));
                        ui.label(RichText::new(&item.contentRating).size(10.0).color(rating_color(&item.contentRating)));
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("♥")
                                        .color(if item.favorite { palette().accent_2 } else { palette().muted_2 }),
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
        let hover_id = egui::Id::new(("card_hover", item.id.as_str()));

        egui::Frame::none()
            .fill(palette().panel)
            .stroke(egui::Stroke::new(1.0_f32, if selected { palette().accent } else { palette().border }))
            .rounding(14.0)
            .show(ui, |ui| {
                ui.set_width(width);
                // The parent row is horizontal; the tile itself is a column.
                ui.vertical(|ui| {
                    ui.set_width(width);
                    // Square Instagram-style tile.
                    let (rect, image_response) =
                        ui.allocate_exact_size(Vec2::splat(width), egui::Sense::click());
                    let hover = ui.ctx().animate_bool(hover_id, image_response.hovered());
                    // One heart only: bottom-left of the tile, interactive.
                    let heart_rect = Rect::from_min_size(
                        rect.left_bottom() + vec2(8.0, -34.0),
                        Vec2::splat(24.0),
                    );
                    let heart_response = ui.allocate_rect(heart_rect, egui::Sense::click());
                    let painter = ui.painter();
                    painter.rect_filled(rect, 0.0, palette().panel_2);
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
                                palette().muted_2,
                            );
                        }
                    }
                    // Animated hover ring; no extra repaint cost.
                    if hover > 0.001 {
                        painter.rect_stroke(
                            rect,
                            0.0,
                            egui::Stroke::new(
                                1.0 + hover,
                                accent_bg((90.0 + 110.0 * hover) as u8),
                            ),
                        );
                    }
                    // Bulk checkbox stays on the tile.
                    if self.select_mode {
                        let checked = self.selected_ids.contains(&item.id);
                        let box_rect = Rect::from_min_size(
                            rect.left_top() + vec2(8.0, 8.0),
                            Vec2::splat(18.0),
                        );
                        painter.rect_filled(
                            box_rect,
                            4.0,
                            if checked {
                                palette().accent
                            } else {
                                Color32::from_black_alpha(160)
                            },
                        );
                        painter.rect_stroke(
                            box_rect,
                            4.0,
                            egui::Stroke::new(1.0_f32, Color32::WHITE),
                        );
                        if checked {
                            painter.rect_filled(box_rect.shrink(4.0), 2.0, Color32::WHITE);
                        }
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
                        painter.rect_filled(pill, 5.0, palette().pill_bg);
                        painter.galley(pill.min + vec2(5.0, 1.5), galley, color);
                    }
                    if item.favorite || heart_response.hovered() {
                        painter.rect_filled(
                            heart_rect.expand(2.0),
                            8.0,
                            palette().heart_bg,
                        );
                    }
                    let heart_color = if item.favorite {
                        palette().accent_2
                    } else if heart_response.hovered() {
                        palette().accent_text
                    } else {
                        palette().muted
                    };
                    painter.text(
                        heart_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "♥",
                        egui::FontId::proportional(16.0),
                        heart_color,
                    );
                    if heart_response.clicked() {
                        toggle_fav = true;
                    }
                    if image_response.clicked() && !heart_response.clicked() {
                        if self.select_mode {
                            self.toggle_selected(&item.id);
                        } else {
                            open = true;
                        }
                    }
                });

                // Titles/details are opt-in; the default grid is just tiles.
                if self.show_grid_details {
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        let title = display_title(item);
                        let label = ui.add(
                            egui::Label::new(
                                RichText::new(truncate(&title, 28)).size(12.5).strong(),
                            )
                            .sense(egui::Sense::click()),
                        );
                        if label.clicked() {
                            if self.select_mode {
                                self.toggle_selected(&item.id);
                            } else {
                                open = true;
                            }
                        }
                        ui.label(
                            RichText::new(format!(
                                "{} • {}",
                                non_empty(&item.artist, "unknown artist"),
                                non_empty(&item.fandom, "no series")
                            ))
                            .size(11.0)
                            .color(palette().muted),
                        );
                        if !item.tags.is_empty() {
                            ui.horizontal_wrapped(|ui| {
                                for tag in item.tags.iter().take(3) {
                                    mini_tag(ui, tag);
                                }
                            });
                        }
                    });
                }
            });

        if open {
            self.select(&item.id);
        }
        if toggle_fav {
            self.toggle_favorite(&item.id);
        }
    }

    fn details_panel(&mut self, ctx: &egui::Context) {
        // Collapse when nothing is selected (or the user hid the panel), and
        // animate the width so the grid gains room smoothly.
        let open = self.selected_id.is_some() && !self.hide_details_panel;
        let t = ctx.animate_bool(egui::Id::new("details_panel_open"), open);
        if t <= 0.001 {
            return;
        }
        let categories = self.facets.categories.clone();
        let preview = self
            .selected_id
            .clone()
            .and_then(|id| self.preview_texture(ctx, &id));
        // Suggestions are computed before `self.db` is borrowed for editing.
        let tag_suggestions = {
            let prefix = self.tags_edit.split(',').next_back().unwrap_or("").trim();
            if prefix.is_empty() {
                Vec::new()
            } else {
                let exclude: Vec<String> = parse_tags(&self.tags_edit)
                    .iter()
                    .map(|tag| tag.to_string())
                    .collect();
                crate::desktop_suggest::suggest(&self.db, prefix, &exclude, 6)
            }
        };
        egui::SidePanel::right("details_panel")
            .resizable(false)
            .exact_width(DETAILS_WIDTH * t)
            .frame(
                egui::Frame::none()
                    .fill(palette().sidebar_bg)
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
                    let mut open_path = None;
                    let mut sauce_request = None;
                    if let Some(id) = selected_id {
                        if let Some(item) = self.db.items.iter_mut().find(|item| item.id == id) {
                            ui.label(
                                RichText::new(display_title(item)).heading().color(palette().text),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "{} • {} • {}",
                                    item.filename,
                                    format_size(item.size),
                                    if is_video(item) { "video" } else { "image" }
                                ))
                                .size(11.0)
                                .color(palette().muted_2),
                            );
                            if let Some(texture) = &preview {
                                ui.add_space(6.0);
                                let size = texture.size_vec2();
                                let scale = (ui.available_width() / size.x.max(1.0)).min(1.0);
                                egui::Frame::none()
                                    .fill(Color32::BLACK)
                                    .rounding(10.0)
                                    .show(ui, |ui| {
                                        ui.add(egui::Image::new((texture.id(), size * scale)));
                                    });
                            } else if is_video(item) {
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(
                                        "No video frame available (ffmpeg missing?) — use Open to play it.",
                                    )
                                    .size(11.0)
                                    .color(palette().muted_2),
                                );
                            }
                            section_title(ui, "CONTENT RATING");
                            content_rating_pills(ui, &mut item.contentRating);
                            ui.checkbox(&mut item.favorite, "Favorite");
                            section_title(ui, "METADATA");
                            field(ui, "Title", &mut item.title);
                            field(ui, "Artist", &mut item.artist);
                            field(ui, "Fandom", &mut item.fandom);
                            // Tags live in a collapsible, height-bounded panel:
                            // adding many can no longer push the pane forever.
                            ui.add_space(10.0);
                            egui::CollapsingHeader::new(
                                RichText::new("TAGS").size(10.5).strong().color(palette().muted_2),
                            )
                            .default_open(true)
                            .show(ui, |ui| {
                                ui.add(
                                    egui::TextEdit::multiline(&mut self.tags_edit)
                                        .desired_rows(2)
                                        .desired_width(f32::INFINITY)
                                        .hint_text("tag, tag, character:name"),
                                );
                                egui::ScrollArea::vertical()
                                    .max_height(110.0)
                                    .show(ui, |ui| {
                                        tag_chips(ui, &self.tags_edit, &categories);
                                    });
                                if !tag_suggestions.is_empty() {
                                    ui.horizontal_wrapped(|ui| {
                                        for suggestion in &tag_suggestions {
                                            let color = category_color(&suggestion.category);
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new(&suggestion.value)
                                                            .size(11.0)
                                                            .color(color),
                                                    )
                                                    .frame(false),
                                                )
                                                .clicked()
                                            {
                                                let mut parts: Vec<String> =
                                                    parse_tags(&self.tags_edit)
                                                        .into_iter()
                                                        .map(str::to_string)
                                                        .collect();
                                                parts.pop();
                                                parts.push(suggestion.value.clone());
                                                self.tags_edit = format!("{}, ", parts.join(", "));
                                            }
                                        }
                                    });
                                }
                            });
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
                                .fill(palette().bg)
                                .stroke(egui::Stroke::new(1.0_f32, palette().border))
                                .rounding(8.0)
                                .inner_margin(vec2(9.0, 7.0))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(&item.path).size(11.0).color(palette().muted),
                                    );
                                });
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(format!("ID: {}", item.id))
                                    .size(10.0)
                                    .color(palette().muted_2),
                            );
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                if ui.button("Show in folder").clicked() {
                                    reveal_path = Some(item.path.clone());
                                }
                                if ui.button("Open").clicked() {
                                    open_path = Some(item.path.clone());
                                }
                                if ui.button("Find source").clicked() {
                                    sauce_request = Some((
                                        item.id.clone(),
                                        item.path.clone(),
                                        item.filename.clone(),
                                        item.mime.clone(),
                                    ));
                                }
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Save").strong().color(Color32::WHITE),
                                        )
                                        .fill(palette().accent),
                                    )
                                    .clicked()
                                {
                                    save_clicked = true;
                                }
                            });
                        } else {
                            ui.label("This item is no longer in the archive.");
                        }
                    } else {
                        ui.add_space(10.0);
                        ui.label(RichText::new("Select an item to view its details.").color(palette().muted));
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
                    if let Some(path) = open_path {
                        self.open_file(&path);
                    }
                    if let Some((id, stored, filename, mime)) = sauce_request {
                        let is_image = self
                            .db
                            .items
                            .iter()
                            .find(|item| item.id == id)
                            .map(|item| {
                                item.kind == "image" || item.mime.starts_with("image/")
                            })
                            .unwrap_or(false);
                        if !is_image {
                            self.error =
                                Some("Only images can be reverse-searched.".to_string());
                        } else {
                            // Nothing leaves the machine until the user
                            // confirms in `sauce_confirm_window` (README promise).
                            self.sauce_confirm = Some((id, stored, filename, mime));
                        }
                    }
                });
            });
    }

    /// Native "Add media" window: drop list, folder scan and metadata defaults,
    /// then a synchronous import through `desktop_import`.
    fn import_window(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.import_dialog.as_mut() else {
            return;
        };
        let mut open = true;
        let mut import_clicked = false;
        egui::Window::new("Add media")
            .open(&mut open)
            .collapsible(false).fade_in(true).fade_out(true)
            .resizable(true)
            .default_width(560.0)
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(palette().bg)
                    .stroke(egui::Stroke::new(1.0_f32, palette().border))
                    .rounding(12.0)
                    .inner_margin(vec2(16.0, 14.0))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new("Drop images or videos here").size(13.0));
                            ui.label(
                                RichText::new("A folder is scanned, including subfolders.")
                                    .size(11.0)
                                    .color(palette().muted_2),
                            );
                        });
                    });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label("Folder");
                    ui.add(
                        egui::TextEdit::singleline(&mut dialog.folder)
                            .desired_width(f32::INFINITY)
                            .hint_text(r"D:\incoming"),
                    );
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut dialog.recursive, "Include subfolders");
                    if ui.button("Scan folder").clicked() && !dialog.folder.trim().is_empty() {
                        dialog
                            .files
                            .extend(scan_folder(Path::new(dialog.folder.trim()), dialog.recursive));
                        dialog.files.sort();
                        dialog.files.dedup();
                    }
                    ui.weak(format!("{} queued", count_label(dialog.files.len(), "file")));
                });
                if !dialog.files.is_empty() {
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
                        let mut remove = None;
                        for (index, file) in dialog.files.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(file.display().to_string())
                                        .size(11.0)
                                        .color(palette().muted),
                                );
                                if ui.small_button("×").clicked() {
                                    remove = Some(index);
                                }
                            });
                        }
                        if let Some(index) = remove {
                            dialog.files.remove(index);
                        }
                    });
                }
                ui.add_space(6.0);
                ui.columns(2, |cols| {
                    field(&mut cols[0], "Series", &mut dialog.fandom);
                    field(&mut cols[1], "Artist", &mut dialog.artist);
                });
                field(ui, "Tags (comma separated)", &mut dialog.tags);
                field(ui, "Note", &mut dialog.note);
                ui.horizontal(|ui| {
                    ui.label("Content rating");
                    egui::ComboBox::from_id_salt("import_content_rating")
                        .selected_text(dialog.content_rating.clone())
                        .show_ui(ui, |ui| {
                            for option in CONTENT_RATINGS {
                                ui.selectable_value(
                                    &mut dialog.content_rating,
                                    option.to_string(),
                                    option,
                                );
                            }
                        });
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Import files").strong().color(Color32::WHITE),
                            )
                            .fill(palette().accent),
                        )
                        .clicked()
                    {
                        import_clicked = true;
                    }
                    ui.weak("Files are copied into the archive. Originals stay where they are.");
                });
            });
        if !open {
            self.import_dialog = None;
            return;
        }
        if !import_clicked {
            return;
        }
        // Last uses of `dialog`: copy what the import needs, ending the borrow.
        let meta = ImportMeta {
            fandom: dialog.fandom.trim().to_string(),
            artist: dialog.artist.trim().to_string(),
            tags: dialog.tags.clone(),
            content_rating: dialog.content_rating.clone(),
            note: dialog.note.clone(),
            title: String::new(),
        };
        let files = dialog.files.clone();
        let source_root = if dialog.folder.trim().is_empty() {
            None
        } else {
            Some(PathBuf::from(dialog.folder.trim()))
        };

        let report = import_files(&mut self.db, source_root.as_deref(), &files, &meta);
        match crate::desktop_import::save_archive(&self.db) {
            Ok(()) => {
                self.import_dialog = None;
                self.db_revision += 1;
                self.error = report.errors.first().cloned();
                self.status = Some(format!(
                    "Import · {} added · {} duplicates · {} skipped · {} errors",
                    report.imported,
                    report.duplicates,
                    report.skipped,
                    report.errors.len()
                ));
            }
            Err(err) => {
                self.error = Some(format!(
                    "Imported {} but could not save the archive: {err}",
                    count_label(report.imported, "file")
                ));
            }
        }
    }

    fn toggle_selected(&mut self, id: &str) {
        if !self.selected_ids.insert(id.to_string()) {
            self.selected_ids.remove(id);
        }
    }

    /// Run a bulk action over the current selection, persist and refresh.
    fn run_bulk(&mut self, action: BulkAction) {
        // The star-rating variant has no UI any more, but the backend keeps it
        // for compatibility. Construct it once here so it stays a live variant
        // (and no warning leaks from the bulk module).
        let _star_bulk_compat = BulkAction::SetStarRating(0.0);
        let ids: Vec<String> = self.selected_ids.iter().cloned().collect();
        let report = apply_bulk(&mut self.db, &ids, &action);
        if report.changed > 0 || report.deleted > 0 {
            self.save();
            self.db_revision += 1;
            self.selected_ids.clear();
            self.status = Some(format!(
                "Bulk edit · {} changed · {} deleted",
                report.changed, report.deleted
            ));
        }
        if let Some(err) = report.errors.first() {
            self.error = Some(err.clone());
        }
        if matches!(action, BulkAction::DeleteEntries) {
            self.bulk_confirm_delete = false;
        }
    }

    /// Bulk bar: tag add/remove, content rating, favorite, collection
    /// membership and a two-step delete. Star actions are intentionally gone.
    fn bulk_bar(&mut self, ui: &mut egui::Ui, matches: &[Item]) {
        let collections = self.facets.collections.clone();
        egui::Frame::none()
            .fill(accent_bg(24))
            .stroke(egui::Stroke::new(1.0_f32, accent_bg(90)))
            .rounding(11.0)
            .inner_margin(vec2(12.0, 8.0))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("{} selected", self.selected_ids.len()))
                            .strong()
                            .color(palette().accent_text),
                    );
                    if ui.small_button("All").clicked() {
                        self.selected_ids =
                            matches.iter().map(|item| item.id.clone()).collect();
                    }
                    if ui.small_button("None").clicked() {
                        self.selected_ids.clear();
                    }
                    ui.separator();
                    ui.add(
                        egui::TextEdit::singleline(&mut self.bulk_tags)
                            .desired_width(140.0)
                            .hint_text("tag, tag"),
                    );
                    if ui.button("Add tags").clicked() {
                        let tags = parse_tag_list(&self.bulk_tags);
                        if !tags.is_empty() {
                            self.run_bulk(BulkAction::AddTags(tags));
                        }
                    }
                    if ui.button("Remove tags").clicked() {
                        let tags = parse_tag_list(&self.bulk_tags);
                        if !tags.is_empty() {
                            self.run_bulk(BulkAction::RemoveTags(tags));
                        }
                    }
                    ui.separator();
                    egui::ComboBox::from_id_salt("bulk_content")
                        .selected_text(if self.bulk_content.is_empty() {
                            "Content rating".to_string()
                        } else {
                            self.bulk_content.clone()
                        })
                        .show_ui(ui, |ui| {
                            for option in CONTENT_RATINGS {
                                ui.selectable_value(
                                    &mut self.bulk_content,
                                    option.to_string(),
                                    option,
                                );
                            }
                        });
                    if ui.button("Apply rating").clicked() && !self.bulk_content.is_empty() {
                        self.run_bulk(BulkAction::SetContentRating(self.bulk_content.clone()));
                    }
                    if ui.button("♥ Favorite").clicked() {
                        self.run_bulk(BulkAction::SetFavorite(true));
                    }
                    if ui.button("♡ Unfavorite").clicked() {
                        self.run_bulk(BulkAction::SetFavorite(false));
                    }
                    ui.separator();
                    egui::ComboBox::from_id_salt("bulk_collection")
                        .selected_text(
                            self.bulk_collection
                                .clone()
                                .unwrap_or_else(|| "Collection".to_string()),
                        )
                        .show_ui(ui, |ui| {
                            for row in &collections {
                                ui.selectable_value(
                                    &mut self.bulk_collection,
                                    Some(row.id.clone()),
                                    row.name.clone(),
                                );
                            }
                        });
                    if ui.button("Add to collection").clicked() {
                        if let Some(id) = self.bulk_collection.clone() {
                            self.run_bulk(BulkAction::AddToCollection(id));
                        }
                    }
                    if ui.button("Remove from collection").clicked() {
                        if let Some(id) = self.bulk_collection.clone() {
                            self.run_bulk(BulkAction::RemoveFromCollection(id));
                        }
                    }
                    ui.separator();
                    if ui
                        .add_enabled(
                            self.selected_ids.len() >= 2,
                            egui::Button::new("Combine images"),
                        )
                        .on_hover_text(
                            "Concatenate the selected images into one panorama (horizontal, in list order). Non-image files are skipped.",
                        )
                        .clicked()
                    {
                        let root = paths::resolve_archive_root(&self.db.config);
                        let mut files: Vec<PathBuf> = Vec::new();
                        for item in matches
                            .iter()
                            .filter(|item| self.selected_ids.contains(&item.id))
                        {
                            if let Ok(path) = paths::from_stored_path(&root, &item.path) {
                                if path.is_file() {
                                    files.push(path);
                                }
                            }
                        }
                        if files.len() < 2 {
                            self.error = Some(
                                "Select at least two existing image files to combine".to_string(),
                            );
                        } else {
                            match media::combine_images(&files, false) {
                                Ok(combined) => {
                                    let mut png: Vec<u8> = Vec::new();
                                    match combined.write_to(
                                        &mut std::io::Cursor::new(&mut png),
                                        image::ImageFormat::Png,
                                    ) {
                                        Ok(()) => {
                                            let name = format!(
                                                "panorama-{}.png",
                                                chrono::Local::now().format("%Y%m%d-%H%M%S")
                                            );
                                            let meta = ImportMeta {
                                                fandom: String::new(),
                                                artist: String::new(),
                                                tags: String::new(),
                                                content_rating: String::new(),
                                                note: String::new(),
                                                title: String::new(),
                                            };
                                            let source = SourceInfo {
                                                source_url: String::new(),
                                                handle: String::new(),
                                                author: String::new(),
                                                text: String::new(),
                                            };
                                            match crate::desktop_import::import_buffer(
                                                &mut self.db,
                                                &name,
                                                &png,
                                                &meta,
                                                &source,
                                            ) {
                                                Ok(_) => {
                                                    match crate::desktop_import::save_archive(
                                                        &self.db,
                                                    ) {
                                                        Ok(()) => {
                                                            self.db_revision += 1;
                                                            self.selected_ids.clear();
                                                            self.status = Some(format!(
                                                                "Combined {} images into {name}",
                                                                files.len()
                                                            ));
                                                        }
                                                        Err(err) => self.error = Some(err),
                                                    }
                                                }
                                                Err(err) => self.error = Some(err),
                                            }
                                        }
                                        Err(err) => self.error = Some(err.to_string()),
                                    }
                                }
                                Err(err) => self.error = Some(err),
                            }
                        }
                    }
                    ui.separator();
                    if self.bulk_confirm_delete {
                        if ui
                            .button(RichText::new("Confirm delete (files kept)").color(palette().danger))
                            .clicked()
                        {
                            self.run_bulk(BulkAction::DeleteEntries);
                        }
                        if ui.small_button("Cancel").clicked() {
                            self.bulk_confirm_delete = false;
                        }
                    } else if ui
                        .button(RichText::new("Delete entries").color(palette().danger))
                        .clicked()
                    {
                        self.bulk_confirm_delete = true;
                    }
                });
            });
        ui.add_space(8.0);
    }

    /// Editable Settings window backed by `desktop_settings::SettingsDraft`.
    fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.show_settings {
            return;
        }
        let mut open = self.show_settings;
        let mut save_clicked = false;
        let mut revert_clicked = false;
        let mut restore_now: Option<String> = None;
        let mut draft = self
            .settings_draft
            .clone()
            .unwrap_or_else(|| SettingsDraft::from_config(&self.db.config));
        let counts = format!(
            "{} items • {} collections • {} wiki entries",
            self.db.items.len(),
            self.db.collections.len(),
            self.db.wiki.len()
        );
        let resolved = paths::resolve_archive_root(&self.db.config).display().to_string();

        egui::Window::new("Settings")
            .open(&mut open)
            .collapsible(false).fade_in(true).fade_out(true)
            .resizable(true)
            .default_width(460.0)
            .show(ctx, |ui| {
                ui.label(RichText::new(counts).size(11.0).color(palette().muted_2));
                ui.label(
                    RichText::new(format!("Currently resolved archive: {resolved}"))
                        .size(11.0)
                        .color(palette().muted_2),
                );
                ui.separator();
                field(ui, "Archive folder", &mut draft.archive_root);
                field(ui, "Folder template", &mut draft.organize_template);
                ui.columns(2, |cols| {
                    field(&mut cols[0], "Default series", &mut draft.default_fandom);
                    field(&mut cols[1], "Default artist", &mut draft.default_artist);
                });
                ui.horizontal(|ui| {
                    ui.label("Default content rating");
                    egui::ComboBox::from_id_salt("settings_content_rating")
                        .selected_text(draft.default_content_rating.clone())
                        .show_ui(ui, |ui| {
                            for option in CONTENT_RATINGS {
                                ui.selectable_value(
                                    &mut draft.default_content_rating,
                                    option.to_string(),
                                    option,
                                );
                            }
                        });
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.checkbox(&mut draft.hide_details_panel, "Hide details panel");
                    ui.label(
                        RichText::new("Keeps the right-hand panel closed, even with a selection.")
                            .size(11.0)
                            .color(palette().muted_2),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label("Theme");
                    egui::ComboBox::from_id_salt("settings_theme")
                        .selected_text(if draft.theme == "light" {
                            "Pearl light"
                        } else {
                            "Abyss dark"
                        })
                        .show_ui(ui, |ui| {
                            for option in desktop_settings::VALID_THEMES {
                                let label = if option == "light" {
                                    "Pearl light"
                                } else {
                                    "Abyss dark"
                                };
                                ui.selectable_value(
                                    &mut draft.theme,
                                    option.to_string(),
                                    label,
                                );
                            }
                        });
                    ui.label(
                        RichText::new("Applies as soon as you save settings.")
                            .size(11.0)
                            .color(palette().muted_2),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label("Duplicate handling");
                    egui::ComboBox::from_id_salt("settings_duplicates")
                        .selected_text(draft.duplicate_handling.clone())
                        .show_ui(ui, |ui| {
                            for option in desktop_settings::VALID_DUPLICATE_HANDLING {
                                ui.selectable_value(
                                    &mut draft.duplicate_handling,
                                    option.to_string(),
                                    option,
                                );
                            }
                        });
                });
                ui.horizontal(|ui| {
                    ui.label("Storage backend");
                    egui::ComboBox::from_id_salt("settings_backend")
                        .selected_text(draft.backend.clone())
                        .show_ui(ui, |ui| {
                            for option in desktop_settings::VALID_BACKENDS {
                                ui.selectable_value(
                                    &mut draft.backend,
                                    option.to_string(),
                                    option,
                                );
                            }
                        });
                });
                field(ui, "SauceNAO API key", &mut draft.saucenao_api_key);
                ui.separator();
                ui.label(
                    RichText::new("Backup, export and import")
                        .size(10.5)
                        .strong()
                        .color(palette().muted_2),
                );
                let backups = crate::desktop_backup::list_backups();
                if backups.is_empty() {
                    ui.weak("No backups yet. One is written when you save.");
                } else {
                    egui::ScrollArea::vertical().max_height(110.0).show(ui, |ui| {
                        for backup in &backups {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(&backup.name).size(11.0).color(palette().muted),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(format!(
                                                "{:.0} KB",
                                                backup.size as f64 / 1024.0
                                            ))
                                            .size(10.0)
                                            .color(palette().muted_2),
                                        );
                                        if ui.small_button("Copy backup").clicked()
                                            && !self.backup_path.trim().is_empty()
                                        {
                                            match crate::desktop_backup::save_backup_copy(
                                                &backup.name,
                                                Path::new(self.backup_path.trim()),
                                            ) {
                                                Ok(()) => {
                                                    self.status = Some(format!(
                                                        "Backup copied to {}.",
                                                        self.backup_path
                                                    ))
                                                }
                                                Err(err) => self.error = Some(err),
                                            }
                                        }
                                        let confirming = self.restore_confirm.as_deref()
                                            == Some(backup.name.as_str());
                                        let label = if confirming {
                                            "Confirm restore"
                                        } else {
                                            "Restore"
                                        };
                                        if confirming {
                                            ui.colored_label(
                                                palette().gold,
                                                "Restore replaces the current catalog. Media files are not touched.",
                                            );
                                        }
                                        if ui.small_button(label).clicked() {
                                            if confirming {
                                                restore_now = Some(backup.name.clone());
                                            } else {
                                                self.restore_confirm =
                                                    Some(backup.name.clone());
                                            }
                                        }
                                    },
                                );
                            });
                        }
                    });
                }
                field(ui, "Destination file", &mut self.backup_path);
                ui.horizontal(|ui| {
                    if ui.button("Export JSON").clicked()
                        && !self.backup_path.trim().is_empty()
                    {
                        match crate::desktop_backup::export_json(
                            &self.db,
                            Path::new(self.backup_path.trim()),
                        ) {
                            Ok(()) => self.status = Some("JSON exported.".to_string()),
                            Err(err) => self.error = Some(err),
                        }
                    }
                    if ui.button("Export CSV").clicked()
                        && !self.backup_path.trim().is_empty()
                    {
                        match crate::desktop_backup::export_csv(
                            &self.db,
                            Path::new(self.backup_path.trim()),
                        ) {
                            Ok(()) => self.status = Some("CSV exported.".to_string()),
                            Err(err) => self.error = Some(err),
                        }
                    }
                    if ui.button("Import metadata").clicked()
                        && !self.backup_path.trim().is_empty()
                    {
                        match crate::desktop_backup::import_metadata(
                            &mut self.db,
                            Path::new(self.backup_path.trim()),
                        ) {
                            Ok(total) => {
                                self.save();
                                self.db_revision += 1;
                                self.status =
                                    Some(format!("Imported metadata for {total} items."));
                            }
                            Err(err) => self.error = Some(err),
                        }
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Save settings").strong().color(Color32::WHITE),
                            )
                            .fill(palette().accent),
                        )
                        .clicked()
                    {
                        save_clicked = true;
                    }
                    if ui.button("Revert").clicked() {
                        revert_clicked = true;
                    }
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "Changing the storage backend rewrites the archive on save. \
                         Restart the app afterwards.",
                    )
                    .size(10.5)
                    .color(palette().muted_2),
                );
            });

        self.show_settings = open;
        if revert_clicked {
            draft = SettingsDraft::from_config(&self.db.config);
        }
        if let Some(name) = restore_now {
            match crate::desktop_backup::restore_backup(&name, &mut self.db) {
                Ok(()) => {
                    self.restore_confirm = None;
                    // The snapshot may carry a config section; persist it so
                    // config.json cannot disagree with the restored data.
                    let config_result = store::save_config(&self.db.config);
                    self.hide_details_panel = matches!(
                        self.db.config.extra.get("hideDetailsPanel"),
                        Some(Value::Bool(true))
                    );
                    sync_theme_from_config(ctx, &self.db.config);
                    self.save();
                    self.db_revision += 1;
                    match config_result {
                        Ok(()) => self.status = Some(format!("Backup restored: {name}.")),
                        Err(err) => {
                            self.error = Some(format!("Backup restored, but settings were not saved: {err}"))
                        }
                    }
                }
                Err(err) => self.error = Some(format!("Could not restore the backup: {err}")),
            }
        }
        if save_clicked {
            match draft.to_config(&self.db.config) {
                Ok(config) => {
                    let backend_changed = config.backend != self.db.config.backend;
                    match desktop_settings::save(&config) {
                        Ok(()) => {
                            self.db.config = config;
                            self.hide_details_panel = matches!(
                                self.db.config.extra.get("hideDetailsPanel"),
                                Some(Value::Bool(true))
                            );
                            sync_theme_from_config(ctx, &self.db.config);
                            self.db_revision += 1;
                            self.error = None;
                            if backend_changed {
                                self.save();
                            }
                            self.status = Some(if backend_changed {
                                "Settings saved. Archive moved to the new backend.".to_string()
                            } else {
                                "Settings saved".to_string()
                            });
                        }
                        Err(err) => self.error = Some(format!("Could not save the settings: {err}")),
                    }
                }
                Err(err) => self.error = Some(err),
            }
        }
        self.settings_draft = Some(draft);
    }

    /// Drain results from background network jobs.
    fn poll_jobs(&mut self) {
        let mut finish_import = false;
        while let Ok(result) = self.jobs_rx.try_recv() {
            match result {
                JobResult::LinkResolved(result) => {
                    if let Some(dialog) = &mut self.link_dialog {
                        dialog.loading = false;
                        match result {
                            Ok(info) => {
                                dialog.selected = info
                                    .images()
                                    .iter()
                                    .filter_map(|image| {
                                        image
                                            .get("url")
                                            .and_then(Value::as_str)
                                            .map(str::to_string)
                                    })
                                    .collect();
                                if dialog.artist.is_empty() {
                                    // Default to the author's real name (no '@').
                                    // Fall back to a handle without the prefix only
                                    // when the source provided no author name.
                                    let author = info.author_name().trim().to_string();
                                    let fallback = info
                                        .handle()
                                        .trim()
                                        .trim_start_matches('@')
                                        .to_string();
                                    let artist = if author.is_empty() {
                                        fallback
                                    } else {
                                        author
                                    };
                                    if !artist.is_empty() {
                                        dialog.artist = artist;
                                    }
                                }
                                dialog.info = Some(info);
                            }
                            Err(err) => dialog.errors.push(err),
                        }
                    }
                }
                JobResult::LinkImage { url, result } => {
                    if let Some(dialog) = &mut self.link_dialog {
                        dialog.pending = dialog.pending.saturating_sub(1);
                        match result {
                            Ok(media) => {
                                dialog.downloaded.insert(url, media);
                            }
                            Err(err) => dialog.errors.push(err),
                        }
                        if dialog.pending == 0 && dialog.importing {
                            finish_import = true;
                        }
                    }
                }
                JobResult::Phash { id, phash } => {
                    if let Some(item) = self.db.items.iter_mut().find(|item| item.id == id) {
                        item.phash = phash;
                    }
                    self.phash_pending = self.phash_pending.saturating_sub(1);
                    if self.phash_pending == 0 {
                        self.save();
                        self.db_revision += 1;
                        self.status = Some("Fingerprint scan finished.".to_string());
                    }
                }
                JobResult::UrlDownloaded { work_dir, code, tail } => {
                    if let Some(dialog) = &mut self.url_dialog {
                        dialog.running = false;
                    }
                    let Some(dialog) = &self.url_dialog else {
                        let _ = std::fs::remove_dir_all(&work_dir);
                        continue;
                    };
                    let meta = ImportMeta {
                        fandom: dialog.fandom.trim().to_string(),
                        artist: dialog.artist.trim().to_string(),
                        tags: dialog.tags.clone(),
                        content_rating: dialog.content_rating.clone(),
                        note: dialog.note.clone(),
                        title: String::new(),
                    };
                    let files = scan_folder(&work_dir, true);
                    let report = import_files(&mut self.db, Some(&work_dir), &files, &meta);
                    let _ = std::fs::remove_dir_all(&work_dir);
                    if report.imported > 0 {
                        match crate::desktop_import::save_archive(&self.db) {
                            Ok(()) => self.db_revision += 1,
                            Err(err) => self.error = Some(err),
                        }
                    }
                    self.status = Some(format!(
                        "URL import · {} added · {} duplicates · {} errors",
                        report.imported,
                        report.duplicates,
                        report.errors.len()
                    ));
                    if let Some(first) = report.errors.first() {
                        self.error = Some(first.clone());
                    }
                    if code != Some(0) {
                        self.error = Some(format!(
                            "Downloader exited with {code:?}: {tail}"
                        ));
                    }
                    self.url_dialog = None;
                }
                JobResult::Sauce { id, result } => {
                    self.sauce_loading = false;
                    match result {
                        Ok(value) => self.sauce_results = Some((id, value)),
                        Err(err) => self.error = Some(format!("Could not search SauceNAO: {err}")),
                    }
                }
            }
        }
        if finish_import {
            self.finish_link_import();
        }
    }

    /// Compute dHash fingerprints for every item missing one, on a plain OS
    /// thread (image decoding is CPU/IO work; results come back via jobs_rx).
    fn start_phash_scan(&mut self, ctx: &egui::Context) {
        let jobs = crate::media::phash_jobs(&self.db);
        if jobs.is_empty() {
            self.status = Some("No missing fingerprints".to_string());
            return;
        }
        self.phash_pending = jobs.len();
        self.status = Some(format!("Fingerprinting {}…", count_label(jobs.len(), "image")));
        let tx = self.jobs_tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            for (id, path) in jobs {
                let phash = crate::media::compute_phash_for(&path);
                let _ = tx.send(JobResult::Phash { id, phash });
                ctx.request_repaint();
            }
        });
    }

    /// Resolve a post on the tokio runtime that main() already owns. The GUI
    /// thread keeps running; the result comes back through `jobs_rx`.
    fn spawn_link_resolve(&mut self, ctx: &egui::Context, url: String) {
        let Some(runtime) = self.runtime.clone() else {
            self.error = Some("Link import needs the async runtime".to_string());
            return;
        };
        let tx = self.jobs_tx.clone();
        let ctx = ctx.clone();
        runtime.spawn(async move {
            let result = crate::remote::resolve_link_url(&url).await;
            let _ = tx.send(JobResult::LinkResolved(result));
            ctx.request_repaint();
        });
    }

    fn spawn_link_images(&mut self, ctx: &egui::Context, urls: Vec<String>) {
        let Some(runtime) = self.runtime.clone() else {
            return;
        };
        for url in urls {
            let tx = self.jobs_tx.clone();
            let ctx = ctx.clone();
            runtime.spawn(async move {
                let result = crate::remote::fetch_link_image(&url).await;
                let _ = tx.send(JobResult::LinkImage { url, result });
                ctx.request_repaint();
            });
        }
    }

    /// All selected downloads arrived: write them into the archive on the UI
    /// thread (the `Db` lives here) and close the window.
    fn finish_link_import(&mut self) {
        let Some(dialog) = &self.link_dialog else {
            return;
        };
        let Some(info) = &dialog.info else {
            return;
        };
        let text = info.text().to_string();
        let source = SourceInfo {
            source_url: info.source_url(),
            handle: info.handle(),
            author: info.author_name(),
            text: text.clone(),
        };
        // A captioned post titles its items with the caption's first line;
        // otherwise the first supplied tag, then "Unnamed".
        let first_line = text.lines().next().unwrap_or("").trim();
        let title: String = first_line.chars().take(80).collect();
        let title = if title.is_empty() {
            dialog
                .tags
                .split(',')
                .map(str::trim)
                .find(|tag| !tag.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| "Unnamed".to_string())
        } else {
            title
        };
        let meta = ImportMeta {
            fandom: dialog.fandom.trim().to_string(),
            artist: dialog.artist.trim().to_string(),
            tags: dialog.tags.clone(),
            content_rating: dialog.content_rating.clone(),
            note: dialog.note.clone(),
            title,
        };
        let downloads: Vec<(Vec<u8>, String)> = dialog.downloaded.values().cloned().collect();
        // Multi-image posts become one "card pack" (a collection) instead of
        // loose items.
        let pack = downloads.len() > 1;

        let mut imported = 0usize;
        let mut duplicates = 0usize;
        let mut errors: Vec<String> = Vec::new();
        let mut pack_ids: Vec<String> = Vec::new();
        for (buffer, filename) in downloads {
            let hash = crate::remote::sha256_hex(&buffer);
            match crate::desktop_import::import_buffer(
                &mut self.db,
                &filename,
                &buffer,
                &meta,
                &source,
            ) {
                Ok(ImportOutcome::Imported) => {
                    imported += 1;
                    if pack {
                        if let Some(item) = self.db.items.iter().find(|item| item.hash == hash) {
                            pack_ids.push(item.id.clone());
                        }
                    }
                }
                Ok(ImportOutcome::Duplicate) => duplicates += 1,
                Err(err) => errors.push(err),
            }
        }
        if pack_ids.len() > 1 {
            let line: String = text
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .chars()
                .take(48)
                .collect();
            let name = if line.is_empty() {
                format!(
                    "{} · {}",
                    if source.handle.is_empty() {
                        "Link import".to_string()
                    } else {
                        format!("@{}", source.handle)
                    },
                    chrono::Local::now().format("%Y-%m-%d %H:%M")
                )
            } else {
                line
            };
            match crate::desktop_curation::create_collection(&mut self.db, &name) {
                Ok(id) => {
                    for item in self.db.items.iter_mut() {
                        if pack_ids.contains(&item.id) && !item.collectionIds.contains(&id) {
                            item.collectionIds.push(id.clone());
                        }
                    }
                }
                Err(err) => errors.push(err),
            }
        }
        if imported > 0 {
            match crate::desktop_import::save_archive(&self.db) {
                Ok(()) => self.db_revision += 1,
                Err(err) => errors.push(err),
            }
        }
        self.status = Some(format!(
            "Link import · {imported} added · {duplicates} duplicates · {} errors",
            errors.len()
        ));
        if let Some(first) = errors.first() {
            self.error = Some(first.clone());
        }
        self.link_dialog = None;
    }

    /// Native Link (Twitter/X or any URL) import window.
    fn link_window(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.link_dialog.as_mut() else {
            return;
        };
        let mut open = true;
        let mut fetch_clicked = false;
        let mut import_clicked = false;
        egui::Window::new("Link import")
            .open(&mut open)
            .collapsible(false).fade_in(true).fade_out(true)
            .resizable(true)
            .default_width(560.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("URL");
                    ui.add(
                        egui::TextEdit::singleline(&mut dialog.url)
                            .desired_width(f32::INFINITY)
                            .hint_text("https://x.com/artist/status/123"),
                    );
                });
                ui.horizontal(|ui| {
                    if ui.button("Fetch preview").clicked()
                        && !dialog.url.trim().is_empty()
                        && !dialog.loading
                    {
                        fetch_clicked = true;
                    }
                    if dialog.loading {
                        ui.spinner();
                        ui.label("Resolving…");
                    }
                    if !dialog.errors.is_empty() {
                        ui.colored_label(palette().danger, count_label(dialog.errors.len(), "error"));
                    }
                });
                if let Some(info) = &dialog.info {
                    ui.separator();
                    ui.label(
                        RichText::new(format!("{} • {}", info.platform(), info.resolver()))
                            .size(11.0)
                            .color(palette().muted_2),
                    );
                    // Show the author name prominently and keep the handle
                    // visible next to it (the handle is not the artist name).
                    let author = info.author_name();
                    let handle = info.handle();
                    if !author.is_empty() || !handle.is_empty() {
                        ui.horizontal(|ui| {
                            if !author.is_empty() {
                                ui.label(RichText::new(&author).strong().color(palette().text));
                            }
                            if !handle.is_empty() {
                                ui.label(
                                    RichText::new(format!("@{handle}"))
                                        .size(11.5)
                                        .color(palette().accent_2),
                                );
                            }
                        });
                    }
                    if !info.text().is_empty() {
                        ui.label(truncate(info.text(), 300));
                    }
                    let source = info.source_url();
                    if !source.is_empty() {
                        ui.hyperlink_to(&source, &source);
                    }
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!("{} media", info.images().len())).strong(),
                    );
                    for image in info.images() {
                        let url = image
                            .get("url")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string();
                        if url.is_empty() {
                            continue;
                        }
                        let kind = image.get("kind").and_then(Value::as_str).unwrap_or("image");
                        let mut checked = dialog.selected.contains(&url);
                        if ui
                            .checkbox(&mut checked, format!("{kind}  {}", truncate(&url, 70)))
                            .changed()
                        {
                            if checked {
                                dialog.selected.insert(url);
                            } else {
                                dialog.selected.remove(&url);
                            }
                        }
                    }
                    ui.separator();
                    ui.columns(2, |cols| {
                        field(&mut cols[0], "Series", &mut dialog.fandom);
                        field(&mut cols[1], "Artist", &mut dialog.artist);
                    });
                    field(ui, "Tags (comma separated)", &mut dialog.tags);
                    field(ui, "Note", &mut dialog.note);
                    ui.horizontal(|ui| {
                        ui.label("Content rating");
                        egui::ComboBox::from_id_salt("link_content_rating")
                            .selected_text(dialog.content_rating.clone())
                            .show_ui(ui, |ui| {
                                for option in CONTENT_RATINGS {
                                    ui.selectable_value(
                                        &mut dialog.content_rating,
                                        option.to_string(),
                                        option,
                                    );
                                }
                            });
                    });
                    ui.separator();
                    ui.horizontal(|ui| {
                        let can_import =
                            !dialog.selected.is_empty() && dialog.pending == 0 && !dialog.importing;
                        if ui
                            .add_enabled(
                                can_import,
                                egui::Button::new(
                                    RichText::new("Import selected")
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(palette().accent),
                            )
                            .clicked()
                        {
                            import_clicked = true;
                        }
                        if dialog.importing {
                            ui.spinner();
                            ui.label(format!("Downloading {}…", count_label(dialog.pending, "file")));
                        }
                        if ui.button("Clear errors").clicked() {
                            dialog.errors.clear();
                        }
                    });
                    for error in dialog.errors.iter().take(4) {
                        ui.colored_label(palette().danger, truncate(error, 160));
                    }
                }
            });
        if !open {
            self.link_dialog = None;
            return;
        }
        if fetch_clicked {
            let url = self
                .link_dialog
                .as_ref()
                .map(|dialog| dialog.url.trim().to_string())
                .unwrap_or_default();
            if let Some(dialog) = &mut self.link_dialog {
                dialog.loading = true;
                dialog.info = None;
                dialog.downloaded.clear();
                dialog.pending = 0;
                dialog.importing = false;
                dialog.errors.clear();
            }
            if !url.is_empty() {
                self.spawn_link_resolve(ctx, url);
            }
        }
        if import_clicked {
            let urls: Vec<String> = match &mut self.link_dialog {
                Some(dialog) => {
                    dialog.importing = true;
                    dialog.pending = dialog.selected.len();
                    dialog.downloaded.clear();
                    dialog.selected.iter().cloned().collect()
                }
                None => Vec::new(),
            };
            if !urls.is_empty() {
                self.spawn_link_images(ctx, urls);
            }
        }
    }

    /// Native URL download window (gallery-dl / yt-dlp).
    fn url_window(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.url_dialog.as_mut() else {
            return;
        };
        let mut open = true;
        let mut download_clicked = false;
        egui::Window::new("URL import")
            .open(&mut open)
            .collapsible(false).fade_in(true).fade_out(true)
            .resizable(true)
            .default_width(520.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("URL");
                    ui.add(
                        egui::TextEdit::singleline(&mut dialog.url)
                            .desired_width(f32::INFINITY)
                            .hint_text("https://example.com/post/123"),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label("Downloader");
                    egui::ComboBox::from_id_salt("url_tool")
                        .selected_text(dialog.tool.clone())
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut dialog.tool, "auto".to_string(), "auto");
                            for tool in &dialog.tools {
                                ui.selectable_value(&mut dialog.tool, tool.clone(), tool);
                            }
                        });
                    if dialog.tools.is_empty() {
                        ui.colored_label(
                            palette().danger,
                            "Neither gallery-dl nor yt-dlp is on PATH.",
                        );
                    } else {
                        ui.weak(format!(
                            "Will run: {}",
                            dialog.effective_tool().unwrap_or_default()
                        ));
                    }
                });
                ui.separator();
                ui.columns(2, |cols| {
                    field(&mut cols[0], "Series", &mut dialog.fandom);
                    field(&mut cols[1], "Artist", &mut dialog.artist);
                });
                field(ui, "Tags (comma separated)", &mut dialog.tags);
                field(ui, "Note", &mut dialog.note);
                ui.horizontal(|ui| {
                    ui.label("Content rating");
                    egui::ComboBox::from_id_salt("url_content_rating")
                        .selected_text(dialog.content_rating.clone())
                        .show_ui(ui, |ui| {
                            for option in CONTENT_RATINGS {
                                ui.selectable_value(
                                    &mut dialog.content_rating,
                                    option.to_string(),
                                    option,
                                );
                            }
                        });
                });
                ui.separator();
                ui.horizontal(|ui| {
                    let can_run = !dialog.running
                        && !dialog.url.trim().is_empty()
                        && dialog.effective_tool().is_some();
                    if ui
                        .add_enabled(
                            can_run,
                            egui::Button::new(
                                RichText::new("Download and import")
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .fill(palette().accent),
                        )
                        .clicked()
                    {
                        download_clicked = true;
                    }
                    if dialog.running {
                        ui.spinner();
                        ui.label("Downloading…");
                    }
                    ui.weak(
                        "Downloads to data/downloads, imports the files, then removes the temporary folder.",
                    );
                });
            });
        if !open {
            self.url_dialog = None;
            return;
        }
        if !download_clicked {
            return;
        }
        let Some(tool) = self
            .url_dialog
            .as_ref()
            .and_then(UrlDialogState::effective_tool)
        else {
            return;
        };
        let url = self
            .url_dialog
            .as_ref()
            .map(|dialog| dialog.url.trim().to_string())
            .unwrap_or_default();
        if !url.starts_with("http://") && !url.starts_with("https://") {
            self.error = Some("Only http(s) links can be downloaded".to_string());
            return;
        }
        let work_dir = paths::download_dir()
            .join(format!("{}-{}", store::file_stamp(), std::process::id()));
        if let Err(err) = std::fs::create_dir_all(&work_dir) {
            self.error = Some(err.to_string());
            return;
        }
        if let Some(dialog) = &mut self.url_dialog {
            dialog.running = true;
        }
        let tx = self.jobs_tx.clone();
        let egui_ctx = ctx.clone();
        std::thread::spawn(move || {
            let (code, tail) = run_downloader_blocking(&tool, &url, &work_dir);
            let _ = tx.send(JobResult::UrlDownloaded {
                work_dir,
                code,
                tail,
            });
            egui_ctx.request_repaint();
        });
    }

    /// Run a SauceNAO reverse-image search on the tokio runtime.
    fn spawn_sauce(
        &mut self,
        ctx: &egui::Context,
        id: String,
        file: PathBuf,
        filename: String,
        mime: String,
    ) {
        let Some(runtime) = self.runtime.clone() else {
            self.error = Some("Find source needs the async runtime".to_string());
            return;
        };
        let api_key = self.db.config.saucenaoApiKey.clone();
        let tx = self.jobs_tx.clone();
        let ctx = ctx.clone();
        self.sauce_loading = true;
        runtime.spawn(async move {
            let result = crate::remote::saucenao_lookup(&file, &filename, &mime, &api_key).await;
            let _ = tx.send(JobResult::Sauce { id, result });
            ctx.request_repaint();
        });
    }

    /// SauceNAO results for the last search.
    fn sauce_window(&mut self, ctx: &egui::Context) {
        let Some((id, value)) = self.sauce_results.clone() else {
            return;
        };
        let mut open = true;
        egui::Window::new("Find source")
            .open(&mut open)
            .collapsible(false).fade_in(true).fade_out(true)
            .resizable(true)
            .default_width(560.0)
            .show(ctx, |ui| {
                let title = self
                    .db
                    .items
                    .iter()
                    .find(|item| item.id == id)
                    .map(display_title)
                    .unwrap_or_else(|| id.clone());
                ui.label(RichText::new(title).strong());
                if let Some(message) = value.get("header").and_then(|header| header.get("message")).filter(|v| !v.is_null()) {
                    ui.colored_label(palette().danger, jsutil::js_to_string(message));
                }
                let results = value
                    .get("results")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                if results.is_empty() {
                    ui.label("No results.");
                }
                egui::ScrollArea::vertical().max_height(520.0).show(ui, |ui| {
                    for result in &results {
                        let header = result.get("header").unwrap_or(&Value::Null);
                        let data = result.get("data").unwrap_or(&Value::Null);
                        let similarity = header
                            .get("similarity")
                            .map(jsutil::js_to_string)
                            .unwrap_or_default();
                        let index = header
                            .get("index_name")
                            .map(jsutil::js_to_string)
                            .unwrap_or_default();
                        let title = data
                            .get("title")
                            .or_else(|| data.get("jp_name"))
                            .map(jsutil::js_to_string)
                            .unwrap_or_default();
                        let artist = data
                            .get("artist")
                            .or_else(|| data.get("member_name"))
                            .or_else(|| data.get("creator"))
                            .map(jsutil::js_to_string)
                            .unwrap_or_default();
                        let source = data
                            .get("source")
                            .map(jsutil::js_to_string)
                            .unwrap_or_default();
                        let ext = data
                            .get("ext_url")
                            .or_else(|| data.get("member_url"))
                            .map(jsutil::js_to_string)
                            .unwrap_or_default();
                        egui::Frame::none()
                            .fill(palette().panel)
                            .stroke(egui::Stroke::new(1.0_f32, palette().border))
                            .rounding(10.0)
                            .inner_margin(vec2(10.0, 8.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("{similarity}%"))
                                            .strong()
                                            .color(palette().accent),
                                    );
                                    ui.label(RichText::new(index).size(10.0).color(palette().muted_2));
                                });
                                if !title.is_empty() {
                                    ui.label(RichText::new(title).strong());
                                }
                                if !artist.is_empty() {
                                    ui.label(RichText::new(artist).size(11.0).color(palette().muted));
                                }
                                if !source.is_empty() {
                                    ui.hyperlink_to(&source, &source);
                                }
                                if !ext.is_empty() {
                                    ui.hyperlink_to(&ext, &ext);
                                }
                            });
                        ui.add_space(4.0);
                    }
                });
            });
        if !open {
            self.sauce_results = None;
        }
    }

    /// Privacy confirmation before anything is sent to SauceNAO (the README
    /// promise). The file is only read and uploaded after **Send**.
    fn sauce_confirm_window(&mut self, ctx: &egui::Context) {
        let Some((id, stored, filename, mime)) = self.sauce_confirm.clone() else {
            return;
        };
        let mut open = true;
        let mut send = false;
        let mut cancel = false;
        egui::Window::new("Send this file to SauceNAO?")
            .open(&mut open)
            .collapsible(false).fade_in(true).fade_out(true)
            .resizable(false)
            .default_width(430.0)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(
                        "Send this file to saucenao.com, a third-party reverse-image \
                         service, to look for its source.",
                    )
                    .size(12.5),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("File: {filename}"))
                        .size(11.0)
                        .color(palette().muted),
                );
                ui.label(
                    RichText::new(
                        "Only this file is sent. Nothing else from your archive leaves this PC.",
                    )
                    .size(11.0)
                    .color(palette().muted_2),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Send file").strong().color(Color32::WHITE),
                            )
                            .fill(palette().accent),
                        )
                        .clicked()
                    {
                        send = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
        if !open || cancel {
            self.sauce_confirm = None;
            return;
        }
        if !send {
            return;
        }
        self.sauce_confirm = None;
        let root = paths::resolve_archive_root(&self.db.config);
        match paths::from_stored_path(&root, &stored) {
            Ok(full) => self.spawn_sauce(ctx, id, full, filename, mime),
            Err(err) => self.error = Some(format!("Could not resolve the stored path: {err}")),
        }
    }

    /// Reorganize / bulk rename window backed by `desktop_files`.
    fn files_window(&mut self, ctx: &egui::Context) {
        if !self.show_files {
            return;
        }
        let mut open = self.show_files;
        egui::Window::new("Files")
            .open(&mut open)
            .collapsible(false).fade_in(true).fade_out(true)
            .resizable(true)
            .default_width(560.0)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("REORGANIZE")
                        .size(10.5)
                        .strong()
                        .color(palette().muted_2),
                );
                ui.label(
                    RichText::new("Move every media file to the current folder template.")
                        .size(12.0)
                        .color(palette().muted),
                );
                if self.reorganize_confirm {
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Move files to the new layout").color(Color32::WHITE),
                                )
                                .fill(palette().danger),
                            )
                            .clicked()
                        {
                            let report = crate::desktop_files::reorganize(&mut self.db);
                            let _ = crate::desktop_import::save_archive(&self.db);
                            self.db_revision += 1;
                            self.reorganize_confirm = false;
                            self.status = Some(format!(
                                "Reorganize · {} moved · {} unchanged · {} errors",
                                report.moved,
                                report.unchanged,
                                report.errors.len()
                            ));
                            if let Some(err) = report.errors.first() {
                                self.error = Some(err.clone());
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            self.reorganize_confirm = false;
                        }
                    });
                } else if ui.button("Reorganize files…").clicked() {
                    self.reorganize_confirm = true;
                }

                ui.separator();
                ui.label(
                    RichText::new("BULK RENAME")
                        .size(10.5)
                        .strong()
                        .color(palette().muted_2),
                );
                field(ui, "Filename template", &mut self.rename_template);
                ui.label(
                    RichText::new(
                        "Tokens: {fandom} {artist} {title} {tag} {name} {ext} {filename} {year} {date} {type} {contentRating}",
                    )
                    .size(10.0)
                    .color(palette().muted_2),
                );
                ui.horizontal(|ui| {
                    if ui.button("Preview").clicked() {
                        self.rename_rows =
                            crate::desktop_files::rename_preview(&self.db, &self.rename_template);
                    }
                    if ui.button("Apply rename").clicked() && !self.rename_rows.is_empty() {
                        let report =
                            crate::desktop_files::rename_apply(&mut self.db, &self.rename_rows);
                        let _ = crate::desktop_import::save_archive(&self.db);
                        self.db_revision += 1;
                        self.rename_rows.clear();
                        self.status = Some(format!(
                            "Renamed: {} moved, {} unchanged, {} errors",
                            report.moved,
                            report.unchanged,
                            report.errors.len()
                        ));
                        if let Some(err) = report.errors.first() {
                            self.error = Some(err.clone());
                        }
                    }
                });
                if !self.rename_rows.is_empty() {
                    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                        for row in &self.rename_rows {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&row.old_name).size(11.0).color(palette().muted));
                                ui.label(RichText::new("→").size(11.0).color(palette().muted_2));
                                ui.label(RichText::new(&row.new_name).size(11.0).color(palette().accent));
                                if let Some(error) = &row.error {
                                    ui.colored_label(palette().danger, error);
                                }
                            });
                        }
                    });
                }
            });
        self.show_files = open;
    }

    fn windows(&mut self, ctx: &egui::Context) {
        self.settings_window(ctx);
        self.import_window(ctx);
        self.link_window(ctx);
        self.url_window(ctx);
        self.sauce_window(ctx);
        self.sauce_confirm_window(ctx);
        self.files_window(ctx);

        if self.show_duplicates {
            let mut open = self.show_duplicates;
            let groups = self.duplicate_groups.clone();
            let phash_pending = self.phash_pending;
            let mut clicked_id: Option<String> = None;
            let mut scan_clicked = false;
            egui::Window::new("Duplicates")
                .open(&mut open)
                .collapsible(false).fade_in(true).fade_out(true)
                .resizable(true)
                .default_width(520.0)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        if ui.button("Fingerprint missing images").clicked() {
                            scan_clicked = true;
                        }
                        if phash_pending > 0 {
                            ui.spinner();
                            ui.label(format!("{phash_pending} images left"));
                        }
                    });
                    ui.separator();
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
                                            .color(palette().accent_text),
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
            if scan_clicked {
                self.start_phash_scan(ctx);
            }
        }
    }
}

impl eframe::App for DesktopApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.ui(ctx);
    }
}

/// Launch the native window. Called from `main()`.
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
            // The creator runs on the calling thread, inside main's Tokio
            // runtime, so network jobs can be spawned from the GUI.
            let runtime = tokio::runtime::Handle::try_current().ok();
            Ok(Box::new(DesktopApp::new(runtime)))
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
                let color = if active { palette().accent_text } else { palette().muted };
                ui.label(RichText::new(label).size(13.5).color(color));
                if let Some(count) = count {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(count.to_string()).size(10.0).color(palette().muted_2));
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
                .color(palette().muted_2),
        );
        if let Some(trailing) = trailing {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(trailing).size(12.0).color(palette().muted_2));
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
            palette().accent_2_alpha(22)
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
                        .color(if active { palette().accent_2 } else { palette().muted }),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(count.to_string()).size(10.0).color(palette().muted_2));
                });
            });
        })
        .response;
    response.interact(egui::Sense::click()).clicked()
}

fn footer_link(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add(
        egui::Button::new(RichText::new(label).size(13.0).color(palette().muted))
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
            .color(palette().muted_2),
    );
}

fn chip(ui: &mut egui::Ui, label: &str) -> bool {
    let response = egui::Frame::none()
        .fill(accent_bg(36))
        .stroke(egui::Stroke::new(
            1.0_f32,
            accent_bg(90),
        ))
        .rounding(20.0)
        .inner_margin(vec2(10.0, 3.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(label).size(12.0).color(palette().accent_text));
                ui.label(RichText::new("×").size(14.0).color(palette().accent_text));
            });
        })
        .response;
    response.interact(egui::Sense::click()).clicked()
}

fn mini_tag(ui: &mut egui::Ui, tag: &str) {
    egui::Frame::none()
        .fill(palette().panel_2)
        .rounding(9.0)
        .inner_margin(vec2(8.0, 4.0))
        .show(ui, |ui| {
            ui.label(RichText::new(truncate(tag_name(tag), 18)).size(11.0).color(palette().muted));
        });
}

/// Only the label is stripped; the stored/searched string keeps its prefix.
fn tag_name(tag: &str) -> &str {
    tag.split_once(':').map(|(_, name)| name).unwrap_or(tag)
}

fn section_title(ui: &mut egui::Ui, text: &str) {
    ui.add_space(10.0);
    ui.label(
        RichText::new(text)
            .size(10.5)
            .strong()
            .color(palette().muted_2),
    );
    ui.add_space(2.0);
}

fn field(ui: &mut egui::Ui, label: &str, value: &mut String) {
    ui.add_space(5.0);
    ui.label(
        RichText::new(label.to_uppercase())
            .size(10.0)
            .strong()
            .color(palette().muted),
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
                    .color(if on { Color32::WHITE } else { palette().muted }),
            )
            .fill(if on { rating_color(option) } else { palette().bg })
            .stroke(egui::Stroke::new(1.0_f32, palette().border));
            if ui.add(button).clicked() {
                *value = option.to_string();
            }
        }
    });
}

/* ------------------------------------------------------------------ */
/* Helpers                                                             */
/* ------------------------------------------------------------------ */

/// Tag-category colors from the README: artist pink, copyright purple,
/// character green, general blue. These are semantic and LOCKED: the palette
/// carries the same values in both themes, so switching never changes them.
fn category_color(category: &str) -> egui::Color32 {
    let p = palette();
    match category {
        "artist" => p.cat_artist,
        "copyright" => p.cat_copyright,
        "character" => p.cat_character,
        _ => p.cat_general,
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
                .rounding(20.0)
                .inner_margin(vec2(11.0, 5.0))
                .show(ui, |ui| {
                    ui.label(RichText::new(tag_name(tag)).size(12.5).color(color));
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

/// Short local time for the transient status line ("last scan", "saved at").
fn clock_label() -> String {
    chrono::Local::now().format("%H:%M").to_string()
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

/// `cmd /C start "" "<path>"` opens the file with its default application.
#[cfg(target_os = "windows")]
fn open_with_default_app(full: &Path) -> Result<(), String> {
    std::process::Command::new("cmd")
        .args(["/C", "start", "", &full.to_string_lossy()])
        .spawn()
        .map(|_| ())
        .map_err(|err| err.to_string())
}

#[cfg(not(target_os = "windows"))]
fn open_with_default_app(_full: &Path) -> Result<(), String> {
    Err("Open is only supported on Windows".to_string())
}

/// URLSearchParams-style encoding for a single query value.
fn form_encode(value: &str) -> String {
    url::form_urlencoded::byte_serialize(value.as_bytes()).collect()
}

/// Decode bytes with the same hard limits as the server's thumbnail pass.
fn decode_bytes_limited(bytes: &[u8]) -> Option<image::DynamicImage> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(20_000);
    limits.max_image_height = Some(20_000);
    limits.max_alloc = Some(512 * 1024 * 1024);
    reader.limits(limits);
    reader.decode().ok()
}

/// Decode an image file into an egui texture (used for thumbs and wiki images).
fn decode_image(
    ctx: &egui::Context,
    path: &Path,
    label: &str,
) -> Option<egui::TextureHandle> {
    let bytes = std::fs::read(path).ok()?;
    let decoded = decode_bytes_limited(&bytes)?.to_rgba8();
    let size = [decoded.width() as usize, decoded.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, decoded.as_flat_samples().as_slice());
    Some(ctx.load_texture(
        label.to_string(),
        color,
        egui::TextureOptions::LINEAR,
    ))
}

/// Decode a full-size media file for the details preview, downscaled to at
/// most 1200 px on the long edge so a huge scan cannot eat the GPU memory.
fn decode_preview(ctx: &egui::Context, path: &Path, label: &str) -> Option<egui::TextureHandle> {
    let bytes = std::fs::read(path).ok()?;
    let decoded = decode_bytes_limited(&bytes)?.to_rgba8();
    let (width, height) = decoded.dimensions();
    let max = 1200.0_f32;
    let scale = (max / width as f32).min(max / height as f32).min(1.0);
    let resized = if scale < 1.0 {
        let target_w = (width as f32 * scale).max(1.0) as u32;
        let target_h = (height as f32 * scale).max(1.0) as u32;
        image::imageops::resize(
            &decoded,
            target_w,
            target_h,
            image::imageops::FilterType::Triangle,
        )
    } else {
        decoded
    };
    let size = [resized.width() as usize, resized.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, resized.as_flat_samples().as_slice());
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

/// True when a downloader answers `--version` on PATH.
fn downloader_available(tool: &str) -> bool {
    std::process::Command::new(tool)
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

/// Run the downloader to completion and return (exit code, short log tail).
/// Same arguments as the server's URL import.
fn run_downloader_blocking(tool: &str, url: &str, cwd: &Path) -> (Option<i32>, String) {
    let args: Vec<&str> = if tool == "yt-dlp" {
        vec!["--write-info-json", "--no-playlist", url]
    } else {
        vec!["--write-metadata", url]
    };
    match std::process::Command::new(tool)
        .args(&args)
        .current_dir(cwd)
        .output()
    {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);
            (
                output.status.code(),
                log_tail(&format!("{stdout}\n{stderr}")),
            )
        }
        Err(err) => (None, err.to_string()),
    }
}

/// Last three non-empty log lines, joined and capped like the server's tail.
fn log_tail(text: &str) -> String {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let start = lines.len().saturating_sub(3);
    truncate(&lines[start..].join(" | "), 400)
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
