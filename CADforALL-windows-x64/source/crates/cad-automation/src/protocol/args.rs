//! Small argument types shared by many commands.

use serde::{Deserialize, Serialize};

/// A quantity: an expression string (`"10 mm"`, `"#w/2"`, `"30 deg"`) or a bare
/// number (interpreted in the document's default units).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Qty {
    Num(f64),
    Text(String),
}

impl Qty {
    /// The expression text stored in feature definitions.
    pub fn expr(&self) -> String {
        match self {
            Qty::Num(v) => format!("{v}"),
            Qty::Text(s) => s.trim().to_string(),
        }
    }

    /// Convert directly into a [`cad_model::Expr`].
    pub fn to_expr(&self) -> cad_model::Expr {
        cad_model::Expr::new(self.expr())
    }

    /// Convert an optional [`Qty`] into a [`cad_model::Expr`] (empty when `None`).
    pub fn opt_expr(q: &Option<Self>) -> cad_model::Expr {
        q.as_ref().map(Self::to_expr).unwrap_or_default()
    }
}

impl From<&str> for Qty {
    fn from(s: &str) -> Self {
        Qty::Text(s.into())
    }
}

/// A feature: numeric id, `"F12"`, or its (unique) name like `"Extrude 1"`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FeatureRef {
    Id(u64),
    Name(String),
}

/// A body: numeric id, `"body:12"`, `"B12"`, or its name like `"Part 1"`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum BodyRef {
    Id(u64),
    Name(String),
}

/// A sketch entity reference inside sketch commands: an index into the
/// command's `entities` list (or a raw id in `add_sketch_constraint`), or a
/// string like `"2.center"`, `"0.side1"`, `"id:17"`, `"origin"`, `"x_axis"`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum EntRef {
    Index(u64),
    Text(String),
}

/// One value or a list of values.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum OneOrMany<T> {
    One(T),
    Many(Vec<T>),
}

impl<T: Clone> OneOrMany<T> {
    pub fn to_vec(&self) -> Vec<T> {
        match self {
            OneOrMany::One(t) => vec![t.clone()],
            OneOrMany::Many(v) => v.clone(),
        }
    }
}

pub type P2 = [f64; 2];
pub type P3 = [f64; 3];
