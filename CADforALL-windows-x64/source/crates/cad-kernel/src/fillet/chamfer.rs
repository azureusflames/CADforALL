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
        ChamferSpec::Equal(d) if d.is_finite() && d > 0.0 => {
            apply_edge_tools(s, feature, edges, Role::Chamfer, &|_, _| Ok(Profile::Flat(d, d)), 1.0)
        }
        ChamferSpec::TwoDistances(a, b) if a.is_finite() && b.is_finite() && a > 0.0 && b > 0.0 => {
            apply_edge_tools(s, feature, edges, Role::Chamfer, &|_, _| Ok(Profile::Flat(a, b)), 1.0)
        }
        ChamferSpec::DistanceAngle(d, ang) if d.is_finite() && ang.is_finite() && d > 0.0 && ang > 0.0 && ang < std::f64::consts::PI => {
            apply_edge_tools(
                s,
                feature,
                edges,
                Role::Chamfer,
                &|_, st| {
                    // Sine rule in the cross-section triangle (edge, left point, right point).
                    let alpha = st.angle();
                    if alpha + ang >= std::f64::consts::PI - 1e-3 {
                        return invalid("chamfer angle exceeds the opening between the adjacent faces");
                    }
                    let d2 = d * ang.sin() / (alpha + ang).sin();
                    if !d2.is_finite() || d2 <= 0.0 {
                        return invalid("invalid chamfer distance / angle");
                    }
                    Ok(Profile::Flat(d, d2))
                },
                1.0,
            )
        }
        _ => invalid("chamfer distances / angle must be positive"),
    }
}
