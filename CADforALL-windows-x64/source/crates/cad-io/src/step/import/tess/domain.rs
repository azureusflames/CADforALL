//! Face boundary loops in parameter space: unwrapping across seams,
//! singular points (poles/apex) and closure into polygon domains.

use super::Pool;
use crate::step::import::geom::Surface;
use cad_core::{DVec2, DVec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UvPt {
    pub uv: DVec2,
    pub idx: u32,
}

fn ax(p: DVec2, a: usize) -> f64 {
    if a == 0 { p.x } else { p.y }
}
fn set_ax(p: &mut DVec2, a: usize, v: f64) {
    if a == 0 { p.x = v } else { p.y = v }
}
pub fn nearest(x: f64, r: f64, per: f64) -> f64 {
    x + per * ((r - x) / per).round()
}

/// Is the surface degenerate along `axis` at `uv` (pole, apex)?
fn singular(s: &Surface, uv: DVec2, axis: usize, scale: f64) -> bool {
    let h = 1e-4;
    let mut a = uv;
    let mut b = uv;
    set_ax(&mut a, axis, ax(uv, axis) - h);
    set_ax(&mut b, axis, ax(uv, axis) + h);
    (s.eval(b.x, b.y) - s.eval(a.x, a.y)).length() < 1e-9 * scale
}

/// Map a loop of pool vertices to parameter space.
pub fn map_loop(s: &Surface, lp: &[u32], pool: &Pool, scale: f64) -> Vec<UvPt> {
    let mut hint = None;
    let mut pts: Vec<UvPt> = lp
        .iter()
        .map(|&i| {
            let (u, v) = s.inverse(pool.pos[i as usize], hint);
            hint = Some((u, v));
            UvPt { uv: DVec2::new(u, v), idx: i }
        })
        .collect();
    let periods = s.periods();
    let sing_of = |pts: &[UvPt], axis: usize| -> Vec<bool> { pts.iter().map(|p| singular(s, p.uv, axis, scale)).collect() };
    for axis in 0..2 {
        let per = if axis == 0 { periods.0 } else { periods.1 };
        if let Some(per) = per {
            let sing = sing_of(&pts, axis);
            let mut last: Option<f64> = None;
            for (p, &sg) in pts.iter_mut().zip(&sing) {
                if sg {
                    continue;
                }
                let v = ax(p.uv, axis);
                let nv = last.map(|l| nearest(v, l, per)).unwrap_or(v);
                set_ax(&mut p.uv, axis, nv);
                last = Some(nv);
            }
        }
    }
    if let Some(per) = periods.0 {
        let s0 = sing_of(&pts, 0);
        let s1 = sing_of(&pts, 1);
        let sing: Vec<bool> = s0.iter().zip(&s1).map(|(a, b)| *a || *b).collect();
        retrace_seam(&mut pts, &sing, 0, per);
    }
    for axis in 0..2 {
        let sing = sing_of(&pts, axis);
        if sing.iter().any(|&x| x) {
            if sing.iter().all(|&x| x) {
                return Vec::new();
            }
            pts = split_singular(&pts, &sing, axis);
        }
    }
    pts
}

/// A seam edge used twice in a row with nothing in between (e.g. a full
/// sphere bounded only by its meridian seam, the OCCT convention) unwraps
/// onto itself; the second traversal belongs one period further.
fn retrace_seam(pts: &mut [UvPt], sing: &[bool], axis: usize, per: f64) {
    let mut first: std::collections::HashMap<u32, (usize, DVec2)> = std::collections::HashMap::new();
    for k in 0..pts.len() {
        if sing[k] {
            continue;
        }
        let v = pts[k].uv;
        match first.get(&pts[k].idx) {
            // Retracing: the next point is the one before the first visit.
            Some(&(j, u)) if (u - v).length() < 1e-9 * per && j >= 1 && k + 1 < pts.len() && pts[k + 1].idx == pts[j - 1].idx => {
                for p in pts[k..].iter_mut() {
                    let w = ax(p.uv, axis) + per;
                    set_ax(&mut p.uv, axis, w);
                }
                return;
            }
            Some(_) => {}
            None => {
                first.insert(pts[k].idx, (k, v));
            }
        }
    }
}

/// Replace singular points by two points taking the neighbours' coordinate.
fn split_singular(pts: &[UvPt], sing: &[bool], axis: usize) -> Vec<UvPt> {
    let n = pts.len();
    let mut out = Vec::with_capacity(n + 4);
    for i in 0..n {
        if !sing[i] {
            out.push(pts[i]);
            continue;
        }
        let prev = (1..n).map(|k| (i + n - k) % n).find(|&j| !sing[j]).unwrap_or(i);
        let next = (1..n).map(|k| (i + k) % n).find(|&j| !sing[j]).unwrap_or(i);
        let (a, b) = (ax(pts[prev].uv, axis), ax(pts[next].uv, axis));
        let mut p = pts[i];
        set_ax(&mut p.uv, axis, a);
        out.push(p);
        if (a - b).abs() > 1e-12 {
            set_ax(&mut p.uv, axis, b);
            out.push(p);
        }
    }
    out
}

/// Number of periods a closed loop winds around `axis`.
pub fn winding(lp: &[UvPt], axis: usize, per: f64) -> i64 {
    if lp.len() < 2 {
        return 0;
    }
    let first = ax(lp[0].uv, axis);
    let last = ax(lp[lp.len() - 1].uv, axis);
    let total = last - first + (nearest(first, last, per) - last);
    (total / per).round() as i64
}

fn shift(lp: &mut [UvPt], axis: usize, d: f64) {
    for p in lp {
        let v = ax(p.uv, axis) + d;
        set_ax(&mut p.uv, axis, v);
    }
}

fn center(lp: &[UvPt], axis: usize) -> f64 {
    let (lo, hi) = lp.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(ax(p.uv, axis)), hi.max(ax(p.uv, axis))));
    0.5 * (lo + hi)
}

