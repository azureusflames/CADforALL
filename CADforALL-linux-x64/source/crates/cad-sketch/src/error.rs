//! Error type of the sketcher.

use thiserror::Error;

#[derive(Clone, Debug, PartialEq, Error)]
pub enum SketchError {
    #[error("unknown sketch entity {0}")]
    UnknownEntity(u64),
    #[error("unknown sketch constraint {0}")]
    UnknownConstraint(u64),
    #[error("entity {id} has the wrong type (expected {expected})")]
    WrongType { id: u64, expected: &'static str },
    #[error("unsupported: {0}")]
    Unsupported(String),
    #[error("degenerate geometry: {0}")]
    Degenerate(String),
    #[error("no intersection found")]
    NoIntersection,
}

pub type SketchResult<T> = Result<T, SketchError>;
