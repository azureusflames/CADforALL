//! Orthonormal placement frames (AXIS2_PLACEMENT_3D).

use cad_core::{orthonormal_basis_with_hint, DMat4, DVec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub o: DVec3,
    pub x: DVec3,
    pub y: DVec3,
    pub z: DVec3,
}

impl Frame {
    pub const WORLD: Frame = Frame { o: DVec3::ZERO, x: DVec3::X, y: DVec3::Y, z: DVec3::Z };

    /// Build from origin, axis (z) and reference direction (x, projected).
    pub fn new(o: DVec3, z: Option<DVec3>, x: Option<DVec3>) -> Frame {
        let z = z.filter(|v| v.length_squared() > 1e-24).map(|v| v.normalize()).unwrap_or(DVec3::Z);
        let hint = x.filter(|v| (*v - z * v.dot(z)).length_squared() >= 1e-20).unwrap_or_else(|| {
            if z.dot(DVec3::Z).abs() > 0.999_999 { DVec3::X } else { cad_core::any_perpendicular(z) }
        });
        let (x, y, z) = orthonormal_basis_with_hint(z, hint);
        Frame { o, x, y, z }
    }
    pub fn to_world(&self, l: DVec3) -> DVec3 {
        self.o + self.x * l.x + self.y * l.y + self.z * l.z
    }
    pub fn to_local(&self, p: DVec3) -> DVec3 {
        let d = p - self.o;
        DVec3::new(d.dot(self.x), d.dot(self.y), d.dot(self.z))
    }
    pub fn matrix(&self) -> DMat4 {
        DMat4::from_cols(self.x.extend(0.0), self.y.extend(0.0), self.z.extend(0.0), self.o.extend(1.0))
    }
}
