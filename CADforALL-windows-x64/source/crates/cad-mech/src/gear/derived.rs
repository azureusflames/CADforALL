//! Derived gear values and pair helpers.

use super::involute::{inv, inv_inverse};
use super::types::{GearSpec, GearType};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Values derived from a [`GearSpec`] (mm / rad). For internal gears
/// `outside_diameter` is the (inner) tip diameter and `root_diameter` the
/// (outer) root diameter. Racks report 0 for diameters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GearDims {
    pub transverse_module: f64,
    pub transverse_pressure_angle: f64,
    pub pitch_diameter: f64,
    pub base_diameter: f64,
    pub outside_diameter: f64,
    pub root_diameter: f64,
    /// Circular pitch on the reference circle (transverse).
    pub circular_pitch: f64,
    /// Base pitch (transverse).
    pub base_pitch: f64,
    /// Transverse tooth thickness on the reference circle (incl. backlash).
    pub tooth_thickness: f64,
    /// Whole depth (tip to root).
    pub whole_depth: f64,
    /// Axial lead of the helix (0 for straight teeth).
    pub lead: f64,
    /// Worm lead angle / bevel pitch cone angle (0 otherwise).
    pub cone_or_lead_angle: f64,
    /// True when the basic rack undercuts the tooth root.
    pub undercut: bool,
}

impl GearDims {
    pub fn of(s: &GearSpec) -> GearDims {
        let beta = s.effective_helix();
        let mt = s.module / beta.cos();
        let at = (s.pressure_angle.tan() / beta.cos()).atan();
        let m = s.module;
        let x = s.profile_shift;
        let mut d = GearDims {
            transverse_module: mt,
            transverse_pressure_angle: at,
            circular_pitch: PI * mt,
            base_pitch: PI * mt * at.cos(),
            whole_depth: (s.addendum + s.dedendum) * m,
            ..Default::default()
        };
        let z = s.teeth as f64;
        match s.kind {
            GearType::Rack => {
                d.tooth_thickness = PI * mt / 2.0 - s.backlash / 2.0;
                d.lead = 0.0;
            }
            GearType::Worm => {
                let d1 = s.worm_pitch_diameter();
                d.transverse_module = m;
                d.transverse_pressure_angle = s.pressure_angle;
                d.pitch_diameter = d1;
                d.base_diameter = 0.0;
                d.outside_diameter = d1 + 2.0 * s.addendum * m;
                d.root_diameter = d1 - 2.0 * s.dedendum * m;
                d.circular_pitch = PI * m;
                d.base_pitch = PI * m * s.pressure_angle.cos();
                d.tooth_thickness = PI * m / 2.0 - s.backlash / 2.0;
                d.lead = PI * m * s.starts.max(1) as f64;
                d.cone_or_lead_angle = s.worm_lead_angle();
            }
            _ => {
                let dp = mt * z;
                d.pitch_diameter = dp;
                d.base_diameter = dp * at.cos();
                d.tooth_thickness = mt * (PI / 2.0 + 2.0 * x * s.pressure_angle.tan()) - s.backlash / 2.0;
                if s.kind == GearType::Internal {
                    d.outside_diameter = dp - 2.0 * m * (s.addendum + x);
                    d.root_diameter = dp + 2.0 * m * (s.dedendum - x);
                } else {
                    d.outside_diameter = dp + 2.0 * m * (s.addendum + x);
                    d.root_diameter = dp - 2.0 * m * (s.dedendum - x);
                    d.undercut = x < s.addendum - z * at.sin().powi(2) / 2.0 / beta.cos() - 1e-9;
                }
                d.lead = if beta.abs() > 1e-12 { PI * dp / beta.tan().abs() } else { 0.0 };
                if s.kind == GearType::Bevel {
                    d.cone_or_lead_angle = super::bevel::pitch_cone_angle(s);
                    d.lead = 0.0;
                }
                if s.kind == GearType::WormWheel {
                    d.cone_or_lead_angle = s.worm_lead_angle();
                }
            }
        }
        d
    }
}

