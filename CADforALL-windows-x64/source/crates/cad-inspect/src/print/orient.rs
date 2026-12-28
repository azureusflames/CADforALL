//! Build-orientation ranking: try each large planar face down plus the six
//! axis directions; score support footprint, height and bed contact.

use super::overhang::overhang_map;
use super::PrintSettings;
use cad_core::DVec3;
use cad_mesh::Mesh;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize)]
pub struct OrientationCandidate {
    /// Build direction (model coordinates) — the face pointing along `-up` lies on the bed.
    pub up: DVec3,
    /// "−Z face down", "face 12 down", …
    pub label: String,
    /// Mesh face id laid flat, if the candidate came from a planar face.
    pub face_id: Option<u32>,
    /// Support footprint (overhang area projected onto the bed), mm².
    pub support_area: f64,
    pub height: f64,
    pub bed_area: f64,
    /// Fits the build volume (either way round on the bed).
    pub fits_bed: bool,
    /// Lower is better.
    pub score: f64,
}

/// Large planar face groups: (face id, outward normal, area), biggest first.
fn planar_faces(mesh: &Mesh, min_area: f64) -> Vec<(u32, DVec3, f64)> {
    let mut acc: BTreeMap<u32, (DVec3, f64, bool, DVec3)> = BTreeMap::new();
    for i in 0..mesh.triangles.len() {
        let [a, b, c] = mesh.triangle(i);
        let cr = (b - a).cross(c - a);
        let area = cr.length() * 0.5;
        if area <= 0.0 {
            continue;
        }
        let n = cr / (2.0 * area);
        let e = acc.entry(mesh.face_ids[i]).or_insert((DVec3::ZERO, 0.0, true, n));
        e.0 += n * area;
        e.1 += area;
        if n.dot(e.3) < 0.9998 {
            e.2 = false; // not planar (> ~1° spread)
        }
    }
    let mut v: Vec<(u32, DVec3, f64)> = acc
        .into_iter()
        .filter(|(_, e)| e.2 && e.1 >= min_area)
        .map(|(f, e)| (f, e.0.normalize(), e.1))
        .collect();
    v.sort_by(|a, b| b.2.total_cmp(&a.2));
    v
}

fn extents(mesh: &Mesh, up: DVec3) -> [f64; 3] {
    if mesh.positions.is_empty() {
        return [0.0; 3];
    }
    let (x, y, z) = super::frame::build_axes(up);
    let mut lo = [f64::MAX; 3];
    let mut hi = [f64::MIN; 3];
    for p in &mesh.positions {
        for (k, ax) in [x, y, z].iter().enumerate() {
            lo[k] = lo[k].min(p.dot(*ax));
            hi[k] = hi[k].max(p.dot(*ax));
        }
    }
    [0, 1, 2].map(|k| (hi[k] - lo[k]).max(0.0))
}

/// Footprint fits the bed in some rotation about the build axis (the
/// minimum-area bounding rectangle is approximated by 5° steps).
pub fn fits_bed(mesh: &Mesh, up: DVec3, bed: [f64; 3], margin: f64) -> bool {
    if !margin.is_finite() {
        return false;
    }
    let margin = margin.max(0.0);
    let (bx, by) = (bed[0] - 2.0 * margin, bed[1] - 2.0 * margin);
    if bx <= 0.0 || by <= 0.0 || bed[2] <= 0.0 || !bx.is_finite() || !by.is_finite() || !bed[2].is_finite() {
        return false;
    }
    if mesh.positions.is_empty() {
        return true;
    }
    let e = extents(mesh, up);
    if e[2] > bed[2] {
        return false;
    }
    let (x, y, _) = super::frame::build_axes(up);
    (0..36).any(|k| {
        let a = (k as f64 * 5.0).to_radians();
        let (u, v) = (x * a.cos() + y * a.sin(), y * a.cos() - x * a.sin());
        let (mut lu, mut hu, mut lv, mut hv) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for p in &mesh.positions {
            lu = lu.min(p.dot(u));
            hu = hu.max(p.dot(u));
            lv = lv.min(p.dot(v));
            hv = hv.max(p.dot(v));
        }
        let (w, h) = (hu - lu, hv - lv);
        (w <= bx && h <= by) || (w <= by && h <= bx)
    })
}

/// All candidates, best first.
pub fn rank_orientations(mesh: &Mesh, s: &PrintSettings) -> Vec<OrientationCandidate> {
    let total: f64 = mesh.area().max(1e-12);
    let mut cands: Vec<(DVec3, String, Option<u32>)> = [
        (DVec3::Z, "−Z face down"),
        (-DVec3::Z, "+Z face down"),
        (DVec3::X, "−X face down"),
        (-DVec3::X, "+X face down"),
        (DVec3::Y, "−Y face down"),
        (-DVec3::Y, "+Y face down"),
    ]
    .into_iter()
    .map(|(u, l)| (u, l.to_string(), None))
    .collect();
    for (f, n, _) in planar_faces(mesh, total * 0.02).into_iter().take(12) {
        let up = -n;
        if let Some(c) = cands.iter_mut().find(|c| c.0.dot(up) > 0.9994) {
            if c.2.is_none() {
                c.1 = format!("{} (face {f})", c.1);
                c.2 = Some(f);
            }
            continue;
        }
        cands.push((up, format!("face {f} down"), Some(f)));
    }
    let maps: Vec<_> = cands.iter().map(|c| overhang_map(mesh, c.0, s.overhang_angle_deg)).collect();
    let max_h = maps.iter().map(|m| m.height).fold(1e-12, f64::max);
    let max_bed = maps.iter().map(|m| m.bed_area).fold(1e-12, f64::max);
    let mut out: Vec<OrientationCandidate> = cands
        .into_iter()
        .zip(maps)
        .map(|((up, label, face_id), m)| {
            let fits = fits_bed(mesh, up, s.bed, s.bed_margin);
            let score = m.support_area / total + 0.25 * m.height / max_h - 0.35 * m.bed_area / max_bed + if fits { 0.0 } else { 1.0 };
            OrientationCandidate { up, label, face_id, support_area: m.support_area, height: m.height, bed_area: m.bed_area, fits_bed: fits, score }
        })
        .collect();
    out.sort_by(|a, b| a.score.total_cmp(&b.score));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nan_margin_rejected_in_fits_bed_and_plan_split() {
        let m = cad_mesh::primitives::cuboid(DVec3::ZERO, DVec3::splat(10.0));
        assert!(!fits_bed(&m, DVec3::Z, [200.0, 200.0, 200.0], f64::NAN));
        assert!(!super::super::bed::plan_split(&m, DVec3::Z, [200.0, 200.0, 200.0], f64::NAN).fits);
    }
}
