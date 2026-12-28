//! Planes (local 2D coordinate frames) and axes.

use crate::math::{any_perpendicular, DMat4, DVec2, DVec3};
use serde::{Deserialize, Serialize};

/// An oriented plane with an orthonormal in-plane frame.
/// `normal = x_dir × y_dir`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plane {
    pub origin: DVec3,
    pub x_dir: DVec3,
    pub y_dir: DVec3,
    pub normal: DVec3,
}

impl Plane {
    pub const XY: Plane = Plane { origin: DVec3::ZERO, x_dir: DVec3::X, y_dir: DVec3::Y, normal: DVec3::Z };
    pub const YZ: Plane = Plane { origin: DVec3::ZERO, x_dir: DVec3::Y, y_dir: DVec3::Z, normal: DVec3::X };
    /// "Front" plane: X right, Z up, normal -Y (looking from front).
    pub const XZ: Plane = Plane { origin: DVec3::ZERO, x_dir: DVec3::X, y_dir: DVec3::Z, normal: DVec3::NEG_Y };

    /// Build from origin + normal + preferred x direction (projected into the plane).
    pub fn new(origin: DVec3, normal: DVec3, x_hint: DVec3) -> Plane {
        let (x, y, n) = crate::math::orthonormal_basis_with_hint(normal, x_hint);
        Plane { origin, x_dir: x, y_dir: y, normal: n }
    }

    pub fn from_normal(origin: DVec3, normal: DVec3) -> Plane {
        Plane::new(origin, normal, any_perpendicular(normal))
    }

    #[inline]
    pub fn to_world(&self, p: DVec2) -> DVec3 {
        self.origin + self.x_dir * p.x + self.y_dir * p.y
    }
    #[inline]
    pub fn to_local(&self, p: DVec3) -> DVec2 {
        let d = p - self.origin;
        DVec2::new(d.dot(self.x_dir), d.dot(self.y_dir))
    }
    #[inline]
    pub fn signed_distance(&self, p: DVec3) -> f64 {
        (p - self.origin).dot(self.normal)
    }
    pub fn project(&self, p: DVec3) -> DVec3 {
        p - self.normal * self.signed_distance(p)
    }
    pub fn offset(&self, d: f64) -> Plane {
        Plane { origin: self.origin + self.normal * d, ..*self }
    }
    pub fn flipped(&self) -> Plane {
        Plane { origin: self.origin, x_dir: self.x_dir, y_dir: -self.y_dir, normal: -self.normal }
    }
    /// Matrix mapping local (x, y, z=normal) to world.
    pub fn to_matrix(&self) -> DMat4 {
        DMat4::from_cols(
            self.x_dir.extend(0.0),
            self.y_dir.extend(0.0),
            self.normal.extend(0.0),
            self.origin.extend(1.0),
        )
    }
    pub fn transformed(&self, m: &DMat4) -> Plane {
        let o = m.transform_point3(self.origin);
        let x = m.transform_vector3(self.x_dir).normalize();
        let c0 = m.x_axis.truncate();
        let c1 = m.y_axis.truncate();
        let c2 = m.z_axis.truncate();
        let det = c0.dot(c1.cross(c2));
        let n = if det.abs() > 1e-18 {
            let cof = c1.cross(c2) * self.normal.x + c2.cross(c0) * self.normal.y + c0.cross(c1) * self.normal.z;
            (cof * det.signum()).normalize()
        } else {
            m.transform_vector3(self.normal).normalize()
        };
        Plane::new(o, n, x)
    }
}

#[cfg(test)]
mod frame_tests {
    use super::*;

    #[test]
    fn transformed_preserves_orthogonality_under_non_uniform_scale_and_mirror() {
        let p = Plane::new(DVec3::new(1.0, 2.0, 3.0), DVec3::new(1.0, 1.0, 1.0), DVec3::X);
        let scale = DMat4::from_scale(DVec3::new(2.0, 0.5, 4.0));
        let ps = p.transformed(&scale);
        let tx = scale.transform_vector3(p.x_dir);
        let ty = scale.transform_vector3(p.y_dir);
        assert!(ps.normal.dot(tx).abs() < 1e-12);
        assert!(ps.normal.dot(ty).abs() < 1e-12);

        // Mirror across YZ flips +X normal to -X.
        let mirror_x = DMat4::from_scale(DVec3::new(-1.0, 1.0, 1.0));
        let pm = Plane::YZ.transformed(&mirror_x);
        assert!((pm.normal - DVec3::NEG_X).length() < 1e-12);
    }
}

/// A directed infinite line.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Axis {
    pub origin: DVec3,
    pub dir: DVec3,
}

impl Axis {
    pub const X: Axis = Axis { origin: DVec3::ZERO, dir: DVec3::X };
    pub const Y: Axis = Axis { origin: DVec3::ZERO, dir: DVec3::Y };
    pub const Z: Axis = Axis { origin: DVec3::ZERO, dir: DVec3::Z };

    pub fn new(origin: DVec3, dir: DVec3) -> Axis {
        Axis { origin, dir: dir.normalize() }
    }
    pub fn closest_point(&self, p: DVec3) -> DVec3 {
        self.origin + self.dir * (p - self.origin).dot(self.dir)
    }
    pub fn distance(&self, p: DVec3) -> f64 {
        (p - self.closest_point(p)).length()
    }
    /// Rotation matrix about this axis by `angle` radians.
    pub fn rotation(&self, angle: f64) -> DMat4 {
        DMat4::from_translation(self.origin)
            * DMat4::from_axis_angle(self.dir, angle)
            * DMat4::from_translation(-self.origin)
    }
}
