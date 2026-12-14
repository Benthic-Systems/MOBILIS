//! Shared error type and CSV export helper.
//!
//! The HTTP plumbing (status codes, body readers, downloads) went away with
//! the server; what remains here is used by the remote helpers and the native
//! backup/export panel.

use serde_json::Value;

use crate::jsutil::js_to_string;
use crate::models::{Item, CSV_COLUMNS};

/// Error produced by the remote helpers; carries the thrown JS-style message.
#[derive(Debug)]
pub enum AppError {
    Msg(String),
}

/// csvCell from server.js L312-315.
pub fn csv_cell(value: &Value) -> String {
    let s = match value {
        Value::Array(items) => items
            .iter()
            .map(|v| match v {
                Value::Null => String::new(),
                other => js_to_string(other),
            })
            .collect::<Vec<_>>()
            .join("; "),
        other => js_to_string(other),
    };
    if s.contains('"') || s.contains(',') || s.contains('\r') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

fn item_csv_value(item: &Item, column: &str) -> Value {
    match column {
        "id" => Value::String(item.id.clone()),
        "filename" => Value::String(item.filename.clone()),
        "path" => Value::String(item.path.clone()),
        "title" => Value::String(item.title.clone()),
        "fandom" => Value::String(item.fandom.clone()),
        "artist" => Value::String(item.artist.clone()),
        "tags" => Value::Array(item.tags.iter().map(|t| Value::String(t.clone())).collect()),
        "rating" => serde_json::Number::from_f64(item.rating)
            .map(Value::Number)
            .unwrap_or(Value::Null),
        "favorite" => Value::Bool(item.favorite),
        "contentRating" => Value::String(item.contentRating.clone()),
        "date" => Value::String(item.date.clone()),
        "addedAt" => Value::String(item.addedAt.clone()),
        "size" => Value::Number(item.size.into()),
        "width" => Value::Number(item.width.into()),
        "height" => Value::Number(item.height.into()),
        "mime" => Value::String(item.mime.clone()),
        "kind" => Value::String(item.kind.clone()),
        "sourceUrl" => Value::String(item.sourceUrl.clone()),
        "sourceHandle" => Value::String(item.sourceHandle.clone()),
        "sourceAuthor" => Value::String(item.sourceAuthor.clone()),
        "sourceText" => Value::String(item.sourceText.clone()),
        "note" => Value::String(item.note.clone()),
        "collectionIds" => Value::Array(
            item.collectionIds
                .iter()
                .map(|c| Value::String(c.clone()))
                .collect(),
        ),
        _ => Value::Null,
    }
}

/// itemsToCsv from server.js: header row plus one row per item, CRLF separated.
pub fn items_to_csv(items: &[Item]) -> String {
    let mut lines = vec![CSV_COLUMNS.join(",")];
    for item in items {
        let row = CSV_COLUMNS
            .iter()
            .map(|col| csv_cell(&item_csv_value(item, col)))
            .collect::<Vec<_>>()
            .join(",");
        lines.push(row);
    }
    lines.join("\r\n")
}
