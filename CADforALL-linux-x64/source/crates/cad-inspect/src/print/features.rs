//! Small holes and pins: cylindrical B-rep faces that wrap (almost) all the
//! way around their axis with a diameter below what prints cleanly.
//! Partial cylinders (fillets, rounded slots) are ignored.

use cad_core::{DVec3, FaceTag};
use cad_kernel::{FaceKind, Solid};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SmallKind {
    Hole,
    Pin,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SmallFeature {
    /// Index into `Solid::faces` (= mesh face id).
    pub face: usize,
    #[serde(skip)]
    pub tag: FaceTag,
    pub kind: SmallKind,
    pub diameter: f64,
}

/// Fraction of the full turn (0..1) covered by the face's triangles around
/// `axis`, and whether the face looks inward (a hole).
fn coverage(s: &Solid, face: usize, origin: DVec3, dir: DVec3) -> (f64, bool) {
    let (u, v) = {
        let h = if dir.x.abs() < 0.9 { DVec3::X } else { DVec3::Y };
        let u = (h - dir * h.dot(dir)).normalize();
        (u, dir.cross(u))
    };
    let mut bins = [false; 72];
    let mut inward = 0.0;
    for (i, &f) in s.mesh.face_ids.iter().enumerate() {
        if f as usize != face {
            continue;
        }
        let t = s.mesh.triangle(i);
        let c = (t[0] + t[1] + t[2]) / 3.0;
        let r = c - origin - dir * (c - origin).dot(dir);
        inward += r.dot((t[1] - t[0]).cross(t[2] - t[0]));
        for p in t.iter().chain(std::iter::once(&c)) {
            let q = *p - origin;
            let a = q.dot(v).atan2(q.dot(u)).rem_euclid(std::f64::consts::TAU);
            bins[((a / std::f64::consts::TAU * 72.0) as usize).min(71)] = true;
        }
    }
    (bins.iter().filter(|b| **b).count() as f64 / 72.0, inward < 0.0)
}

/// Holes narrower than `min_hole` and pins thinner than `min_pin` (diameters, mm).
pub fn small_features(s: &Solid, min_hole: f64, min_pin: f64) -> Vec<SmallFeature> {
    let mut out = Vec::new();
    for (i, f) in s.faces.iter().enumerate() {
        let Some(info) = cad_kernel::face_info(s, f.tag) else { continue };
        let FaceKind::Cylinder { axis, radius } = info.kind else { continue };
        let d = radius * 2.0;
        if d >= min_hole.max(min_pin) {
            continue;
        }
        let (cov, hole) = coverage(s, i, axis.origin, axis.dir);
        if cov < 0.75 {
            continue;
        }
        let (kind, limit) = if hole { (SmallKind::Hole, min_hole) } else { (SmallKind::Pin, min_pin) };
        if d < limit {
            out.push(SmallFeature { face: i, tag: f.tag, kind, diameter: d });
        }
    }
    out
}
