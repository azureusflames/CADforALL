//! Unit suffix table and default-unit conversion factors.

use crate::context::DocUnits;
use crate::dimension::Dim;

/// A unit suffix usable after a number (`10mm`, `2 in`, `30°`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnitDef {
    /// Canonical spelling.
    pub name: &'static str,
    pub dim: Dim,
    /// Internal units (mm or rad) per one of this unit.
    pub factor: f64,
}

const fn len(name: &'static str, factor: f64) -> UnitDef {
    UnitDef { name, dim: Dim::LENGTH, factor }
}
const fn ang(name: &'static str, factor: f64) -> UnitDef {
    UnitDef { name, dim: Dim::ANGLE, factor }
}

/// Look up a unit by any accepted spelling (case-sensitive).
pub fn lookup_unit(s: &str) -> Option<UnitDef> {
    Some(match s {
        "mm" | "millimeter" | "millimeters" | "millimetre" | "millimetres" => len("mm", 1.0),
        "cm" | "centimeter" | "centimeters" | "centimetre" | "centimetres" => len("cm", 10.0),
        "m" | "meter" | "meters" | "metre" | "metres" => len("m", 1000.0),
        "um" | "µm" | "micron" | "microns" => len("um", 0.001),
        "in" | "inch" | "inches" | "\"" => len("in", 25.4),
        "ft" | "foot" | "feet" | "'" => len("ft", 304.8),
        "yd" | "yard" | "yards" => len("yd", 914.4),
        "deg" | "degree" | "degrees" | "°" => ang("deg", std::f64::consts::PI / 180.0),
        "rad" | "radian" | "radians" => ang("rad", 1.0),
        _ => return None,
    })
}

/// True if `s` is a unit spelling (such names cannot be variables).
pub fn is_unit_name(s: &str) -> bool {
    lookup_unit(s).is_some()
}

/// Internal units per one *document default* unit of dimension `dim`
/// (e.g. 25.4 for length with inches; 25.4² for area).
pub fn default_factor(dim: Dim, units: DocUnits) -> f64 {
    let l = units.length.to_mm().powi(dim.length as i32);
    let a = units.angle.to_internal(1.0).powi(dim.angle as i32);
    l * a
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_core::{AngleUnit, LengthUnit};

    #[test]
    fn lookup() {
        assert_eq!(lookup_unit("inches").unwrap().factor, 25.4);
        assert_eq!(lookup_unit("\"").unwrap().name, "in");
        assert_eq!(lookup_unit("°").unwrap().dim, Dim::ANGLE);
        assert!(lookup_unit("MM").is_none());
    }

    #[test]
    fn factors() {
        let u = DocUnits::new(LengthUnit::Inch, AngleUnit::Degree);
        assert_eq!(default_factor(Dim::LENGTH, u), 25.4);
        assert!((default_factor(Dim::AREA, u) - 645.16).abs() < 1e-9);
        assert!((default_factor(Dim::ANGLE, u) - 1f64.to_radians()).abs() < 1e-15);
        assert_eq!(default_factor(Dim::UNITLESS, u), 1.0);
    }
}
