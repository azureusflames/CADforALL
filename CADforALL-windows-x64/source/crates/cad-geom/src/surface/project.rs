//! Closest-point projection (point inversion).

use super::{frame, Surface};
use cad_core::DVec3;
use std::f64::consts::FRAC_PI_2;

impl Surface {
    /// Parameters of the closest surface point to `p` (None for faceted).
    pub fn project(&self, p: DVec3) -> Option<(f64, f64)> {
        Some(match self {
            Surface::Plane(pl) => {
                let l = pl.to_local(p);
                (l.x, l.y)
            }
            Surface::Cylinder { axis, ref_dir, .. } => {
                let (e1, e2, d) = frame(axis.dir, *ref_dir);
                let q = p - axis.origin;
                (q.dot(e2).atan2(q.dot(e1)), q.dot(d))
            }
            Surface::Cone { axis, ref_dir, radius, half_angle } => {
                let (e1, e2, d) = frame(axis.dir, *ref_dir);
                let q = p - axis.origin;
                let z = q.dot(d);
                let rho = (q - d * z).length();
                let (s, c) = half_angle.sin_cos();
                (q.dot(e2).atan2(q.dot(e1)), (rho - radius) * s * c + z * c * c)
            }
            Surface::Sphere { center, dir, ref_dir, .. } => {
                let (e1, e2, d) = frame(*dir, *ref_dir);
                let q = p - *center;
                let z = q.dot(d);
                let rho = (q - d * z).length();
                (q.dot(e2).atan2(q.dot(e1)), z.atan2(rho).clamp(-FRAC_PI_2, FRAC_PI_2))
            }
            Surface::Torus { center, dir, ref_dir, major, .. } => {
                let (e1, e2, d) = frame(*dir, *ref_dir);
                let q = p - *center;
                let z = q.dot(d);
                let rho = (q - d * z).length();
                (q.dot(e2).atan2(q.dot(e1)), z.atan2(rho - major))
            }
            Surface::Extrusion { curve, dir } => {
                let dd = dir.length_squared().max(1e-300);
                let mut best = (f64::INFINITY, 0.0, 0.0);
                for i in 0..=64 {
                    let u = i as f64 / 64.0;
                    let c = curve.point_at(u);
                    let v = (p - c).dot(*dir) / dd;
                    let dist = (c + *dir * v - p).length_squared();
                    if dist < best.0 {
                        best = (dist, u, v);
                    }
                }
                self.refine(p, best.1, best.2, (0.0, 1.0), (f64::NEG_INFINITY, f64::INFINITY))
            }
            Surface::Revolution { curve, axis } => {
                let (e1, e2, _) = frame(axis.dir, cad_core::any_perpendicular(axis.dir));
                let ang_rad = |x: DVec3| -> (f64, f64) {
                    let q = x - axis.origin;
                    let rx = q.dot(e1);
                    let ry = q.dot(e2);
                    (ry.atan2(rx), rx.hypot(ry))
                };
                let (ang_p, _) = ang_rad(p);
                let mut best = (f64::INFINITY, 0.0, 0.5);
                for i in 0..=32 {
                    let v = i as f64 / 32.0;
                    let c = curve.point_at(v);
                    let (ang_c, r_c) = ang_rad(c);
                    let base_u = if r_c > 1e-12 { ang_p - ang_c } else { 0.0 };
                    for u in [base_u, base_u + std::f64::consts::PI] {
                        let d2 = (self.eval(u, v) - p).length_squared();
                        if d2 < best.0 {
                            best = (d2, u, v);
                        }
                    }
                }
                self.refine(p, best.1, best.2, (f64::NEG_INFINITY, f64::INFINITY), (0.0, 1.0))
            }
            Surface::Nurbs(n) => {
                let (u0, u1) = n.domain_u();
                let (v0, v1) = n.domain_v();
                let mut best = (f64::INFINITY, u0, v0);
                let k = 16;
                for i in 0..=k {
                    for j in 0..=k {
                        let u = u0 + (u1 - u0) * i as f64 / k as f64;
                        let v = v0 + (v1 - v0) * j as f64 / k as f64;
                        let dist = (n.eval(u, v) - p).length_squared();
                        if dist < best.0 {
                            best = (dist, u, v);
                        }
                    }
                }
                self.refine(p, best.1, best.2, (u0, u1), (v0, v1))
            }
            Surface::Faceted => return None,
        })
    }

    /// Damped Gauss-Newton refinement of a point inversion starting at (u, v).
    fn refine(&self, p: DVec3, mut u: f64, mut v: f64, ur: (f64, f64), vr: (f64, f64)) -> (f64, f64) {
        let mut best_d2 = (p - self.eval(u, v)).length_squared();
        for _ in 0..30 {
            let r = p - self.eval(u, v);
            let (su, sv) = self.partials(u, v);
            let (mut a, b, mut c) = (su.dot(su), su.dot(sv), sv.dot(sv));
            let (g1, g2) = (su.dot(r), sv.dot(r));
            let tr = a + c;
            if tr < 1e-300 {
                break;
            }
            let mut det = a * c - b * b;
            if det <= 1e-18 * tr * tr {
                let lam = 1e-9 * tr;
                a += lam;
                c += lam;
                det = a * c - b * b;
            }
            if det.abs() < 1e-300 {
                break;
            }
            let du = (c * g1 - b * g2) / det;
            let dv = (a * g2 - b * g1) / det;
            let mut accepted = false;
            let mut alpha = 1.0;
            for _ in 0..6 {
                let nu = (u + alpha * du).clamp(ur.0, ur.1);
                let nv = (v + alpha * dv).clamp(vr.0, vr.1);
                let d2 = (p - self.eval(nu, nv)).length_squared();
                if d2 <= best_d2 {
                    let step = (nu - u).abs() + (nv - v).abs();
                    u = nu;
                    v = nv;
                    best_d2 = d2;
                    accepted = true;
                    if step < 1e-13 {
                        return (u, v);
                    }
                    break;
                }
                alpha *= 0.5;
            }
            if !accepted {
                break;
            }
        }
        (u, v)
    }
}
