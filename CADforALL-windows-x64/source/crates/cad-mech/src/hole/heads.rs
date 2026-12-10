//! Counterbore and countersink sizes for common screw heads.
//!
//! Metric:
//! * Socket head cap screw ISO 4762 — counterbore Ø per DIN 974-1 (row for
//!   ISO 4762), depth = head height k + clearance (M6: Ø11 × 6.5).
//! * Button head ISO 7380 — counterbore Ø ≈ dk + 1, depth k + 0.4.
//! * Cheese head ISO 1207 — counterbore Ø per DIN 974-1, depth k + 0.4.
//! * Countersunk socket head ISO 10642 (90°) — countersink Ø per ISO 15065
//!   (M6: Ø12.4).
//!
//! Inch (ASME B18.3): socket head cap screws (counterbore) and flat
//! countersunk socket head screws (82°).

use serde::{Deserialize, Serialize};

/// The screw a counterbore / countersink is sized for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ScrewHead {
    /// ISO 4762 / ASME B18.3 socket head cap screw.
    #[default]
    SocketHead,
    /// ISO 7380 button head.
    ButtonHead,
    /// ISO 1207 slotted cheese head.
    CheeseHead,
    /// ISO 10642 countersunk (90°) / ASME B18.3 flat head (82°).
    Countersunk,
}

impl ScrewHead {
    pub const ALL: [ScrewHead; 4] = [ScrewHead::SocketHead, ScrewHead::ButtonHead, ScrewHead::CheeseHead, ScrewHead::Countersunk];
    pub fn label(self) -> &'static str {
        match self {
            ScrewHead::SocketHead => "Socket head cap screw (ISO 4762)",
            ScrewHead::ButtonHead => "Button head (ISO 7380)",
            ScrewHead::CheeseHead => "Cheese head (ISO 1207)",
            ScrewHead::Countersunk => "Countersunk (ISO 10642)",
        }
    }
    pub fn keyword(self) -> &'static str {
        match self {
            ScrewHead::SocketHead => "socket_head",
            ScrewHead::ButtonHead => "button_head",
            ScrewHead::CheeseHead => "cheese_head",
            ScrewHead::Countersunk => "countersunk",
        }
    }
    pub fn from_keyword(s: &str) -> Option<ScrewHead> {
        match s.trim().to_ascii_lowercase().replace([' ', '-'], "_").as_str() {
            "socket_head" | "socket" | "shcs" | "iso4762" | "iso_4762" | "cap_screw" => Some(ScrewHead::SocketHead),
            "button_head" | "button" | "iso7380" | "iso_7380" => Some(ScrewHead::ButtonHead),
            "cheese_head" | "cheese" | "iso1207" | "iso_1207" => Some(ScrewHead::CheeseHead),
            "countersunk" | "flat_head" | "flat" | "iso10642" | "iso_10642" => Some(ScrewHead::Countersunk),
            _ => None,
        }
    }
}

/// Counterbore diameter and depth (mm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Counterbore {
    pub diameter: f64,
    pub depth: f64,
}

/// Countersink diameter at the surface (mm) and included angle (radians).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Countersink {
    pub diameter: f64,
    pub angle: f64,
}

/// ISO 4762: (d, counterbore Ø (DIN 974-1), counterbore depth).
const SOCKET_METRIC: [(f64, f64, f64); 19] = [
    (1.6, 3.5, 1.8),
    (2.0, 4.4, 2.3),
    (2.5, 5.5, 2.8),
    (3.0, 6.5, 3.3),
    (3.5, 7.0, 3.8),
    (4.0, 8.0, 4.4),
    (5.0, 10.0, 5.4),
    (6.0, 11.0, 6.5),
    (8.0, 15.0, 8.6),
    (10.0, 18.0, 10.8),
    (12.0, 20.0, 13.0),
    (14.0, 24.0, 15.0),
    (16.0, 26.0, 17.5),
    (18.0, 30.0, 19.5),
    (20.0, 33.0, 21.5),
    (22.0, 36.0, 23.5),
    (24.0, 40.0, 25.5),
    (27.0, 46.0, 28.5),
    (30.0, 50.0, 32.0),
];

/// ISO 7380: (d, head Ø dk, head height k). M2 / M2.5 are manufacturer
/// sizes (not in ISO 7380-1), as in cad-parts' table.
const BUTTON_METRIC: [(f64, f64, f64); 10] =
    [(2.0, 3.5, 1.3), (2.5, 4.5, 1.5), (3.0, 5.7, 1.65), (4.0, 7.6, 2.2), (5.0, 9.5, 2.75), (6.0, 10.5, 3.3), (8.0, 14.0, 4.4), (10.0, 17.5, 5.5), (12.0, 21.0, 6.6), (16.0, 28.0, 8.8)];

/// ISO 1207: (d, counterbore Ø (DIN 974-1), head height k).
const CHEESE_METRIC: [(f64, f64, f64); 9] =
    [(1.6, 3.5, 1.1), (2.0, 4.4, 1.4), (2.5, 5.5, 1.8), (3.0, 6.0, 2.0), (4.0, 8.0, 2.6), (5.0, 10.0, 3.3), (6.0, 11.0, 3.9), (8.0, 15.0, 5.0), (10.0, 18.0, 6.0)];

