//! Build-volume check and split planes for parts larger than the bed.

use super::frame::build_axes;
use cad_core::{DVec3, Plane};
use cad_mesh::Mesh;
use serde::Serialize;

/// One proposed cut: `normal·p = offset` (model coordinates).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct SplitPlane {
    pub normal: DVec3,
    pub offset: f64,
    /// Cross-section area at the cut, mm².
    pub section_area: f64,
}

impl SplitPlane {
    pub fn plane(&self) -> Plane {
        Plane::from_normal(self.normal * self.offset, self.normal)
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct SplitPlan {
    /// Part size along the bed x, bed y and build axes, mm.
    pub size: [f64; 3],
    /// True if the part already fits (no planes then).
    pub fits: bool,
    /// Pieces after cutting.
    pub pieces: usize,
    pub planes: Vec<SplitPlane>,
}

fn range(mesh: &Mesh, ax: DVec3) -> (f64, f64) {
    if mesh.positions.is_empty() {
        return (0.0, 0.0);
    }
    mesh.positions.iter().fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(p.dot(ax)), h.max(p.dot(ax))))
}

/// Total closed-loop cross-section area of `mesh` at `normal·p = offset`.
pub fn section_area(mesh: &Mesh, normal: DVec3, offset: f64) -> f64 {
    let pl = Plane::from_normal(normal * offset, normal);
    cad_mesh::section::section(mesh, &pl).iter().filter(|s| s.closed).map(|s| s.signed_area(&pl)).sum::<f64>().abs()
}

/// Cuts along `ax` so that no piece is longer than `usable`; each cut moves
/// within its slack to where the cross-section is smallest.
fn cuts_along(mesh: &Mesh, ax: DVec3, usable: f64) -> Vec<SplitPlane> {
    let (lo, hi) = range(mesh, ax);
    let ext = hi - lo;
    if ext <= usable || usable <= 0.0 || !usable.is_finite() {
        return Vec::new();
    }
    let n = (ext / usable).ceil() as usize;
    let slack = (usable - ext / n as f64).max(0.0) * 0.999;
    (1..n)
        .map(|k| {
            let mid = lo + ext * k as f64 / n as f64;
            (0..9)
                .map(|j| {
                    let off = mid + slack * (j as f64 / 8.0 - 0.5);
                    SplitPlane { normal: ax, offset: off, section_area: section_area(mesh, ax, off) }
                })
                .filter(|p| p.section_area > 0.0)
                .min_by(|a, b| a.section_area.total_cmp(&b.section_area))
                .unwrap_or(SplitPlane { normal: ax, offset: mid, section_area: 0.0 })
        })
        .collect()
}

/// Plan cuts so every piece fits `bed` (x, y, height) minus `margin` on each
/// side, printing with build direction `up`. Tries the part both ways round
/// on the bed and keeps the plan with fewer pieces.
pub fn plan_split(mesh: &Mesh, up: DVec3, bed: [f64; 3], margin: f64) -> SplitPlan {
    let (x, y, z) = build_axes(up);
    let size = [x, y, z].map(|a| {
        let (l, h) = range(mesh, a);
        (h - l).max(0.0)
    });
    if !margin.is_finite() {
        return SplitPlan { size, fits: false, pieces: 1, planes: Vec::new() };
    }
    let margin = margin.max(0.0);
    let (bx, by, bz) = (bed[0] - 2.0 * margin, bed[1] - 2.0 * margin, bed[2]);
    let valid_bed = bx > 0.0 && by > 0.0 && bz > 0.0 && bx.is_finite() && by.is_finite() && bz.is_finite();
    if !valid_bed {
        return SplitPlan { size, fits: false, pieces: 1, planes: Vec::new() };
    }
    let fits_unsplit = size[2] <= bz && ((size[0] <= bx && size[1] <= by) || (size[0] <= by && size[1] <= bx));
    if fits_unsplit {
        return SplitPlan { size, fits: true, pieces: 1, planes: Vec::new() };
    }
    let plan = |ux: f64, uy: f64| {
        let mut planes = cuts_along(mesh, x, ux);
        planes.extend(cuts_along(mesh, y, uy));
        planes.extend(cuts_along(mesh, z, bz));
        planes
    };
    let pieces = |p: &[SplitPlane]| {
        let count = |ax: DVec3| p.iter().filter(|q| q.normal == ax).count() + 1;
        count(x) * count(y) * count(z)
    };
    let a = plan(bx, by);
    let b = plan(by, bx);
    let planes = if pieces(&b) < pieces(&a) { b } else { a };
    SplitPlan { size, fits: planes.is_empty(), pieces: pieces(&planes), planes }
}
