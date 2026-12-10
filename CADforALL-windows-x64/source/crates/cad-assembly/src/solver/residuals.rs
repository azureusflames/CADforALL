//! Residual equations for each mate kind. `b` is the *modified* B frame
//! (flip / reorient / offsets already applied). The number of rows per kind
//! is constant so that the residual vector layout never changes.

use crate::frame::Frame;
use crate::mate::MateKind;
use cad_core::DVec3;

fn push3(out: &mut Vec<f64>, v: DVec3) {
    out.extend_from_slice(&[v.x, v.y, v.z]);
}

/// Component of `d` perpendicular to unit vector `axis`.
fn perp(d: DVec3, axis: DVec3) -> DVec3 {
    d - axis * d.dot(axis)
}

pub fn row_count(kind: MateKind) -> usize {
    match kind {
        MateKind::Fastened | MateKind::Slider => 9,
        MateKind::Revolute | MateKind::Cylindrical => 6,
        MateKind::Planar => 4,
        MateKind::PinSlot => 5,
        MateKind::Ball | MateKind::Parallel => 3,
        MateKind::Tangent => 1,
    }
}

pub fn mate_residual(kind: MateKind, a: &Frame, b: &Frame, out: &mut Vec<f64>) {
    let d = a.origin - b.origin;
    match kind {
        MateKind::Fastened => {
            push3(out, d);
            push3(out, a.z - b.z);
            push3(out, a.x - b.x);
        }
        MateKind::Revolute => {
            push3(out, d);
            push3(out, a.z - b.z);
        }
        MateKind::Slider => {
            push3(out, perp(d, b.z));
            push3(out, a.z - b.z);
            push3(out, a.x - b.x);
        }
        MateKind::Cylindrical => {
            push3(out, perp(d, b.z));
            push3(out, a.z - b.z);
        }
        MateKind::Planar => {
            out.push(d.dot(b.z));
            push3(out, a.z - b.z);
        }
        MateKind::Ball => push3(out, d),
        MateKind::PinSlot => {
            out.push(d.dot(b.z));
            out.push(d.dot(b.y()));
            push3(out, a.z - b.z);
        }
        MateKind::Parallel => push3(out, a.z - b.z),
        MateKind::Tangent => out.push(d.dot(b.z)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn row_counts_match() {
        let a = Frame::default();
        for k in [
            MateKind::Fastened,
            MateKind::Revolute,
            MateKind::Slider,
            MateKind::Cylindrical,
            MateKind::Planar,
            MateKind::Ball,
            MateKind::PinSlot,
            MateKind::Parallel,
            MateKind::Tangent,
        ] {
            let mut v = Vec::new();
            mate_residual(k, &a, &a, &mut v);
            assert_eq!(v.len(), row_count(k));
            assert!(v.iter().all(|x| *x == 0.0));
        }
    }
}
