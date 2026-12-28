//! Sweep path sampling and rotation-minimising frames.

use crate::error::{invalid, KResult};
use crate::tess::TessParams;
use cad_core::{DMat3, DVec3};
use cad_geom::Curve3;

/// One path station: position, tangent, arc length, and miter data for
/// sharp corners (unit bend direction and scale factor).
#[derive(Clone, Copy, Debug)]
pub struct PathStation {
    pub p: DVec3,
    pub t: DVec3,
    pub s: f64,
    pub miter: Option<(DVec3, f64)>,
}

/// Order the curves head to tail (reversing where needed).
pub fn chain_curves(path: &[Curve3], tol: f64) -> KResult<Vec<Curve3>> {
    if path.is_empty() {
        return invalid("sweep path is empty");
    }
    let mut out: Vec<Curve3> = vec![path[0].clone()];
    if path.len() > 1 {
        let (s0, e0) = (path[0].start(), path[0].end());
        let (s1, e1) = (path[1].start(), path[1].end());
        let d_end = (e0 - s1).length().min((e0 - e1).length());
        let d_start = (s0 - s1).length().min((s0 - e1).length());
        if d_start < d_end {
            out[0] = path[0].reversed();
        }
    }
    for c in &path[1..] {
        let end = out.last().unwrap().end();
        if (c.start() - end).length() <= tol {
            out.push(c.clone());
        } else if (c.end() - end).length() <= tol {
            out.push(c.reversed());
        } else {
            return invalid("sweep path curves are not connected");
        }
    }
    Ok(out)
}

/// Sample the chained path into stations (corners get a miter).
/// `max_seg` limits the station spacing (used when twisting).
pub fn sample_path(curves: &[Curve3], tp: &TessParams, max_seg: f64, closed: bool) -> KResult<Vec<PathStation>> {
    let mut st: Vec<PathStation> = Vec::new();
    let mut s = 0.0;
    for (ci, c) in curves.iter().enumerate() {
        let mut pts = c.tessellate(tp.chord_tol, tp.angle_tol);
        if max_seg.is_finite() && max_seg > 1e-9 {
            let need = ((c.length() / max_seg).ceil() as usize).clamp(1, 4096);
            if need + 1 > pts.len() {
                pts = (0..=need).map(|i| c.point_at(i as f64 / need as f64)).collect();
            }
        }
        let n = pts.len();
        if n < 2 {
            continue;
        }
        for (k, p) in pts.iter().enumerate() {
            if ci > 0 && k == 0 {
                continue;
            }
            if let Some(last) = st.last() {
                s += (*p - last.p).length();
            }
            let t = c.tangent_at(k as f64 / (n - 1) as f64);
            st.push(PathStation { p: *p, t, s, miter: None });
        }
        // Corner with the next curve.
        if let Some(nc) = curves.get(ci + 1) {
            let last = st.last_mut().unwrap();
            apply_corner_miter(last, c.tangent_at(1.0), nc.tangent_at(0.0))?;
        }
    }
    if closed && !st.is_empty() && let (Some(first_c), Some(last_c)) = (curves.first(), curves.last()) {
        apply_corner_miter(&mut st[0], last_c.tangent_at(1.0), first_c.tangent_at(0.0))?;
    }
    Ok(st)
}

fn apply_corner_miter(station: &mut PathStation, t_in: DVec3, t_out: DVec3) -> KResult<()> {
    let cos = t_in.dot(t_out).clamp(-1.0, 1.0);
    if cos <= -1.0 + 1e-4 {
        return invalid("sweep path reverses direction by 180 degrees at a corner");
    }
    if cos < 1.0 - 1e-6 {
        let bis = (t_in + t_out).normalize_or(t_out);
        let bend = (t_out - t_in).normalize_or_zero();
        let half = cos.acos() / 2.0;
        station.t = bis;
        if bend != DVec3::ZERO {
            station.miter = Some((bend, 1.0 / half.cos()));
        }
    }
    Ok(())
}

/// Rotation-minimising rotations Q_i (Q_0 = identity) by double reflection.
pub fn rmf_rotations(st: &[PathStation]) -> Vec<DMat3> {
    let t0 = st[0].t;
    let r0 = cad_core::any_perpendicular(t0);
    let f0 = DMat3::from_cols(t0, r0, t0.cross(r0));
    let mut r = r0;
    let mut out = vec![DMat3::IDENTITY];
    for i in 0..st.len() - 1 {
        let v1 = st[i + 1].p - st[i].p;
        let c1 = v1.dot(v1);
        if c1 < 1e-300 {
            out.push(*out.last().unwrap());
            continue;
        }
        let rl = r - v1 * (2.0 / c1 * v1.dot(r));
        let tl = st[i].t - v1 * (2.0 / c1 * v1.dot(st[i].t));
        let v2 = st[i + 1].t - tl;
        let c2 = v2.dot(v2);
        r = if c2 < 1e-300 { rl } else { rl - v2 * (2.0 / c2 * v2.dot(rl)) };
        let t = st[i + 1].t;
        r = (r - t * r.dot(t)).normalize_or(r);
        let f = DMat3::from_cols(t, r, t.cross(r));
        out.push(f * f0.transpose());
    }
    out
}
