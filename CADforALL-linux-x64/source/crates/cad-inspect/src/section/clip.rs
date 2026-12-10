//! CPU clipping with exactly the rule the viewport shader uses, for picking,
//! the CLI renderer and tests.

use super::spec::{ClipPlane, SectionMode, SectionSpec};
use cad_core::DVec3;
use cad_mesh::Mesh;

/// Sutherland–Hodgman: the part of a convex polygon with `distance <= 0`.
fn clip_convex(poly: &[DVec3], c: &ClipPlane) -> Vec<DVec3> {
    let n = poly.len();
    let mut out = Vec::with_capacity(n + 2);
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let (da, db) = (c.distance(a), c.distance(b));
        if da <= 0.0 {
            out.push(a);
        }
        if (da <= 0.0) != (db <= 0.0) {
            let t = da / (da - db);
            out.push(a + (b - a) * t);
        }
    }
    out
}

fn clip_all(poly: Vec<DVec3>, planes: &[ClipPlane]) -> Vec<DVec3> {
    planes.iter().fold(poly, |p, c| if p.len() < 3 { p } else { clip_convex(&p, c) })
}

fn fan(poly: &[DVec3], out: &mut Vec<[DVec3; 3]>) {
    for i in 1..poly.len().saturating_sub(1) {
        out.push([poly[0], poly[i], poly[i + 1]]);
    }
}

/// Convex pieces of the kept region: `KeepInside` = one intersection of kept
/// half-spaces; `CutCorner` = K1 ∪ (R1∩K2) ∪ (R1∩R2∩K3) (disjoint).
fn kept_cells(spec: &SectionSpec) -> Vec<Vec<ClipPlane>> {
    match spec.mode {
        SectionMode::KeepInside => vec![spec.planes.clone()],
        SectionMode::CutCorner => (0..spec.planes.len())
            .map(|i| {
                let mut cell: Vec<ClipPlane> = spec.planes[..i].iter().map(|c| c.flipped()).collect();
                cell.push(spec.planes[i]);
                cell
            })
            .collect(),
    }
}

/// The kept parts of a triangle, as triangles with the original orientation.
pub fn clip_triangle(tri: [DVec3; 3], spec: &SectionSpec) -> Vec<[DVec3; 3]> {
    if !spec.is_active() {
        return vec![tri];
    }
    let mut out = Vec::new();
    for cell in kept_cells(spec) {
        let p = clip_all(tri.to_vec(), &cell);
        if p.len() >= 3 {
            fan(&p, &mut out);
        }
    }
    out
}

/// Clipped copy of a mesh (face ids preserved; vertices not shared).
pub fn clip_mesh(mesh: &Mesh, spec: &SectionSpec) -> Mesh {
    if !spec.is_active() {
        return mesh.clone();
    }
    let mut out = Mesh::default();
    for i in 0..mesh.triangles.len() {
        let t = mesh.triangle(i);
        let all_kept = t.iter().all(|p| !spec.removes(*p, 0.0));
        let pieces = if all_kept { vec![t] } else { clip_triangle(t, spec) };
        for p in pieces {
            let base = out.positions.len() as u32;
            out.positions.extend_from_slice(&p);
            out.triangles.push([base, base + 1, base + 2]);
            out.face_ids.push(mesh.face_ids[i]);
        }
    }
    out
}

/// Kept pieces of a polyline (split exactly at plane crossings).
pub fn clip_polyline(points: &[DVec3], spec: &SectionSpec) -> Vec<Vec<DVec3>> {
    if !spec.is_active() {
        return vec![points.to_vec()];
    }
    let mut out: Vec<Vec<DVec3>> = Vec::new();
    let mut cur: Vec<DVec3> = Vec::new();
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        let mut ts = vec![0.0, 1.0];
        for c in &spec.planes {
            let (da, db) = (c.distance(a), c.distance(b));
            if (da > 0.0) != (db > 0.0) {
                ts.push(da / (da - db));
            }
        }
        ts.sort_by(|x, y| x.total_cmp(y));
        for s in ts.windows(2) {
            let (p, q) = (a.lerp(b, s[0]), a.lerp(b, s[1]));
            let kept = !spec.removes(p.lerp(q, 0.5), 0.0);
            if kept {
                if cur.last().is_none_or(|l| l.distance_squared(p) > 1e-24) {
                    if !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                    }
                    cur.push(p);
                }
                cur.push(q);
            } else if cur.len() >= 2 {
                out.push(std::mem::take(&mut cur));
            } else {
                cur.clear();
            }
        }
    }
    if cur.len() >= 2 {
        out.push(cur);
    }
    out
}
