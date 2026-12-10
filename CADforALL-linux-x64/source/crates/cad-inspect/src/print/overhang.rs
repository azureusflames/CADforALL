//! Overhang map: which triangles face down steeply enough to need support.

use cad_core::DVec3;
use cad_mesh::Mesh;
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OverhangClass {
    /// Prints without support (walls, upward faces, mild overhangs).
    Ok,
    /// Lies on the build plate.
    Bed,
    /// Leans more than the threshold from vertical (needs support).
    Overhang,
    /// Within 10° of horizontal, facing down and not on the bed: bridge or support.
    Flat,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct OverhangMap {
    pub class: Vec<OverhangClass>,
    /// Surface area of `Overhang` + `Flat` triangles, mm².
    pub overhang_area: f64,
    /// Area of the `Flat` part only.
    pub flat_area: f64,
    /// Area touching the build plate.
    pub bed_area: f64,
    /// Overhang area projected onto the bed (≈ support footprint), mm².
    pub support_area: f64,
    /// Height of the part along the build direction.
    pub height: f64,
}

/// Classify every triangle of `mesh` for build direction `up` (unit) and an
/// overhang threshold `angle_deg` measured from vertical (45° typical).
pub fn overhang_map(mesh: &Mesh, up: DVec3, angle_deg: f64) -> OverhangMap {
    let up = up.normalize();
    let (lo, hi) = mesh.positions.iter().fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(p.dot(up)), h.max(p.dot(up))));
    let tol = (mesh.bbox().diagonal() * 1e-5).max(1e-4);
    let s = angle_deg.clamp(0.0, 89.9).to_radians().sin();
    let flat = 10f64.to_radians().cos();
    let mut m = OverhangMap { height: (hi - lo).max(0.0), ..Default::default() };
    m.class.reserve(mesh.triangles.len());
    for i in 0..mesh.triangles.len() {
        let [a, b, c] = mesh.triangle(i);
        let cr = (b - a).cross(c - a);
        let area = cr.length() * 0.5;
        if area <= 0.0 {
            m.class.push(OverhangClass::Ok);
            continue;
        }
        let down = -(cr / (2.0 * area)).dot(up); // 1 = facing straight down
        let on_bed = [a, b, c].iter().all(|p| p.dot(up) - lo <= tol);
        let k = if on_bed && down > 0.999 {
            m.bed_area += area;
            OverhangClass::Bed
        } else if down > flat {
            OverhangClass::Flat
        } else if down > s + 1e-9 {
            OverhangClass::Overhang
        } else {
            OverhangClass::Ok
        };
        if matches!(k, OverhangClass::Overhang | OverhangClass::Flat) {
            m.overhang_area += area;
            m.support_area += area * down;
            if k == OverhangClass::Flat {
                m.flat_area += area;
            }
        }
        m.class.push(k);
    }
    m
}
