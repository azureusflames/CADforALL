//! Display units and number formatting.

use cad_core::{AngleUnit, LengthUnit};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UnitSettings {
    pub length: LengthUnit,
    pub angle: AngleUnit,
    pub length_decimals: usize,
    pub angle_decimals: usize,
}

impl Default for UnitSettings {
    fn default() -> Self {
        Self { length: LengthUnit::Millimeter, angle: AngleUnit::Degree, length_decimals: 3, angle_decimals: 2 }
    }
}

pub fn angle_suffix(a: AngleUnit) -> &'static str {
    match a {
        AngleUnit::Degree => "deg",
        AngleUnit::Radian => "rad",
    }
}

impl UnitSettings {
    /// Format an internal length (mm) in display units.
    pub fn fmt_length(&self, mm: f64) -> String {
        format!("{:.*} {}", self.length_decimals, self.length.from_internal(mm), self.length.suffix())
    }

    /// Format an internal angle (rad) in display units.
    pub fn fmt_angle(&self, rad: f64) -> String {
        let v = match self.angle {
            AngleUnit::Degree => rad.to_degrees(),
            AngleUnit::Radian => rad,
        };
        format!("{:.*} {}", self.angle_decimals, v, angle_suffix(self.angle))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        let u = UnitSettings { length: LengthUnit::Inch, length_decimals: 2, ..Default::default() };
        assert_eq!(u.fmt_length(25.4), "1.00 in");
        assert_eq!(UnitSettings::default().fmt_angle(std::f64::consts::PI), "180.00 deg");
    }
}
