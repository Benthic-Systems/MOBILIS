//! Data layer for the native Settings window (logic only; no egui code, no
//! windows opened here).
//!
//! This module is a thin, typed view over the real config model. It never
//! redefines the on-disk schema: drafts are converted to/from
//! [`crate::models::Config`] by cloning the existing config and overwriting
//! only the editable keys, so unknown keys in `config.json` (the flattened
//! `extra` map), `sourceFolders` and `tagCategories` round-trip untouched.
//!
//! Tag categories are deliberately *not* part of [`SettingsDraft`]: they are a
//! map (`Config::tagCategories`) edited by the tag-category manager, not a
//! scalar the Settings form can represent. They are left out for now and are
//! preserved verbatim when a draft is saved.
//!
//! Archive root values may be relative (resolved under the app root) or
//! absolute (another drive); [`crate::paths::resolve_archive_root`] already
//! handles both. This module only rejects an empty root.

use serde_json::Value;

use crate::jsutil::js_to_string;
use crate::models::{Config, CONTENT_RATINGS};
use crate::state::Db;
use crate::store;

/// Storage backends the application can load from and save to.
pub const VALID_BACKENDS: [&str; 2] = ["json", "sqlite"];

/// Accepted duplicate-handling values.
///
/// The backend only branches on the exact string `"skip"`; any other value
/// means "keep both". [`SettingsDraft::from_config`] therefore normalizes the
/// web UI's historical `"rename"` value to `"keep"`, and [`SettingsDraft::to_config`]
/// only ever emits these two spellings.
pub const VALID_DUPLICATE_HANDLING: [&str; 2] = ["skip", "keep"];

/// Editable settings as plain owned values, ready to be bound to native widgets.
///
/// Every field corresponds one-to-one with a key handled by `Config::apply_raw`
/// and rendered by the Settings modal in `public/app.js`:
/// `archiveRoot`, `organizeTemplate`, `defaultFandom`, `defaultArtist`,
/// `defaultContentRating`, `duplicateHandling`, `backend` and
/// `saucenaoApiKey`. `sourceFolders` and `tagCategories` stay on the base
/// config and are not exposed here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsDraft {
    /// Archive folder; relative to the app root or absolute.
    pub archive_root: String,
    /// Folder layout template using `{token}` placeholders.
    pub organize_template: String,
    /// Fallback value for the `{fandom}` token.
    pub default_fandom: String,
    /// Fallback value for the `{artist}` token.
    pub default_artist: String,
    /// One of `models::CONTENT_RATINGS` (`safe`, `suggestive`, `explicit`).
    pub default_content_rating: String,
    /// Either `skip` or `keep`.
    pub duplicate_handling: String,
    /// Either `json` or `sqlite`.
    pub backend: String,
    /// Optional SauceNAO API key; empty means anonymous search.
    pub saucenao_api_key: String,
}

impl SettingsDraft {
    /// Build an editable draft from the current config.
    ///
    /// `duplicateHandling` is a `serde_json::Value` in the on-disk schema; it is
    /// coerced with the same JS-style string conversion used by `models.rs`.
    /// Anything other than `"skip"`/`"keep"` (notably the web UI's `"rename"`)
    /// becomes `"keep"`, matching the backend, which treats only the exact
    /// string `"skip"` as duplicate skipping.
    pub fn from_config(config: &Config) -> Self {
        let duplicate_handling = match js_to_string(&config.duplicateHandling).as_str() {
            "" | "skip" => "skip".to_string(),
            "keep" => "keep".to_string(),
            _ => "keep".to_string(),
        };
        Self {
            archive_root: config.archiveRoot.clone(),
            organize_template: config.organizeTemplate.clone(),
            default_fandom: config.defaultFandom.clone(),
            default_artist: config.defaultArtist.clone(),
            default_content_rating: config.defaultContentRating.clone(),
            duplicate_handling,
            backend: config.backend.clone(),
            saucenao_api_key: config.saucenaoApiKey.clone(),
        }
    }

    /// Validate the draft and write it onto a clone of `base`.
    ///
    /// Validation is strict (unlike `PUT /api/config`, which silently falls
    /// back to defaults) so the native UI can show the error before saving:
    /// the archive root must not be empty (relative/absolute paths are both
    /// fine), the content rating must be in [`CONTENT_RATINGS`], the backend
    /// must be `json` or `sqlite`, and duplicate handling must be `skip` or
    /// `keep`. The organize template is a path template, not a filesystem
    /// path, and is accepted as-is (an empty template makes
    /// `paths::relative_path_for` use its built-in default).
    ///
    /// All fields not present in the draft (`sourceFolders`, `tagCategories`,
    /// `extra`) are inherited from `base` so no config data is lost.
    pub fn to_config(&self, base: &Config) -> Result<Config, String> {
        if self.archive_root.trim().is_empty() {
            return Err("Archive folder cannot be empty".to_string());
        }
        if !CONTENT_RATINGS.contains(&self.default_content_rating.as_str()) {
            return Err(format!(
                "Invalid default content rating '{}' (expected one of: {})",
                self.default_content_rating,
                CONTENT_RATINGS.join(", ")
            ));
        }
        if !VALID_BACKENDS.contains(&self.backend.as_str()) {
            return Err(format!(
                "Invalid storage backend '{}' (expected 'json' or 'sqlite')",
                self.backend
            ));
        }
        if !VALID_DUPLICATE_HANDLING.contains(&self.duplicate_handling.as_str()) {
            return Err(format!(
                "Invalid duplicate handling '{}' (expected 'skip' or 'keep')",
                self.duplicate_handling
            ));
        }

        let mut config = base.clone();
        config.archiveRoot = self.archive_root.clone();
        config.organizeTemplate = self.organize_template.clone();
        config.defaultFandom = self.default_fandom.clone();
        config.defaultArtist = self.default_artist.clone();
        config.defaultContentRating = self.default_content_rating.clone();
        config.duplicateHandling = Value::String(self.duplicate_handling.clone());
        config.backend = self.backend.clone();
        config.saucenaoApiKey = self.saucenao_api_key.clone();
        Ok(config)
    }
}

/// Persist a config to `config.json`.
///
/// Thin wrapper around [`store::save_config`] (atomic write, 2-space pretty
/// JSON). This only touches the config file: it does not rotate backups, write
/// archive data, or update the in-memory `Db`. The caller should apply the
/// config to state and call `AppState::mark_config_dirty` itself when saving
/// through the normal data path.
pub fn save(config: &Config) -> Result<(), String> {
    store::save_config(config)
}

/// Change only `db.config.backend` (after validating the value).
///
/// There is no explicit migration helper in `store.rs`. The existing
/// [`store::load_state`] path copies data between JSON (`data/archive.json`)
/// and SQLite (`data/archive.db`) on the *next* load: it reads the backend
/// named in the config and, when that store is empty, falls back to the other
/// one and writes the records across. (`routes_misc::config` also copies data
/// immediately, but that is an HTTP handler needing `AppState`, not usable
/// from this logic-only module.)
///
/// Consequently this function does **not** migrate anything, write the config
/// file, create the archive root, or refresh `db.items`/`collections`/`wiki`.
/// The native UI should call [`save`] to persist the choice, then tell the user
/// to restart/rescan so `store::load_state()` runs and migrates the data.
pub fn switch_backend(db: &mut Db, backend: &str) -> Result<(), String> {
    if !VALID_BACKENDS.contains(&backend) {
        return Err(format!(
            "Invalid storage backend '{}' (expected 'json' or 'sqlite')",
            backend
        ));
    }
    db.config.backend = backend.to_string();
    Ok(())
}
