//! ISO 10303-21 (Part 21) tokenizer and parser into an entity graph.
//!
//! The parser is tolerant: a malformed entity instance is skipped (and
//! counted in [`StepFile::errors`]) instead of aborting the whole file.

mod lexer;
mod parse;
mod value;
#[cfg(test)]
mod tests;

pub use parse::parse;
pub use value::{Entity, StepFile, Value};
