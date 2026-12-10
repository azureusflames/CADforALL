//! Re-intersection of moved faces: every affected tessellation vertex is
//! placed on the (new) surfaces of all faces it touches by Newton steps on
//! the linearised constraints (minimum-norm correction per step).

use crate::ops::linsolve::min_norm_offset;
use cad_core::{DMat4, DVec3};
use cad_geom::Surface;

/// A surface constraint for one vertex.
#[derive(Clone, Debug)]
pub(crate) enum Target {
    /// Stay on an exact surface.
    Surf(Surface),
    /// Stay on a plane through `p` with unit normal `n` (faceted faces).
    Plane { p: DVec3, n: DVec3 },
}

impl Target {
    /// (unit gradient, signed distance) at `x`; None where the surface has
    /// no usable normal (apex, pole).
    pub fn residual(&self, x: DVec3) -> Option<(DVec3, f64)> {
        match self {
            Target::Plane { p, n } => Some((*n, (x - *p).dot(*n))),
            Target::Surf(Surface::Plane(pl)) => Some((pl.normal, pl.signed_distance(x))),
            Target::Surf(s) => {
                let (u, v) = s.project(x)?;
                let q = s.eval(u, v);
                let n = s.normal(u, v);
                if n.length_squared() < 0.5 {
                    return None;
                }
                Some((n, (x - q).dot(n)))
            }
        }
    }
}

/// How a changed face's vertices get their starting position.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Guess {
    /// Move along the outward normal by this distance.
    Offset(f64),
    /// Apply a rigid transform.
    Rigid(DMat4),
    /// Project onto the new surface.
    Project,
}

/// Newton solve: move `x` until it lies on every target. Returns the final
/// point and the largest remaining distance.
pub(crate) fn solve_point(mut x: DVec3, targets: &[Target], tol: f64) -> (DVec3, f64) {
    let mut worst = f64::INFINITY;
    for _ in 0..60 {
        let mut cons = Vec::with_capacity(targets.len());
        worst = 0.0f64;
        for t in targets {
            if let Some((n, d)) = t.residual(x) {
                worst = worst.max(d.abs());
                cons.push((n, -d));
            }
        }
        if worst <= tol {
            break;
        }
        let step = min_norm_offset(&cons);
        if !step.is_finite() {
            break;
        }
        x += step;
    }
    (x, worst)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_core::{Axis, Plane};

    #[test]
    fn plane_cylinder_intersection() {
        let cyl = Surface::cylinder(Axis::new(DVec3::ZERO, DVec3::Z), 5.0);
        let top = Surface::Plane(Plane::from_normal(DVec3::new(0.0, 0.0, 3.0), DVec3::Z));
        let (p, err) = solve_point(DVec3::new(4.0, 0.5, 2.0), &[Target::Surf(cyl), Target::Surf(top)], 1e-10);
        assert!(err < 1e-10);
        assert!((p.truncate().length() - 5.0).abs() < 1e-9 && (p.z - 3.0).abs() < 1e-9);
    }
}