/// Shift loops by whole periods so they lie in the window starting at `start`.
fn into_window(loops: &mut [Vec<UvPt>], axis: usize, start: f64, per: f64) {
    for l in loops {
        let k = ((center(l, axis) - start) / per).floor();
        shift(l, axis, -k * per);
    }
}

fn swap_all(loops: &mut [Vec<UvPt>]) {
    for l in loops {
        for p in l.iter_mut() {
            p.uv = DVec2::new(p.uv.y, p.uv.x);
        }
    }
}

/// Close mapped loops into polygon domains. `sense`: face normal equals the
/// surface normal. `step`: sampling step along a closing pole/limit line.
pub fn build_domain(s: &Surface, sense: bool, mut loops: Vec<Vec<UvPt>>, pool: &mut Pool, step: DVec2) -> Option<Vec<Vec<UvPt>>> {
    let (pu, pv) = s.periods();
    let wind = |loops: &[Vec<UvPt>], axis: usize, per: Option<f64>| -> Vec<usize> {
        per.map(|p| (0..loops.len()).filter(|&i| winding(&loops[i], axis, p) != 0).collect()).unwrap_or_default()
    };
    let wu = wind(&loops, 0, pu);
    let wv = wind(&loops, 1, pv);
    if loops.is_empty() {
        return full_domain(s, pool, step);
    }
    match (wu.len(), wv.len()) {
        (0, 0) => {
            let outer = (0..loops.len()).max_by(|&a, &b| bbox_area(&loops[a]).total_cmp(&bbox_area(&loops[b])))?;
            for (axis, per) in [(0, pu), (1, pv)] {
                if let Some(per) = per {
                    let start = center(&loops[outer], axis) - per / 2.0;
                    into_window(&mut loops, axis, start, per);
                }
            }
            Some(loops)
        }
        (_, 0) => band(s, sense, loops, wu, 0, pu?, pool, step),
        (0, _) => {
            swap_all(&mut loops);
            let mut r = band(s, !sense, loops, wv, 1, pv?, pool, DVec2::new(step.y, step.x))?;
            swap_all(&mut r);
            Some(r)
        }
        _ => None,
    }
}

fn bbox_area(l: &[UvPt]) -> f64 {
    let (lo, hi) = l.iter().fold((DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)), |(lo, hi), p| (lo.min(p.uv), hi.max(p.uv)));
    (hi - lo).x * (hi - lo).y
}