/// ISO 15065 countersink Ø for ISO 10642 screws: (d, Ø).
const CSK_METRIC: [(f64, f64); 13] = [
    (1.6, 3.7),
    (2.0, 4.6),
    (2.5, 5.7),
    (3.0, 6.5),
    (3.5, 7.6),
    (4.0, 8.6),
    (5.0, 10.4),
    (6.0, 12.4),
    (8.0, 16.4),
    (10.0, 20.4),
    (12.0, 24.4),
    (16.0, 32.4),
    (20.0, 40.4),
];

/// ASME B18.3 socket head: (d, counterbore Ø, counterbore depth) in inches.
const SOCKET_INCH: [(f64, f64, f64); 15] = [
    (0.112, 0.219, 0.125),
    (0.125, 0.250, 0.141),
    (0.138, 0.281, 0.156),
    (0.164, 0.312, 0.188),
    (0.190, 0.375, 0.203),
    (0.250, 0.438, 0.266),
    (0.3125, 0.531, 0.328),
    (0.375, 0.625, 0.391),
    (0.4375, 0.719, 0.453),
    (0.500, 0.812, 0.516),
    (0.5625, 0.906, 0.578),
    (0.625, 1.000, 0.641),
    (0.750, 1.188, 0.766),
    (0.875, 1.375, 0.891),
    (1.000, 1.625, 1.016),
];

/// ASME B18.3 flat countersunk socket head (82°): (d, countersink Ø) in inches.
const CSK_INCH: [(f64, f64); 13] = [
    (0.112, 0.255),
    (0.138, 0.307),
    (0.164, 0.359),
    (0.190, 0.411),
    (0.250, 0.531),
    (0.3125, 0.656),
    (0.375, 0.781),
    (0.4375, 0.844),
    (0.500, 0.938),
    (0.625, 1.188),
    (0.750, 1.438),
    (0.875, 1.688),
    (1.000, 1.938),
];

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.02
}

/// Counterbore (mm) for `head` on a screw of nominal diameter `nominal`
/// (mm). None when the head is countersunk or the size is not tabulated.
pub fn counterbore(head: ScrewHead, nominal: f64, inch: bool) -> Option<Counterbore> {
    if inch {
        return match head {
            ScrewHead::Countersunk => None,
            // Inch tables only cover socket heads; others use the same row.
            _ => SOCKET_INCH.iter().find(|r| near(r.0 * 25.4, nominal)).map(|r| Counterbore { diameter: r.1 * 25.4, depth: r.2 * 25.4 }),
        };
    }
    match head {
        ScrewHead::SocketHead => SOCKET_METRIC.iter().find(|r| near(r.0, nominal)).map(|r| Counterbore { diameter: r.1, depth: r.2 }),
        ScrewHead::ButtonHead => BUTTON_METRIC
            .iter()
            .find(|r| near(r.0, nominal))
            .map(|r| Counterbore { diameter: (r.1 + 1.0).ceil_half(), depth: r.2 + 0.4 }),
        ScrewHead::CheeseHead => CHEESE_METRIC.iter().find(|r| near(r.0, nominal)).map(|r| Counterbore { diameter: r.1, depth: r.2 + 0.4 }),
        ScrewHead::Countersunk => None,
    }
}

/// Countersink (mm, radians) for countersunk screws of nominal diameter
/// `nominal` (mm): ISO 15065 90° or ASME B18.3 82°.
pub fn countersink(nominal: f64, inch: bool) -> Option<Countersink> {
    if inch {
        CSK_INCH.iter().find(|r| near(r.0 * 25.4, nominal)).map(|r| Countersink { diameter: r.1 * 25.4, angle: 82f64.to_radians() })
    } else {
        CSK_METRIC.iter().find(|r| near(r.0, nominal)).map(|r| Countersink { diameter: r.1, angle: 90f64.to_radians() })
    }
}

trait CeilHalf {
    fn ceil_half(self) -> f64;
}

impl CeilHalf for f64 {
    /// Round up to the next 0.5 mm.
    fn ceil_half(self) -> f64 {
        (self * 2.0 - 1e-9).ceil() / 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn socket_head_m6() {
        let c = counterbore(ScrewHead::SocketHead, 6.0, false).unwrap();
        assert_eq!((c.diameter, c.depth), (11.0, 6.5));
        assert!(counterbore(ScrewHead::Countersunk, 6.0, false).is_none());
    }

    #[test]
    fn button_head_rounds_up() {
        let c = counterbore(ScrewHead::ButtonHead, 6.0, false).unwrap();
        assert_eq!(c.diameter, 11.5);
        assert!((c.depth - 3.7).abs() < 1e-12);
    }

    #[test]
    fn countersinks() {
        let c = countersink(6.0, false).unwrap();
        assert_eq!(c.diameter, 12.4);
        assert!((c.angle.to_degrees() - 90.0).abs() < 1e-9);
        let i = countersink(6.35, true).unwrap();
        assert!((i.angle.to_degrees() - 82.0).abs() < 1e-9);
    }

    #[test]
    fn counterbores_clear_the_iso_273_hole() {
        for r in SOCKET_METRIC {
            let hole = crate::hole::clearance_diameter(r.0, crate::hole::FitClass::Loose, false).unwrap();
            assert!(r.1 > hole && r.2 > r.0 * 0.9, "{r:?}");
        }
    }
}
