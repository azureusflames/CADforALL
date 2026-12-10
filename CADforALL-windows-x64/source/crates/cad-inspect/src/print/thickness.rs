//! Wall thickness: rays cast inward (against the outward normal) from sample
//! points of each triangle to the first opposite surface.

use cad_core::DVec3;
use cad_mesh::geom::ray_triangle;
use cad_mesh::{Bvh, Mesh};
use serde::Serialize;

#[derive(Clone, Debug, Default, Serialize)]
pub struct ThicknessMap {
    /// Smallest measured thickness per triangle (`f64::INFINITY` = no hit).
    #[serde(skip)]
    pub per_tri: Vec<f64>,
    /// Area of the regions thinner than the limit, mm².
    pub thin_area: f64,
    /// Number of triangles with a thin sample.
    pub thin_triangles: usize,
    /// Thinnest wall found (mm), `None` if no ray hit anything.
    pub min_thickness: Option<f64>,
}

/// Barycentric sample points: the centroid, plus a grid for large triangles
/// so a thin strip inside a big face is not missed.
fn samples(t: [DVec3; 3], spacing: f64) -> Vec<DVec3> {
    let area = (t[1] - t[0]).cross(t[2] - t[0]).length() * 0.5;
    let n = ((area / (spacing * spacing)).sqrt().ceil() as usize).clamp(1, 6);
    if n == 1 {
        return vec![(t[0] + t[1] + t[2]) / 3.0];
    }
    let mut out = Vec::new();
    let k = n as f64;
    for i in 0..n {
        for j in 0..n - i {
            let (u, v) = ((i as f64 + 1.0 / 3.0) / k, (j as f64 + 1.0 / 3.0) / k);
            out.push(t[0] + (t[1] - t[0]) * u + (t[2] - t[0]) * v);
        }
    }
    out
}

/// Thickness under every triangle; regions below `min_wall` count as thin.
pub fn thickness_map(mesh: &Mesh, min_wall: f64) -> ThicknessMap {
    let bvh = Bvh::from_mesh(mesh);
    let eps = (mesh.bbox().diagonal() * 1e-9).max(1e-9);
    let spacing = (min_wall * 4.0).max(mesh.bbox().diagonal() / 60.0);
    let mut m = ThicknessMap { per_tri: Vec::with_capacity(mesh.triangles.len()), ..Default::default() };
    for i in 0..mesh.triangles.len() {
        let t = mesh.triangle(i);
        let cr = (t[1] - t[0]).cross(t[2] - t[0]);
        let area = cr.length() * 0.5;
        if area <= 0.0 {
            m.per_tri.push(f64::INFINITY);
            continue;
        }
        let dir = -cr / (2.0 * area);
        let pts = samples(t, spacing);
        let (mut best, mut thin) = (f64::INFINITY, 0usize);
        for p in &pts {
            let hit = bvh.ray_cast(*p, dir, f64::INFINITY, |j, tmax| {
                if j as usize == i {
                    return None;
                }
                let [a, b, c] = mesh.triangle(j as usize);
                ray_triangle(*p, dir, a, b, c).map(|h| h.0).filter(|&d| d > eps && d < tmax)
            });
            if let Some((_, d)) = hit {
                best = best.min(d);
                if d < min_wall {
                    thin += 1;
                }
            }
        }
        if thin > 0 {
            m.thin_area += area * thin as f64 / pts.len() as f64;
            m.thin_triangles += 1;
        }
        if best.is_finite() {
            m.min_thickness = Some(m.min_thickness.map_or(best, |x: f64| x.min(best)));
        }
        m.per_tri.push(best);
    }
    m
}
