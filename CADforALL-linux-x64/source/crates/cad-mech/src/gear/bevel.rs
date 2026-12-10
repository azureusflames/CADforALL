//! Straight bevel gears (Tredgold's back-cone approximation).
//!
//! The tooth shape on the back cone equals a spur tooth of the virtual
//! tooth count z_v = z / cos δ. Projected onto the plane perpendicular to
//! the gear axis, tangential lengths are kept and radial offsets from the
//! pitch circle shrink by cos δ. The solid is that section scaled linearly
//! toward the cone apex (every tooth line passes through the apex).

use super::types::GearSpec;
use cad_core::DVec2;

/// Pitch cone angle δ for a 90° shaft angle.
pub fn pitch_cone_angle(s: &GearSpec) -> f64 {
    let zm = if s.mate_teeth > 0 { s.mate_teeth } else { s.teeth };
    (s.teeth as f64).atan2(zm as f64)
}

/// Virtual (back-cone) tooth count.
pub fn virtual_teeth(s: &GearSpec) -> f64 {
    s.teeth as f64 / pitch_cone_angle(s).cos()
}

/// Pitch cone distance (apex to the pitch circle along the cone).
pub fn cone_distance(s: &GearSpec) -> f64 {
    s.module * s.teeth as f64 / 2.0 / pitch_cone_angle(s).sin()
}

/// Axial distance from the back face (pitch circle plane) to the apex.
pub fn apex_height(s: &GearSpec) -> f64 {
    s.module * s.teeth as f64 / 2.0 / pitch_cone_angle(s).tan()
}

/// Axial height of the toothed part for face width `b` along the cone.
pub fn axial_height(s: &GearSpec) -> f64 {
    s.face_width * pitch_cone_angle(s).cos()
}

/// Map a point of the virtual spur tooth (tooth frame, virtual pitch
/// radius `rv`) to the back-face section of the bevel gear (pitch radius `r`).
pub fn tredgold_map(p: DVec2, rv: f64, r: f64, delta: f64) -> DVec2 {
    let rho = p.length();
    let psi = p.y.atan2(p.x);
    let rr = r + (rho - rv) * delta.cos();
    let theta = psi * rho / rr;
    DVec2::new(rr * theta.cos(), rr * theta.sin())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn miter_gear_is_45_degrees() {
        let s = GearSpec { kind: super::super::GearType::Bevel, teeth: 20, ..GearSpec::default() };
        assert!((pitch_cone_angle(&s).to_degrees() - 45.0).abs() < 1e-12);
        assert!((virtual_teeth(&s) - 20.0 * 2f64.sqrt()).abs() < 1e-9);
        assert!((apex_height(&s) - 20.0).abs() < 1e-9);
        // Pitch circle maps onto itself.
        let rv = 2.0 * virtual_teeth(&s) / 2.0;
        let q = tredgold_map(DVec2::new(rv, 0.0), rv, 20.0, pitch_cone_angle(&s));
        assert!((q.length() - 20.0).abs() < 1e-12);
    }
}
