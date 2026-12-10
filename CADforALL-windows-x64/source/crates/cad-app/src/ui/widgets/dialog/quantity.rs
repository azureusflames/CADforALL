//! Unit-aware expression evaluation for dialog number fields, backed by
//! `cad-expr` (`10`, `1 in + 3 mm`, `#width / 2`, `45 deg`). Bare numbers take
//! the display units; `#name` refers to document variables.

use crate::settings::units::UnitSettings;
use cad_expr::{Dim, DocUnits, EvalContext, Quantity};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuantityKind {
    Length,
    Angle,
    Count,
    Scalar,
}

impl QuantityKind {
    pub fn dim(self) -> Dim {
        match self {
            Self::Length => Dim::LENGTH,
            Self::Angle => Dim::ANGLE,
            Self::Count | Self::Scalar => Dim::UNITLESS,
        }
    }
}

/// Evaluated document variables (name without `#` → value).
pub type Variables = BTreeMap<String, Quantity>;

/// Parse into internal units (mm / rad) without variables.
pub fn parse_quantity(s: &str, kind: QuantityKind, units: &UnitSettings) -> Result<f64, String> {
    parse_quantity_with(s, kind, units, &Variables::new())
}

/// Parse into internal units (mm / rad) with document variables.
pub fn parse_quantity_with(s: &str, kind: QuantityKind, units: &UnitSettings, vars: &Variables) -> Result<f64, String> {
    if s.trim().is_empty() {
        return Err("Enter a value".into());
    }
    let ctx = EvalContext::with_vars(DocUnits::new(units.length, units.angle), vars);
    let v = cad_expr::evaluate(s, &ctx, kind.dim()).map_err(|e| e.to_string())?;
    if !v.is_finite() {
        return Err("Not a finite number".into());
    }
    if kind == QuantityKind::Count && (v < 0.0 || v.fract().abs() > 1e-9) {
        return Err("Must be a whole number".into());
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_expr::Quantity;

    fn len(s: &str) -> Result<f64, String> {
        parse_quantity(s, QuantityKind::Length, &UnitSettings::default())
    }

    #[test]
    fn lengths() {
        assert_eq!(len("10").unwrap(), 10.0);
        assert!((len("1 in + 3 mm").unwrap() - 28.4).abs() < 1e-9);
        assert!((len("2*5 cm").unwrap() - 100.0).abs() < 1e-9);
        assert!((len("10mm / 4").unwrap() - 2.5).abs() < 1e-9);
        assert!(len("10 parsecs").is_err());
        assert!(len("1/0").is_err());
        assert!(len("").is_err());
        assert!(len("45 deg").is_err());
    }

    #[test]
    fn angles_counts_and_variables() {
        let u = UnitSettings::default();
        assert!((parse_quantity("90", QuantityKind::Angle, &u).unwrap() - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        assert!((parse_quantity("1 rad", QuantityKind::Angle, &u).unwrap() - 1.0).abs() < 1e-12);
        assert_eq!(parse_quantity("4", QuantityKind::Count, &u).unwrap(), 4.0);
        assert!(parse_quantity("2.5", QuantityKind::Count, &u).is_err());
        let mut vars = Variables::new();
        vars.insert("w".into(), Quantity::new(20.0, Dim::LENGTH));
        assert!((parse_quantity_with("#w / 2", QuantityKind::Length, &u, &vars).unwrap() - 10.0).abs() < 1e-12);
        assert!(parse_quantity("#w", QuantityKind::Length, &u).is_err());
    }
}
