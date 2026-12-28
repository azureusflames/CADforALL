//! Physical dimensions (Length^n · Angle^m) and dimensioned quantities.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Dimension of a value as exponents of length and angle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub struct Dim {
    pub length: i8,
    pub angle: i8,
}

impl Dim {
    pub const UNITLESS: Dim = Dim::new(0, 0);
    pub const LENGTH: Dim = Dim::new(1, 0);
    pub const AREA: Dim = Dim::new(2, 0);
    pub const VOLUME: Dim = Dim::new(3, 0);
    pub const ANGLE: Dim = Dim::new(0, 1);

    pub const fn new(length: i8, angle: i8) -> Self {
        Dim { length, angle }
    }

    pub fn is_unitless(self) -> bool {
        self == Dim::UNITLESS
    }

    /// Product of two dimensions (`None` on exponent overflow).
    pub fn checked_mul(self, o: Dim) -> Option<Dim> {
        Some(Dim::new(self.length.checked_add(o.length)?, self.angle.checked_add(o.angle)?))
    }

    /// Quotient of two dimensions (`None` on exponent overflow).
    pub fn checked_div(self, o: Dim) -> Option<Dim> {
        Some(Dim::new(self.length.checked_sub(o.length)?, self.angle.checked_sub(o.angle)?))
    }

    /// Raise to a real power; only valid when the resulting exponents are integers.
    pub fn pow(self, n: f64) -> Option<Dim> {
        if !n.is_finite() {
            return None;
        }
        let exp = |e: i8| -> Option<i8> {
            let r = e as f64 * n;
            let ri = r.round();
            if (r - ri).abs() > 1e-9 || ri.abs() > i8::MAX as f64 {
                None
            } else {
                Some(ri as i8)
            }
        };
        Some(Dim::new(exp(self.length)?, exp(self.angle)?))
    }

    /// Square root; only valid when all exponents are even.
    pub fn sqrt(self) -> Option<Dim> {
        self.pow(0.5)
    }
}

impl fmt::Display for Dim {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let named = match (self.length, self.angle) {
            (0, 0) => Some("unitless"),
            (1, 0) => Some("length"),
            (2, 0) => Some("area"),
            (3, 0) => Some("volume"),
            (0, 1) => Some("angle"),
            _ => None,
        };
        if let Some(n) = named {
            return f.write_str(n);
        }
        let mut parts = Vec::new();
        for (name, e) in [("length", self.length), ("angle", self.angle)] {
            match e {
                0 => {}
                1 => parts.push(name.to_string()),
                _ => parts.push(format!("{name}^{e}")),
            }
        }
        f.write_str(&parts.join("*"))
    }
}

/// A value in internal units (mm, radians) together with its dimension.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Quantity {
    pub value: f64,
    pub dim: Dim,
}

impl Quantity {
    pub const fn new(value: f64, dim: Dim) -> Self {
        Quantity { value, dim }
    }
    pub const fn unitless(value: f64) -> Self {
        Self::new(value, Dim::UNITLESS)
    }
    pub const fn length_mm(mm: f64) -> Self {
        Self::new(mm, Dim::LENGTH)
    }
    pub const fn angle_rad(rad: f64) -> Self {
        Self::new(rad, Dim::ANGLE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic() {
        assert_eq!(Dim::LENGTH.checked_mul(Dim::LENGTH), Some(Dim::AREA));
        assert_eq!(Dim::AREA.checked_div(Dim::LENGTH), Some(Dim::LENGTH));
        assert_eq!(Dim::LENGTH.pow(3.0), Some(Dim::VOLUME));
        assert_eq!(Dim::AREA.sqrt(), Some(Dim::LENGTH));
        assert_eq!(Dim::LENGTH.sqrt(), None);
        assert_eq!(Dim::new(127, 0).checked_mul(Dim::LENGTH), None);
    }

    #[test]
    fn display() {
        assert_eq!(Dim::LENGTH.to_string(), "length");
        assert_eq!(Dim::UNITLESS.to_string(), "unitless");
        assert_eq!(Dim::new(-1, 0).to_string(), "length^-1");
        assert_eq!(Dim::new(1, 1).to_string(), "length*angle");
    }
}
