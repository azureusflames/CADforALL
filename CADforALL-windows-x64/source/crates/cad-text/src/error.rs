//! Errors of font loading and layout.

use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum TextError {
    #[error("font file not found or unreadable: {0}")]
    FontNotFound(String),
    #[error("not a valid TrueType/OpenType font: {0}")]
    BadFont(String),
    #[error("text height must be positive (got {0})")]
    BadHeight(f64),
}
