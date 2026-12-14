//! In-memory mirror of everything that is persisted.

use crate::models::{Collection, Config, Item, WikiEntry};

/// The archive records loaded from disk and owned directly by the desktop UI.
#[derive(Debug, Default)]
pub struct Db {
    pub items: Vec<Item>,
    pub collections: Vec<Collection>,
    pub wiki: Vec<WikiEntry>,
    pub config: Config,
}
