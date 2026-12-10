//! Dimension values: display formatting and expression input via cad-expr.

use crate::settings::units::UnitSettings;
use cad_expr::{format_value, DocUnits, Dim, ErrorKind, EvalContext, Quantity};
use cad_sketch::{Constraint, ConstraintKind};
use std::collections::BTreeMap;

pub fn doc_units(u: &UnitSettings) -> DocUnits {
    DocUnits::new(u.length, u.angle)
}

pub fn dim_of(k: &ConstraintKind) -> Dim {
    if k.is_angular() { Dim::ANGLE } else { Dim::LENGTH }
}

/// Display text of a value of kind `k` ("12.5 mm", "R 4 mm", "Ø 8 mm", "45 deg").
pub fn format_dim(k: &ConstraintKind, value: f64, u: &UnitSettings) -> String {
    let decimals = if k.is_angular() { u.angle_decimals } else { u.length_decimals };
    let v = format_value(value, dim_of(k), doc_units(u), decimals);
    match k {
        ConstraintKind::Radius { .. } => format!("R {v}"),
        ConstraintKind::Diameter { .. } => format!("Ø {v}"),
        _ => v,
    }
}

/// Text shown on a dimension: value, in parentheses when driven.
pub fn dimension_text(c: &Constraint, u: &UnitSettings) -> String {
    let Some(d) = &c.dimension else { return String::new() };
    let t = format_dim(&c.kind, d.value, u);
    if d.driven { format!("({t})") } else { t }
}

/// Expression text for a freshly placed dimension (full precision, document units).
pub fn initial_expr(k: &ConstraintKind, value: f64, u: &UnitSettings) -> String {
    format_value(value, dim_of(k), doc_units(u), 6)
}

/// Result of parsing typed dimension input.
#[derive(Clone, Debug, PartialEq)]
pub enum ParsedValue {
    /// Constant (or resolvable) expression with its value.
    Value(f64),
    /// Valid expression referencing variables the editor cannot resolve:
    /// keep the expression, the model evaluates it at regeneration.
    Deferred,
}

/// Parse dimension input for kind `k`.
pub fn parse_dim(text: &str, k: &ConstraintKind, u: &UnitSettings, vars: &BTreeMap<String, Quantity>) -> Result<ParsedValue, String> {
    let ctx = EvalContext::with_vars(doc_units(u), vars);
    match cad_expr::evaluate(text, &ctx, dim_of(k)) {
        Ok(v) if !v.is_finite() => Err("not a finite number".into()),
        Ok(v) if v < 0.0 && !k.is_angular() => Err("must not be negative".into()),
        Ok(v) => Ok(ParsedValue::Value(v)),
        Err(e) if matches!(e.kind, ErrorKind::UnknownVariable(_)) => Ok(ParsedValue::Deferred),
        Err(e) => Err(e.to_string()),
    }
}

/// Parse a tool-option length ("5", "2 in", "#w/4") into mm.
pub fn parse_length(text: &str, u: &UnitSettings, vars: &BTreeMap<String, Quantity>) -> Result<f64, String> {
    cad_expr::evaluate(text, &EvalContext::with_vars(doc_units(u), vars), Dim::LENGTH).map_err(|e| e.to_string())
}

/// Parse a tool-option angle into radians.
pub fn parse_angle(text: &str, u: &UnitSettings, vars: &BTreeMap<String, Quantity>) -> Result<f64, String> {
    cad_expr::evaluate(text, &EvalContext::with_vars(doc_units(u), vars), Dim::ANGLE).map_err(|e| e.to_string())
}
