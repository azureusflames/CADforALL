//! Orientation-preserving projection of a plane onto a coordinate plane.

use cad_core::{DVec2, DVec3};

/// Drops the dominant axis of a normal; counter-clockwise triangles (seen from
/// the normal side) stay counter-clockwise in 2D.
#[derive(Clone, Copy, Debug)]
pub struct Proj2 {
    i: usize,
    j: usize,
}

impl Proj2 {
    pub fn from_normal(n: DVec3) -> Proj2 {
        let a = n.abs();
        let k = if a.x >= a.y && a.x >= a.z {
            0
        } else if a.y >= a.z {
            1
        } else {
            2
        };
        let (i, j) = ((k + 1) % 3, (k + 2) % 3);
        if n[k] < 0.0 { Proj2 { i: j, j: i } } else { Proj2 { i, j } }
    }
    #[inline]
    pub fn apply(&self, p: DVec3) -> DVec2 {
        DVec2::new(p[self.i], p[self.j])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_core::cross2;

    #[test]
    fn keeps_orientation() {
        for n in [DVec3::X, DVec3::NEG_X, DVec3::Y, DVec3::NEG_Y, DVec3::Z, DVec3::NEG_Z] {
            let u = cad_core::any_perpendicular(n);
            let v = n.cross(u);
            let p = Proj2::from_normal(n);
            let (a, b, c) = (p.apply(DVec3::ZERO), p.apply(u), p.apply(v));
            assert!(cross2(b - a, c - a) > 0.0, "{n:?}");
        }
    }
}
