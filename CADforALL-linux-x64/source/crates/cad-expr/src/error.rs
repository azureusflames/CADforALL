//! Error types with source spans and friendly messages.

use crate::dimension::Dim;
use std::fmt;
use thiserror::Error;

/// Byte range `[start, end)` into the expression source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub const fn new(start: usize, end: usize) -> Self {
        Span { start, end }
    }
    /// Smallest span covering both.
    pub fn to(self, other: Span) -> Span {
        Span::new(self.start.min(other.start), self.end.max(other.end))
    }
}

/// What went wrong.
#[derive(Clone, Debug, PartialEq, Error)]
pub enum ErrorKind {
    #[error("the expression is empty")]
    Empty,
    #[error("unexpected character '{0}'")]
    UnexpectedChar(char),
    #[error("invalid number '{0}'")]
    InvalidNumber(String),
    #[error("unexpected {found}; expected {expected}")]
    UnexpectedToken { found: String, expected: String },
    #[error("the expression ended early; expected {0}")]
    UnexpectedEnd(String),
    #[error("unknown variable '{0}'")]
    UnknownVariable(String),
    #[error("unknown function '{0}'")]
    UnknownFunction(String),
    #[error("{func}() takes {expected} argument(s) but {found} were given")]
    ArgCount { func: String, expected: String, found: usize },
    #[error("cannot {op} {left} and {right}")]
    IncompatibleDims { op: String, left: Dim, right: Dim },
    #[error("{func}() expects {expected}, but got {found}")]
    BadArgument { func: String, expected: String, found: Dim },
    #[error("expected {expected}, but the expression is {found}")]
    WrongResultDim { expected: Dim, found: Dim },
    #[error("division by zero")]
    DivisionByZero,
    #[error("{0}")]
    Domain(String),
    #[error("the result is not a finite number")]
    NotFinite,
    #[error("depends on variable '{0}', which has an error")]
    DependencyError(String),
    #[error("circular reference: {}", .0.join(" -> "))]
    Cycle(Vec<String>),
}

/// An expression error located in the source text.
#[derive(Clone, Debug, PartialEq)]
pub struct ExprError {
    pub kind: ErrorKind,
    pub span: Span,
}

impl ExprError {
    pub fn new(kind: ErrorKind, span: Span) -> Self {
        ExprError { kind, span }
    }

    /// Human-readable message (without position).
    pub fn message(&self) -> String {
        self.kind.to_string()
    }

    /// Multi-line message with the source and a caret marker under the span.
    pub fn render(&self, src: &str) -> String {
        let clamp = |i: usize| {
            let mut i = i.min(src.len());
            while !src.is_char_boundary(i) {
                i -= 1;
            }
            i
        };
        let (s, e) = (clamp(self.span.start), clamp(self.span.end));
        let pad = src[..s].chars().count();
        let width = src[s..e.max(s)].chars().count().max(1);
        format!("{}\n  {}\n  {}{}", self.message(), src, " ".repeat(pad), "^".repeat(width))
    }
}

impl fmt::Display for ExprError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (at column {})", self.kind, self.span.start + 1)
    }
}

impl std::error::Error for ExprError {}

/// Errors from [`crate::VariableTable`] edits.
#[derive(Clone, Debug, PartialEq, Error)]
pub enum TableError {
    #[error("{0}")]
    Expr(#[from] ExprError),
    #[error("a variable named '{0}' already exists")]
    Duplicate(String),
    #[error("'{name}' is not a valid variable name: {reason}")]
    InvalidName { name: String, reason: String },
    #[error("no variable named '{0}'")]
    NotFound(String),
    #[error("circular reference: {}", .0.join(" -> "))]
    Cycle(Vec<String>),
    #[error("variable '{name}' is used by {}", .users.join(", "))]
    InUse { name: String, users: Vec<String> },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_caret() {
        let e = ExprError::new(ErrorKind::UnknownVariable("w".into()), Span::new(4, 6));
        assert_eq!(e.render("1 + #w"), "unknown variable 'w'\n  1 + #w\n      ^^");
        assert_eq!(e.to_string(), "unknown variable 'w' (at column 5)");
    }

    #[test]
    fn friendly_dims() {
        let k = ErrorKind::IncompatibleDims { op: "add".into(), left: Dim::LENGTH, right: Dim::ANGLE };
        assert_eq!(k.to_string(), "cannot add length and angle");
    }
}
