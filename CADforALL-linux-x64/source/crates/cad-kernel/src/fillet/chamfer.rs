//! Chamfers: planar cuts (or cones along circular edges).

use super::{apply_edge_tools, Profile};
use crate::error::{invalid, KResult};
use crate::solid::Solid;
use cad_core::{EdgeTag, Role};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ChamferSpec {
    /// Equal distance on both faces.
    Equal(f64),
    /// Distance on the left face, distance on the right face (left = the
    /// face whose boundary runs along the edge's point order).
    TwoDistances(f64, f64),
    /// Distance on the left face and angle (radians) measured from it.
    DistanceAngle(f64, f64),
}

/// Two-distance chamfer (`d1 == d2` gives an equal-distance chamfer).
pub fn chamfer(s: &Solid, feature: u64, edges: &[EdgeTag], d1: f64, d2: f64) -> KResult<Solid> {
    chamfer_with(s, feature, edges, ChamferSpec::TwoDistances(d1, d2))
}

pub fn chamfer_with(s: &Solid, feature: u64, edges: &[EdgeTag], spec: ChamferSpec) -> KResult<Solid> {
    match spec {
        ChamferSpec::Equal(d) if d > 0.0 => apply_edge_tools(s, feature, edges, Role::Chamfer, &|_, _| Profile::Flat(d, d), 1.0),
        ChamferSpec::TwoDistances(a, b) if a > 0.0 && b > 0.0 => {
            apply_edge_tools(s, feature, edges, Role::Chamfer, &|_, _| Profile::Flat(a, b), 1.0)
        }
        ChamferSpec::DistanceAngle(d, ang) if d > 0.0 && ang > 0.0 && ang < std::f64::consts::PI => {
            apply_edge_tools(s, feature, edges, Role::Chamfer, &|c, _| {
                // Sine rule in the triangle (edge, left point, right point).
                let alpha = c.stations[0].angle();
                let d2 = d * ang.sin() / (alpha + ang).sin().max(1e-9);
                Profile::Flat(d, d2)
            }, 1.0)
        }
        _ => invalid("chamfer distances / angle must be positive"),
    }
}
