//! Point containment by ray casting.

use cad_core::DVec3;
use cad_mesh::Mesh;

fn ray_hits(m: &Mesh, o: DVec3, d: DVec3) -> usize {
    let mut n = 0;
    for i in 0..m.triangles.len() {
        let [a, b, c] = m.triangle(i);
        let (e1, e2) = (b - a, c - a);
        let p = d.cross(e2);
        let det = e1.dot(p);
        if det.abs() < 1e-18 {
            continue;
        }
        let inv = 1.0 / det;
        let t0 = o - a;
        let u = t0.dot(p) * inv;
        if !(0.0..=1.0).contains(&u) {
            continue;
        }
        let q = t0.cross(e1);
        let v = d.dot(q) * inv;
        if v < 0.0 || u + v > 1.0 {
            continue;
        }
        if e2.dot(q) * inv > 0.0 {
            n += 1;
        }
    }
    n
}

/// True if `p` is inside the closed mesh (majority of three ray parities).
pub fn point_inside(m: &Mesh, p: DVec3) -> bool {
    let dirs = [
        DVec3::new(0.5773, 0.5774, 0.5775).normalize(),
        DVec3::new(-0.3122, 0.8121, -0.4931).normalize(),
        DVec3::new(0.7031, -0.4123, -0.5747).normalize(),
    ];
    dirs.iter().filter(|d| ray_hits(m, p, **d) % 2 == 1).count() >= 2
}
