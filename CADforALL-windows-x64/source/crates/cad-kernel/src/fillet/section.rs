//! Cross-sections of fillet / chamfer tools.
//!
//! A section is the polygon `[K, A+, A, (arc or chamfer line) ..., B, B+]`
//! where A / B are the tangent (or chamfer) points on the left / right
//! faces, `A+`/`B+` push them away from the wedge by `delta`, and `K` is
//! the faces' pushed-out corner (convex) or lies behind the edge (concave). The strip between A and B becomes the new face.

use super::station::Station;
use cad_core::DVec3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Profile {
    /// Rolling-ball fillet of this radius.
    Round(f64),
    /// Chamfer with distances along the left and right faces.
    Flat(f64, f64),
}

impl Profile {
    pub fn size(&self) -> f64 {
        match self {
            Profile::Round(r) => *r,
            Profile::Flat(a, b) => a.max(*b),
        }
    }
}

/// Directions pushing away from the wedge on each side.
fn away(st: &Station) -> (DVec3, DVec3) {
    let el = if st.n_l.dot(st.t_r) < 0.0 { st.n_l } else { -st.n_l };
    let er = if st.n_r.dot(st.t_l) < 0.0 { st.n_r } else { -st.n_r };
    (el, er)
}

/// Section points (`arc_segs` + 4 for rounds, 5 for chamfers) plus the
/// rolling-ball centre (rounds) / chamfer midpoint.
pub fn section(st: &Station, prof: Profile, arc_segs: usize, delta: f64) -> (Vec<DVec3>, DVec3) {
    let alpha = st.angle();
    let b = (st.t_l + st.t_r).normalize();
    let (el, er) = away(st);
    // Convex edges: the outer corner of both faces pushed out by `delta`
    // (so corner tools can share the section exactly); concave: behind the
    // edge inside the material.
    let k = if st.convex() {
        st.p + crate::ops::linsolve::min_norm_offset(&[(st.n_l, delta), (st.n_r, delta)])
    } else {
        st.p - b * delta
    };
    match prof {
        Profile::Round(r) => {
            let half = alpha / 2.0;
            let dist = r / half.tan();
            let c = st.p + b * (r / half.sin());
            let a = st.p + st.t_l * dist;
            let bb = st.p + st.t_r * dist;
            let (ua, ub) = ((a - c) / r, (bb - c) / r);
            let phi = ua.dot(ub).clamp(-1.0, 1.0).acos();
            let mut pts = vec![k, a + el * delta];
            for j in 0..=arc_segs {
                let s = j as f64 / arc_segs as f64;
                let u = if phi < 1e-9 {
                    ua
                } else {
                    (ua * ((1.0 - s) * phi).sin() + ub * (s * phi).sin()) / phi.sin()
                };
                pts.push(c + u * r);
            }
            pts.push(bb + er * delta);
            (pts, c)
        }
        Profile::Flat(dl, dr) => {
            let a = st.p + st.t_l * dl;
            let bb = st.p + st.t_r * dr;
            (vec![k, a + el * delta, a, bb, bb + er * delta], (a + bb) * 0.5)
        }
    }
}
