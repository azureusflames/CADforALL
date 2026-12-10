//! Worm geometry: the axial (rack-like) tooth profile of the worm thread and
//! the worm-wheel throat.

use super::types::GearSpec;
use crate::build::helix::AxialProfile;
use std::f64::consts::PI;

/// Axial profile of a straight-flanked (ZA) worm over one axial pitch:
/// radial position vs axial position, tooth centred on x = 0.
pub fn worm_axial_profile(s: &GearSpec) -> AxialProfile {
    let m = s.module;
    let r1 = s.worm_pitch_diameter() / 2.0;
    let p = PI * m;
    let (ha, hf) = (s.addendum * m, s.dedendum * m);
    let ta = s.pressure_angle.tan();
    let w0 = p / 4.0 - s.backlash / 4.0;
    let crest = (w0 - ha * ta).max(0.0);
    let root = (w0 + hf * ta).min(p / 2.0);
    AxialProfile {
        period: p,
        points: vec![
            (-p / 2.0, r1 - hf),
            (-root, r1 - hf),
            (-crest, r1 + ha),
            (crest, r1 + ha),
            (root, r1 - hf),
            (p / 2.0, r1 - hf),
        ],
    }
}

/// Centre distance of a worm and its wheel.
pub fn worm_center_distance(s: &GearSpec) -> f64 {
    (s.worm_pitch_diameter() + s.module * s.teeth as f64) / 2.0
}

/// Throat radius of the wheel tip torus (measured from the worm axis):
/// the wheel tip must clear the worm root by the bottom clearance.
pub fn throat_torus_radius(s: &GearSpec) -> f64 {
    s.worm_pitch_diameter() / 2.0 - s.addendum * s.module
}

/// Largest wheel radius allowed at axial position `z` (relative to the
/// wheel mid plane) by the throat.
pub fn throat_limit(s: &GearSpec, z: f64) -> f64 {
    let a = worm_center_distance(s);
    let rt = throat_torus_radius(s);
    if z.abs() >= rt {
        return f64::INFINITY;
    }
    a - (rt * rt - z * z).sqrt()
}
