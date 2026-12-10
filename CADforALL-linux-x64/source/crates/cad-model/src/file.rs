//! Native file format `.cadfa`: UTF-8 JSON with a format version header.
//! Plain JSON keeps documents diffable and future-proof; imported meshes are
//! stored inline so a project is a single self-contained file.

use crate::document::{Document, FORMAT_VERSION};
use std::path::Path;

pub const EXTENSION: &str = "cadfa";

#[derive(Debug, thiserror::Error)]
pub enum FileError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid project file: {0}")]
    Parse(#[from] serde_json::Error),
    #[error("file was written by a newer CADforALL (format {0}, supported {FORMAT_VERSION})")]
    TooNew(u32),
}

pub fn to_string(doc: &Document) -> Result<String, FileError> {
    Ok(serde_json::to_string_pretty(doc)?)
}

pub fn from_str(s: &str) -> Result<Document, FileError> {
    let v: serde_json::Value = serde_json::from_str(s)?;
    let ver = v.get("format_version").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
    if ver > FORMAT_VERSION {
        return Err(FileError::TooNew(ver));
    }
    Ok(serde_json::from_value(v)?)
}

/// Save atomically (write temp file then rename).
pub fn save(doc: &Document, path: &Path) -> Result<(), FileError> {
    let s = to_string(doc)?;
    let tmp = path.with_extension("cadfa.tmp");
    std::fs::write(&tmp, s)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

pub fn load(path: &Path) -> Result<Document, FileError> {
    from_str(&std::fs::read_to_string(path)?)
}
