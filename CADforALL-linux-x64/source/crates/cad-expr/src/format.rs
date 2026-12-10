//! Formatting internal values for display in document units.

use crate::context::DocUnits;
use crate::dimension::{Dim, Quantity};
use crate::units::default_factor;
use cad_core::{AngleUnit, LengthUnit};

/// Format a number with at most `precision` decimals, trimming trailing zeros.
pub fn format_number(v: f64, precision: usize) -> String {
    if !v.is_finite() {
        return v.to_string();
    }
    let mut s = format!("{v:.precision$}");
    if s.contains('.') {
        s.truncate(s.trim_end_matches('0').trim_end_matches('.').len());
    }
    if s == "-0" { "0".into() } else { s }
}

fn unit_part(suffix: &str, power: i8) -> Option<String> {
    match power {
        0 => None,
        1 => Some(suffix.to_string()),
        p => Some(format!("{suffix}^{p}")),
    }
}

/// Unit label for `dim` in document units: "mm", "in^2", "deg", "" (unitless).
pub fn unit_label(dim: Dim, units: DocUnits) -> String {
    [unit_part(units.length.suffix(), dim.length), unit_part(units.angle.suffix(), dim.angle)]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("*")
}

/// Format an internal value (mm / rad based) of dimension `dim`, e.g. "12.5 mm".
pub fn format_value(value_internal: f64, dim: Dim, units: DocUnits, precision: usize) -> String {
    let n = format_number(value_internal / default_factor(dim, units), precision);
    let label = unit_label(dim, units);
    if label.is_empty() { n } else { format!("{n} {label}") }
}

/// Format a [`Quantity`].
pub fn format_quantity(q: Quantity, units: DocUnits, precision: usize) -> String {
    format_value(q.value, q.dim, units, precision)
}

/// Format a length in mm using `unit`.
pub fn format_length(mm: f64, unit: LengthUnit, precision: usize) -> String {
    format!("{} {}", format_number(unit.from_internal(mm), precision), unit.suffix())
}

/// Format an angle in radians using `unit`.
pub fn format_angle(rad: f64, unit: AngleUnit, precision: usize) -> String {
    format!("{} {}", format_number(unit.from_internal(rad), precision), unit.suffix())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert_eq!(format_number(12.5, 3), "12.5");
        assert_eq!(format_number(12.0, 3), "12");
        assert_eq!(format_number(-0.0001, 2), "0");
        assert_eq!(format_number(1234.5678, 2), "1234.57");
        assert_eq!(format_number(100.0, 0), "100");
    }

    #[test]
    fn values() {
        let mm = DocUnits::default();
        let inch = DocUnits::new(LengthUnit::Inch, AngleUnit::Radian);
        assert_eq!(format_value(12.5, Dim::LENGTH, mm, 3), "12.5 mm");
        assert_eq!(format_value(25.4, Dim::LENGTH, inch, 3), "1 in");
        assert_eq!(format_value(645.16, Dim::AREA, inch, 3), "1 in^2");
        assert_eq!(format_value(std::f64::consts::FRAC_PI_4, Dim::ANGLE, mm, 2), "45 deg");
        assert_eq!(format_value(0.5, Dim::ANGLE, inch, 2), "0.5 rad");
        assert_eq!(format_value(3.0, Dim::UNITLESS, mm, 2), "3");
        assert_eq!(format_value(2.0, Dim::new(-1, 0), mm, 2), "2 mm^-1");
    }

    #[test]
    fn helpers() {
        assert_eq!(format_length(304.8, LengthUnit::Foot, 2), "1 ft");
        assert_eq!(format_angle(std::f64::consts::PI, AngleUnit::Degree, 1), "180 deg");
    }
}
