//! Scalar measurements of mates (angle / distance) from two world frames.

use crate::frame::Frame;
use crate::mate::{MateKind, ValueKind};

/// Wrap an angle into (-π, π].
pub fn wrap_angle(a: f64) -> f64 {
    let t = std::f64::consts::TAU;
    let w = (a + std::f64::consts::PI).rem_euclid(t) - std::f64::consts::PI;
    if w <= -std::f64::consts::PI { w + t } else { w }
}

/// Signed angle from B's x axis to A's x axis, about B's z axis.
pub fn angle(a: &Frame, b: &Frame) -> f64 {
    let s = b.x.cross(a.x).dot(b.z);
    let c = b.x.dot(a.x);
    s.atan2(c)
}

/// Translation of A's origin along the mate's sliding axis.
pub fn distance(kind: MateKind, a: &Frame, b: &Frame) -> f64 {
    let d = a.origin - b.origin;
    match kind {
        MateKind::PinSlot => d.dot(b.x),
        _ => d.dot(b.z),
    }
}

/// Primary value (radians or mm) of a mate, if it has one.
pub fn primary_value(kind: MateKind, a: &Frame, b: &Frame) -> Option<f64> {
    match kind.primary_value()? {
        ValueKind::Angle => Some(angle(a, b)),
        ValueKind::Distance => Some(distance(kind, a, b)),
    }
}