/// Loops winding around u (coordinates already swapped so the winding axis
/// is u). `orig_axis` is the real axis of the winding (for natural limits).
#[allow(clippy::too_many_arguments)]
fn band(s: &Surface, sense: bool, mut loops: Vec<Vec<UvPt>>, w: Vec<usize>, orig_axis: usize, per: f64, pool: &mut Pool, step: DVec2) -> Option<Vec<Vec<UvPt>>> {
    let others: Vec<Vec<UvPt>> = (0..loops.len()).filter(|i| !w.contains(i)).map(|i| loops[i].clone()).collect();
    let mut a = loops[w[0]].clone();
    let ka = winding(&a, 0, per);
    if ka.abs() != 1 {
        return None;
    }
    let u0 = a[0].uv.x;
    let mut poly: Vec<UvPt>;
    match w.len() {
        2 => {
            if ka < 0 {
                a.reverse();
            }
            let u0 = a[0].uv.x;
            let mut b = std::mem::take(&mut loops[w[1]]);
            if winding(&b, 0, per) > 0 {
                b.reverse();
            }
            let start = (0..b.len()).min_by(|&i, &j| {
                let d = |k: usize| (nearest(b[k].uv.x, u0, per) - u0).abs();
                d(i).total_cmp(&d(j))
            })?;
            b.rotate_left(start);
            // Rotation breaks continuity at the old start: unwrap again.
            for k in 1..b.len() {
                b[k].uv.x = nearest(b[k].uv.x, b[k - 1].uv.x, per);
            }
            let target = u0 + per;
            let sh = nearest(b[0].uv.x, target, per) - b[0].uv.x;
            shift(&mut b, 0, sh);
            poly = a.clone();
            poly.push(UvPt { uv: a[0].uv + DVec2::new(per, 0.0), idx: a[0].idx });
            poly.extend(b.iter().copied());
            poly.push(UvPt { uv: b[0].uv - DVec2::new(per, 0.0), idx: b[0].idx });
        }
        1 => {
            let sgn = ka as f64;
            let lim_axis = 1 - orig_axis;
            let (lo, hi) = s.natural_limits(lim_axis);
            let plus = (ka > 0) == sense;
            let lim = if plus { hi.or(lo)? } else { lo.or(hi)? };
            poly = a.clone();
            let end_u = u0 + sgn * per;
            poly.push(UvPt { uv: DVec2::new(end_u, a[0].uv.y), idx: a[0].idx });
            let n = ((per / step.x.max(1e-9)).ceil() as usize).clamp(2, 512);
            let eval = |u: f64, v: f64| if orig_axis == 0 { s.eval(u, v) } else { s.eval(v, u) };
            let line: Vec<(f64, DVec3)> = (0..=n).map(|k| {
                let u = end_u + (u0 - end_u) * k as f64 / n as f64;
                (u, eval(u, lim))
            }).collect();
            let spread = line.iter().map(|(_, p)| (*p - line[0].1).length()).fold(0.0, f64::max);
            let pole = (spread < 1e-9 * (1.0 + line[0].1.length())).then(|| pool.add(line[0].1));
            for (u, p) in line {
                let idx = pole.unwrap_or_else(|| pool.add(p));
                poly.push(UvPt { uv: DVec2::new(u, lim), idx });
            }
        }
        _ => return None,
    }
    let start = poly.iter().map(|p| p.uv.x).fold(f64::INFINITY, f64::min);
    let mut out = vec![poly];
    let mut others = others;
    into_window(&mut others, 0, start, per);
    out.extend(others);
    Some(out)
}

/// Domain of a face without bounds: the full parameter rectangle.
fn full_domain(s: &Surface, pool: &mut Pool, step: DVec2) -> Option<Vec<Vec<UvPt>>> {
    let (pu, pv) = s.periods();
    let range = |axis: usize, per: Option<f64>| -> Option<(f64, f64)> {
        match (per, s.natural_limits(axis)) {
            (Some(p), _) => Some((0.0, p)),
            (None, (Some(a), Some(b))) => Some((a, b)),
            _ => None,
        }
    };
    let (u0, u1) = range(0, pu)?;
    let (v0, v1) = range(1, pv)?;
    let nu = (((u1 - u0) / step.x.max(1e-9)).ceil() as usize).clamp(2, 256);
    let nv = (((v1 - v0) / step.y.max(1e-9)).ceil() as usize).clamp(2, 256);
    let mut cache: Vec<(DVec3, u32)> = Vec::new();
    let mut idx = |u: f64, v: f64, pool: &mut Pool| -> u32 {
        // Periodic sides share vertices; singular sides collapse to one.
        let p = s.eval(u, v);
        if let Some(&(_, i)) = cache.iter().find(|(q, _)| (*q - p).length() < 1e-9 * (1.0 + p.length())) {
            return i;
        }
        let i = pool.add(p);
        cache.push((p, i));
        i
    };
    let mut poly = Vec::new();
    for k in 0..nu {
        let u = u0 + (u1 - u0) * k as f64 / nu as f64;
        poly.push(UvPt { uv: DVec2::new(u, v0), idx: idx(u, v0, pool) });
    }
    for k in 0..nv {
        let v = v0 + (v1 - v0) * k as f64 / nv as f64;
        poly.push(UvPt { uv: DVec2::new(u1, v), idx: idx(u1, v, pool) });
    }
    for k in 0..nu {
        let u = u1 - (u1 - u0) * k as f64 / nu as f64;
        poly.push(UvPt { uv: DVec2::new(u, v1), idx: idx(u, v1, pool) });
    }
    for k in 0..nv {
        let v = v1 - (v1 - v0) * k as f64 / nv as f64;
        poly.push(UvPt { uv: DVec2::new(u0, v), idx: idx(u0, v, pool) });
    }
    Some(vec![poly])
}
