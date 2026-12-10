//! Display units. Internal storage is always mm / radians.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum LengthUnit {
    #[default]
    Millimeter,
    Centimeter,
    Meter,
    Inch,
    Foot,
}

impl LengthUnit {
    pub const ALL: [LengthUnit; 5] = [Self::Millimeter, Self::Centimeter, Self::Meter, Self::Inch, Self::Foot];
    /// Millimetres per one of this unit.
    pub fn to_mm(self) -> f64 {
        match self {
            Self::Millimeter => 1.0,
            Self::Centimeter => 10.0,
            Self::Meter => 1000.0,
            Self::Inch => 25.4,
            Self::Foot => 304.8,
        }
    }
    pub fn suffix(self) -> &'static str {
        match self {
            Self::Millimeter => "mm",
            Self::Centimeter => "cm",
            Self::Meter => "m",
            Self::Inch => "in",
            Self::Foot => "ft",
        }
    }
    pub fn from_suffix(s: &str) -> Option<Self> {
        Some(match s {
            "mm" => Self::Millimeter,
            "cm" => Self::Centimeter,
            "m" => Self::Meter,
            "in" | "\"" => Self::Inch,
            "ft" | "'" => Self::Foot,
            _ => return None,
        })
    }
    pub fn from_internal(self, mm: f64) -> f64 {
        mm / self.to_mm()
    }
    pub fn to_internal(self, v: f64) -> f64 {
        v * self.to_mm()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum AngleUnit {
    #[default]
    Degree,
    Radian,
}

impl AngleUnit {
    pub const ALL: [AngleUnit; 2] = [Self::Degree, Self::Radian];
    pub fn suffix(self) -> &'static str {
        match self {
            Self::Degree => "deg",
            Self::Radian => "rad",
        }
    }
    pub fn to_internal(self, v: f64) -> f64 {
        match self {
            Self::Degree => v.to_radians(),
            Self::Radian => v,
        }
    }
    pub fn from_internal(self, rad: f64) -> f64 {
        match self {
            Self::Degree => rad.to_degrees(),
            Self::Radian => rad,
        }
    }
}
