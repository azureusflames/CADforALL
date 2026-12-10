//! Dimension style and value formatting.

use cad_core::{AngleUnit, LengthUnit};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DimStyle {
    pub length_unit: LengthUnit,
    pub length_precision: usize,
    pub angle_unit: AngleUnit,
    pub angle_precision: usize,
    /// Sheet mm.
    pub text_height: f64,
    pub arrow_length: f64,
    pub arrow_width: f64,
    /// Gap between the feature and the start of an extension line.
    pub extension_gap: f64,
    /// Extension past the dimension line.
    pub extension_overshoot: f64,
    /// Append the unit suffix (e.g. "mm").
    pub show_units: bool,
}

impl Default for DimStyle {
    fn default() -> Self {
        DimStyle {
            length_unit: LengthUnit::Millimeter,
            length_precision: 2,
            angle_unit: AngleUnit::Degree,
            angle_precision: 1,
            text_height: 3.5,
            arrow_length: 3.0,
            arrow_width: 1.0,
            extension_gap: 1.0,
            extension_overshoot: 2.0,
            show_units: false,
        }
    }
}

impl DimStyle {
    /// Format a length given in mm.
    pub fn length(&self, mm: f64) -> String {
        let v = self.length_unit.from_internal(mm);
        let s = format!("{:.*}", self.length_precision, v);
        if self.show_units { format!("{s} {}", self.length_unit.suffix()) } else { s }
    }
    /// Format an angle given in radians.
    pub fn angle(&self, rad: f64) -> String {
        let v = self.angle_unit.from_internal(rad);
        match self.angle_unit {
            AngleUnit::Degree => format!("{:.*}\u{b0}", self.angle_precision, v),
            AngleUnit::Radian => format!("{:.*} rad", self.angle_precision, v),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inches() {
        let s = DimStyle { length_unit: LengthUnit::Inch, length_precision: 3, show_units: true, ..Default::default() };
        assert_eq!(s.length(25.4), "1.000 in");
    }
}
