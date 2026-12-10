//! Corner patch grids: a spherical triangle between three great-circle arcs
//! (equal-radius corners) and a general radial fill of a closed boundary
//! (unequal radii, setbacks, chamfer corners).

use cad_core::DVec3;

/// Spherical interpolation of two points on the sphere (c, r).
fn slerp_on(c: DVec3, r: f64, a: DVec3, b: DVec3, t: f64) -> DVec3 {
    let (ua, ub) = ((a - c) / r, (b - c) / r);
    let phi = ua.dot(ub).clamp(-1.0, 1.0).acos();
    let u = if phi < 1e-12 { ua.lerp(ub, t) } else { (ua * ((1.0 - t) * phi).sin() + ub * (t * phi).sin()) / phi.sin() };
    c + u.normalize() * r
}

/// Triangular grid on a sphere bounded by arcs X→Y (`a0`), Y→Z (`a1`),
/// Z→X (`a2`), each with n+1 points. Returns positions and triangles.
pub fn sphere_triangle(c: DVec3, r: f64, a0: &[DVec3], a1: &[DVec3], a2: &[DVec3]) -> (Vec<DVec3>, Vec<[usize; 3]>) {
    let n = a0.len() - 1;
    let mut rows: Vec<Vec<usize>> = Vec::with_capacity(n + 1);
    let mut pos: Vec<DVec3> = Vec::new();
    for i in 0..=n {
        let mut row = Vec::with_capacity(n - i + 1);
        if i == 0 {
            for p in a0 {
                row.push(pos.len());
                pos.push(*p);
            }
        } else {
            let (left, right) = (a2[n - i], a1[i]);
            let m = n - i;
            for j in 0..=m {
                let p = if j == 0 {
                    left
                } else if j == m {
                    right
                } else {
                    slerp_on(c, r, left, right, j as f64 / m as f64)
                };
                row.push(pos.len());
                pos.push(p);
            }
        }
        rows.push(row);
    }
    let mut tris = Vec::new();
    for i in 0..n {
        let (r0, r1) = (&rows[i], &rows[i + 1]);
        for j in 0..r1.len() {
            tris.push([r0[j], r0[j + 1], r1[j]]);
            if j + 1 < r1.len() {
                tris.push([r0[j + 1], r1[j + 1], r1[j]]);
            }
        }
    }
    (pos, tris)
}

/// Radial fill of a closed boundary towards `apex`. Rounded corners blend
/// along great circles about `centre` (radius interpolated); flat corners
/// interpolate linearly (`centre` = None).
pub fn radial_fill(boundary: &[DVec3], apex: DVec3, centre: Option<DVec3>, rings: usize) -> (Vec<DVec3>, Vec<[usize; 3]>) {
    let nb = boundary.len();
    let m = rings.max(1);
    let mut pos: Vec<DVec3> = boundary.to_vec();
    let mut prev: Vec<usize> = (0..nb).collect();
    let mut tris = Vec::new();
    for k in 1..m {
        let t = k as f64 / m as f64;
        let ring: Vec<usize> = boundary
            .iter()
            .map(|b| {
                let p = match centre {
                    Some(c) => {
                        let (rb, ra) = ((*b - c).length(), (apex - c).length());
                        let (ub, ua) = ((*b - c) / rb.max(1e-300), (apex - c) / ra.max(1e-300));
                        let phi = ub.dot(ua).clamp(-1.0, 1.0).acos();
                        let u = if phi < 1e-12 { ub } else { (ub * ((1.0 - t) * phi).sin() + ua * (t * phi).sin()) / phi.sin() };
                        c + u.normalize() * (rb + (ra - rb) * t)
                    }
                    None => b.lerp(apex, t),
                };
                pos.push(p);
                pos.len() - 1
            })
            .collect();
        for j in 0..nb {
            let j2 = (j + 1) % nb;
            tris.push([prev[j], prev[j2], ring[j2]]);
            tris.push([prev[j], ring[j2], ring[j]]);
        }
        prev = ring;
    }
    let a = pos.len();
    pos.push(apex);
    for j in 0..nb {
        tris.push([prev[j], prev[(j + 1) % nb], a]);
    }
    (pos, tris)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn octant_points_on_sphere() {
        let c = DVec3::ZERO;
        let arc = |a: DVec3, b: DVec3| (0..=4).map(|k| slerp_on(c, 2.0, a, b, k as f64 / 4.0)).collect::<Vec<_>>();
        let (x, y, z) = (DVec3::X * 2.0, DVec3::Y * 2.0, DVec3::Z * 2.0);
        let (p, t) = sphere_triangle(c, 2.0, &arc(x, y), &arc(y, z), &arc(z, x));
        assert_eq!(t.len(), 16);
        assert!(p.iter().all(|q| (q.length() - 2.0).abs() < 1e-12));
    }
}
