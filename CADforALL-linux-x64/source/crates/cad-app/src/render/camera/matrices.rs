//! View/projection matrices (right-handed, depth 0..1 as wgpu expects).
//! Written locally because glam 0.34 moved these into feature-gated camera modules.

use cad_core::{DMat4, DVec3, DVec4};

pub fn look_at_rh(eye: DVec3, center: DVec3, up: DVec3) -> DMat4 {
    let f = (center - eye).normalize();
    let s = f.cross(up).normalize();
    let u = s.cross(f);
    DMat4::from_cols(
        DVec4::new(s.x, u.x, -f.x, 0.0),
        DVec4::new(s.y, u.y, -f.y, 0.0),
        DVec4::new(s.z, u.z, -f.z, 0.0),
        DVec4::new(-s.dot(eye), -u.dot(eye), f.dot(eye), 1.0),
    )
}

pub fn perspective_rh(fov_y: f64, aspect: f64, near: f64, far: f64) -> DMat4 {
    let h = 1.0 / (0.5 * fov_y).tan();
    let w = h / aspect;
    let r = far / (near - far);
    DMat4::from_cols(
        DVec4::new(w, 0.0, 0.0, 0.0),
        DVec4::new(0.0, h, 0.0, 0.0),
        DVec4::new(0.0, 0.0, r, -1.0),
        DVec4::new(0.0, 0.0, r * near, 0.0),
    )
}

pub fn orthographic_rh(l: f64, r: f64, b: f64, t: f64, near: f64, far: f64) -> DMat4 {
    let rl = 1.0 / (r - l);
    let tb = 1.0 / (t - b);
    let fnr = 1.0 / (near - far);
    DMat4::from_cols(
        DVec4::new(2.0 * rl, 0.0, 0.0, 0.0),
        DVec4::new(0.0, 2.0 * tb, 0.0, 0.0),
        DVec4::new(0.0, 0.0, fnr, 0.0),
        DVec4::new(-(r + l) * rl, -(t + b) * tb, fnr * near, 1.0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_range_zero_to_one() {
        let p = perspective_rh(1.0, 1.0, 1.0, 100.0);
        let n = p * DVec4::new(0.0, 0.0, -1.0, 1.0);
        let f = p * DVec4::new(0.0, 0.0, -100.0, 1.0);
        assert!((n.z / n.w).abs() < 1e-9 && (f.z / f.w - 1.0).abs() < 1e-9);
        let o = orthographic_rh(-1.0, 1.0, -1.0, 1.0, -5.0, 5.0);
        assert!(((o * DVec4::new(0.0, 0.0, 5.0, 1.0)).z).abs() < 1e-9);
        assert!(((o * DVec4::new(0.0, 0.0, -5.0, 1.0)).z - 1.0).abs() < 1e-9);
    }

    #[test]
    fn look_at_maps_eye_to_origin() {
        let v = look_at_rh(DVec3::new(1.0, 2.0, 3.0), DVec3::ZERO, DVec3::Z);
        assert!((v.transform_point3(DVec3::new(1.0, 2.0, 3.0))).length() < 1e-9);
        assert!(v.transform_point3(DVec3::ZERO).z < 0.0);
    }
}
