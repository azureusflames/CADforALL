//! Error type shared by all formats.

use thiserror::Error;

pub type Result<T> = std::result::Result<T, IoError>;

#[derive(Debug, Error)]
pub enum IoError {
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
    #[error("{format} parse error: {msg}")]
    Parse { format: &'static str, msg: String },
    #[error("unsupported: {0}")]
    Unsupported(String),
    #[error("zip error: {0}")]
    Zip(String),
    #[error("xml error: {0}")]
    Xml(String),
    #[error("json error: {0}")]
    Json(String),
    #[error("unknown file format")]
    UnknownFormat,
    #[error("nothing to export")]
    Empty,
}

impl IoError {
    pub fn parse(format: &'static str, msg: impl Into<String>) -> Self {
        IoError::Parse { format, msg: msg.into() }
    }
}

impl From<zip::result::ZipError> for IoError {
    fn from(e: zip::result::ZipError) -> Self {
        IoError::Zip(e.to_string())
    }
}

impl From<quick_xml::Error> for IoError {
    fn from(e: quick_xml::Error) -> Self {
        IoError::Xml(e.to_string())
    }
}

impl From<serde_json::Error> for IoError {
    fn from(e: serde_json::Error) -> Self {
        IoError::Json(e.to_string())
    }
}
