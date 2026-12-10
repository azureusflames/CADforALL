//! Hatch lines across a cap (drawing-style section hatching).

use super::cap::Cap;
use super::clip::clip_polyline;
use super::spec::{SectionMode, SectionSpec};
use cad_core::{DVec2, DVec3};

/// 45° hatch segments (world) over the cap's loops, `spacing` apart, trimmed
/// by the other planes of `spec`. Even-odd fill, so holes stay empty.
pub fn hatch_lines(cap: &Cap, spec: &SectionSpec, spacing: f64) -> Vec<[DVec3; 2]> {
    let Some(c) = spec.planes.get(cap.plane) else { return Vec::new() };
    if spacing <= 0.0 || cap.loops.is_empty() {
        return Vec::new();
    }
    let plane = c.plane();
    let dir = DVec2::new(1.0, 1.0).normalize();
    let nrm = DVec2::new(-dir.y, dir.x);
    let loops: Vec<Vec<DVec2>> = cap.loops.iter().map(|l| l.iter().map(|p| plane.to_local(*p)).collect()).collect();
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for p in loops.iter().flatten() {
        lo = lo.min(p.dot(nrm));
        hi = hi.max(p.dot(nrm));
    }
    if hi - lo > spacing * 4000.0 {
        return Vec::new(); // far too dense to be useful
    }
    let bounds = SectionSpec { planes: spec.cap_bounds(cap.plane), mode: SectionMode::KeepInside };
    let mut out = Vec::new();
    let mut k = (lo / spacing).ceil();
    while k * spacing <= hi {
        let h = k * spacing;
        let mut ts: Vec<f64> = Vec::new();
        for l in &loops {
            for i in 0..l.len() {
                let (a, b) = (l[i], l[(i + 1) % l.len()]);
                let (da, db) = (a.dot(nrm) - h, b.dot(nrm) - h);
                if (da > 0.0) != (db > 0.0) {
                    let p = a + (b - a) * (da / (da - db));
                    ts.push(p.dot(dir));
                }
            }
        }
        ts.sort_by(|x, y| x.total_cmp(y));
        for pair in ts.as_chunks::<2>().0 {
            let a = plane.to_world(nrm * h + dir * pair[0]);
            let b = plane.to_world(nrm * h + dir * pair[1]);
            for piece in clip_polyline(&[a, b], &bounds) {
                if let (Some(f), Some(l)) = (piece.first(), piece.last()) {
                    out.push([*f, *l]);
                }
            }
        }
        k += 1.0;
    }
    out
}