/// Minimum profile shift that avoids undercut for `teeth` (standard rack).
pub fn min_profile_shift(teeth: usize, pressure_angle: f64, addendum: f64) -> f64 {
    addendum - teeth as f64 * pressure_angle.sin().powi(2) / 2.0
}

/// Operating centre distance of two external gears (transverse module
/// `mt`, transverse pressure angle `alpha`) with profile shifts.
pub fn center_distance(mt: f64, z1: usize, z2: usize, alpha: f64, x1: f64, x2: f64) -> f64 {
    let (z1, z2) = (z1 as f64, z2 as f64);
    let a0 = mt * (z1 + z2) / 2.0;
    if (x1 + x2).abs() < 1e-12 {
        return a0;
    }
    let aw = inv_inverse(2.0 * alpha.tan() * (x1 + x2) / (z1 + z2) + inv(alpha));
    a0 * alpha.cos() / aw.cos()
}

/// Transverse contact ratio of two external gears given their tip and base
/// diameters, the operating centre distance and the transverse module /
/// pressure angle (base pitch = π m cos α).
pub fn contact_ratio(g1: &GearDims, g2: &GearDims, center: f64) -> f64 {
    let (ra1, rb1) = (g1.outside_diameter / 2.0, g1.base_diameter / 2.0);
    let (ra2, rb2) = (g2.outside_diameter / 2.0, g2.base_diameter / 2.0);
    let alpha_w = ((rb1 + rb2) / center).clamp(-1.0, 1.0).acos();
    let path = (ra1 * ra1 - rb1 * rb1).sqrt() + (ra2 * ra2 - rb2 * rb2).sqrt() - center * alpha_w.sin();
    path / g1.base_pitch
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spur(z: usize) -> GearSpec {
        GearSpec { teeth: z, ..GearSpec::default() }
    }

    #[test]
    fn textbook_spur_m2_z20() {
        let d = GearDims::of(&spur(20));
        assert!((d.pitch_diameter - 40.0).abs() < 1e-12);
        assert!((d.outside_diameter - 44.0).abs() < 1e-12);
        assert!((d.root_diameter - 35.0).abs() < 1e-12);
        assert!((d.base_diameter - 37.5877).abs() < 1e-4);
        assert!((d.circular_pitch - 2.0 * PI).abs() < 1e-12);
        assert!(!d.undercut);
        assert!(GearDims::of(&spur(12)).undercut);
    }

    #[test]
    fn contact_ratio_20_40() {
        let (g1, g2) = (GearDims::of(&spur(20)), GearDims::of(&spur(40)));
        let a = center_distance(2.0, 20, 40, 20f64.to_radians(), 0.0, 0.0);
        assert!((a - 60.0).abs() < 1e-12);
        let e = contact_ratio(&g1, &g2, a);
        // [√(22²−18.794²) + √(42²−37.588²) − 60 sin20°] / (2π cos20°) = 1.635
        assert!((e - 1.635).abs() < 0.002, "{e}");
    }

    #[test]
    fn shifted_center_distance() {
        // z 10 + 20, x1 = 0.5, x2 = 0: inv αw = 2 tan20 · 0.5/30 + inv20.
        let a = center_distance(1.0, 10, 20, 20f64.to_radians(), 0.5, 0.0);
        assert!(a > 15.0 && a < 15.5, "{a}");
        assert!((min_profile_shift(12, 20f64.to_radians(), 1.0) - 0.2984).abs() < 1e-3);
    }

    #[test]
    fn helical_transverse_values() {
        let s = GearSpec { kind: GearType::Helical, teeth: 20, helix_angle: 15f64.to_radians(), ..GearSpec::default() };
        let d = GearDims::of(&s);
        assert!((d.pitch_diameter - 40.0 / 15f64.to_radians().cos()).abs() < 1e-9);
        assert!(d.lead > 0.0);
    }
}
