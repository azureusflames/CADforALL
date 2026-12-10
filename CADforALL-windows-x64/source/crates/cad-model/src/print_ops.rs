//! Feature builders for the print checks (GUI panel and automation share
//! them): orient parts for printing, split for the bed.

use crate::expr::Expr;
use crate::feature::{DowelDef, FeatureKind, PrintCut, SplitForPrintFeature, TransformFeature};
use crate::ids::BodyId;
use crate::refs::AxisRef;
use cad_core::DVec3;
use cad_inspect::print::bed::SplitPlane;
use cad_inspect::print::frame::{rotation_matrix, rotation_to_z};
use cad_kernel::Solid;

fn mm(v: f64) -> Expr {
    Expr::new(format!("{v:.6} mm"))
}

fn deg(v: f64) -> Expr {
    Expr::new(format!("{:.6} deg", v.to_degrees()))
}

/// Transform features that turn `bodies` so `up` points to +Z and the lowest
/// point lands on z = 0: a rotation about world X (skipped if zero), then a
/// rotation about world Y with the drop to the bed.
pub fn orient_features(bodies: &[(BodyId, &Solid)], up: DVec3) -> Vec<(FeatureKind, String)> {
    let ids: Vec<BodyId> = bodies.iter().map(|b| b.0).collect();
    if ids.is_empty() {
        return Vec::new();
    }
    let (a, b) = rotation_to_z(up);
    let m = rotation_matrix(up);
    let min_z = bodies.iter().flat_map(|(_, s)| s.mesh.positions.iter().map(|p| m.transform_point3(*p).z)).fold(f64::INFINITY, f64::min);
    let min_z = if min_z.is_finite() { min_z } else { 0.0 };
    let zero = || [mm(0.0), mm(0.0), mm(0.0)];
    let mut out = Vec::new();
    if a.abs() > 1e-12 {
        let f = TransformFeature { bodies: ids.clone(), translate: zero(), rotate: Some((AxisRef::X, deg(a))), copy: false };
        out.push((FeatureKind::Transform(f), "Orient for print (X)".to_string()));
    }
    let rotate = (b.abs() > 1e-12).then(|| (AxisRef::Y, deg(b)));
    let f = TransformFeature { bodies: ids, translate: [mm(0.0), mm(0.0), mm(-min_z)], rotate, copy: false };
    out.push((FeatureKind::Transform(f), "Orient for print".to_string()));
    out
}

/// A Split-for-print feature with the given cuts.
pub fn split_feature(bodies: Vec<BodyId>, cuts: &[SplitPlane], dowels: Option<DowelDef>) -> FeatureKind {
    let cuts = cuts.iter().map(|p| PrintCut { normal: p.normal.to_array(), offset: mm(p.offset) }).collect();
    FeatureKind::SplitForPrint(SplitForPrintFeature { bodies, cuts, dowels })
}
