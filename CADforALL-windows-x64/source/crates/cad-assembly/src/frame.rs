//! Orthonormal right-handed coordinate frame (origin + x + z, y = z × x).

use cad_core::{any_perpendicular, DMat4, DQuat, DVec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub origin: DVec3,
    /// Primary (mate) axis.
    pub z: DVec3,
    /// Secondary axis, perpendicular to `z`.
    pub x: DVec3,
}

impl Default for Frame {
    fn default() -> Self {
        Frame { origin: DVec3::ZERO, z: DVec3::Z, x: DVec3::X }
    }
}

impl Frame {
    /// Build from origin, z axis and an x hint (projected perpendicular to z).
    pub fn new(origin: DVec3, z: DVec3, x_hint: DVec3) -> Frame {
        let z = z.normalize();
        let mut x = x_hint - z * x_hint.dot(z);
        if x.length_squared() < 1e-18 {
            x = any_perpendicular(z);
        }
        Frame { origin, z, x: x.normalize() }
    }
    pub fn y(&self) -> DVec3 {
        self.z.cross(self.x)
    }
    /// Local → world matrix (columns x, y, z, origin).
    pub fn to_matrix(&self) -> DMat4 {
        DMat4::from_cols(self.x.extend(0.0), self.y().extend(0.0), self.z.extend(0.0), self.origin.extend(1.0))
    }
    pub fn from_matrix(m: &DMat4) -> Frame {
        Frame::new(m.w_axis.truncate(), m.z_axis.truncate(), m.x_axis.truncate())
    }
    /// Apply a rigid transform.
    pub fn transformed(&self, m: &DMat4) -> Frame {
        Frame {
            origin: m.transform_point3(self.origin),
            z: m.transform_vector3(self.z).normalize(),
            x: m.transform_vector3(self.x).normalize(),
        }
    }
    /// Rotate about the frame's own z axis.
    pub fn rotated_about_z(&self, angle: f64) -> Frame {
        let q = DQuat::from_axis_angle(self.z, angle);
        Frame { x: q * self.x, ..*self }
    }
    /// Rotate 180° about the frame's own x axis (z and y reversed).
    pub fn flipped(&self) -> Frame {
        Frame { z: -self.z, ..*self }
    }
    pub fn translated_along_z(&self, d: f64) -> Frame {
        Frame { origin: self.origin + self.z * d, ..*self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matrix_roundtrip() {
        let f = Frame::new(DVec3::new(1.0, 2.0, 3.0), DVec3::new(0.0, 1.0, 1.0), DVec3::X);
        let g = Frame::from_matrix(&f.to_matrix());
        assert!((f.origin - g.origin).length() < 1e-12);
        assert!((f.z - g.z).length() < 1e-12 && (f.x - g.x).length() < 1e-12);
        assert!((f.y().dot(f.z)).abs() < 1e-12);
    }
}
