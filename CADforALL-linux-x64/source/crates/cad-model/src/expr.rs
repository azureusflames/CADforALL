//! Expression-valued parameters (stored as text, evaluated at regeneration).

use serde::{Deserialize, Serialize};

/// An expression string such as `"10 mm"`, `"#width / 2"` or `"45 deg"`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(transparent)]
pub struct Expr(pub String);

impl Expr {
    pub fn new(s: impl Into<String>) -> Self {
        Expr(s.into())
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for Expr {
    fn from(s: &str) -> Self {
        Expr(s.to_string())
    }
}

impl From<f64> for Expr {
    fn from(v: f64) -> Self {
        Expr(format!("{v}"))
    }
}
