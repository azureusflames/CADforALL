//! Detail views: circular crop of parent geometry.

use crate::geometry::{HatchRegion, Polyline2, ViewGeometry};
use cad_core::DVec2;

/// Parameter intervals of segment a→b inside the circle.
fn inside_intervals(a: DVec2, b: DVec2, c: DVec2, r: f64) -> Option<(f64, f64)> {
    let d = b - a;
    let f = a - c;
    let qa = d.length_squared();
    if qa == 0.0 {
        return (f.length() <= r).then_some((0.0, 1.0));
    }
    let qb = 2.0 * f.dot(d);
    let qc = f.length_squared() - r * r;
    let disc = qb * qb - 4.0 * qa * qc;
    if disc <= 0.0 {
        return None;
    }
    let sq = disc.sqrt();
    let t0 = ((-qb - sq) / (2.0 * qa)).max(0.0);
    let t1 = ((-qb + sq) / (2.0 * qa)).min(1.0);
    (t1 > t0).then_some((t0, t1))
}

/// Clip polylines to a circle.
pub fn clip_polylines(lines: &[Polyline2], c: DVec2, r: f64) -> Vec<Polyline2> {
    let mut out = Vec::new();
    for l in lines {
        let mut cur: Vec<DVec2> = Vec::new();
        for w in l.points.windows(2) {
            let Some((t0, t1)) = inside_intervals(w[0], w[1], c, r) else {
                if cur.len() >= 2 {
                    out.push(Polyline2::new(std::mem::take(&mut cur)));
                }
                cur.clear();
                continue;
            };
            let (p0, p1) = (w[0] + (w[1] - w[0]) * t0, w[0] + (w[1] - w[0]) * t1);
            if cur.last().is_none_or(|q| (*q - p0).length() > 1e-12) {
                if cur.len() >= 2 {
                    out.push(Polyline2::new(std::mem::take(&mut cur)));
                }
                cur = vec![p0];
            }
            cur.push(p1);
            if t1 < 1.0 {
                out.push(Polyline2::new(std::mem::take(&mut cur)));
            }
        }
        if cur.len() >= 2 {
            out.push(Polyline2::new(cur));
        }
    }
    out
}

/// Sutherland–Hodgman clip of a polygon against a convex polygon (CCW).
fn clip_polygon(subject: &[DVec2], clip: &[DVec2]) -> Vec<DVec2> {
    let mut out = subject.to_vec();
    for i in 0..clip.len() {
        let (a, b) = (clip[i], clip[(i + 1) % clip.len()]);
        let inside = |p: DVec2| (b - a).perp_dot(p - a) >= 0.0;
        let input = std::mem::take(&mut out);
        for j in 0..input.len() {
            let (p, q) = (input[j], input[(j + 1) % input.len()]);
            let (ip, iq) = (inside(p), inside(q));
            if ip {
                out.push(p);
            }
            if ip != iq {
                let (dp, dq) = ((b - a).perp_dot(p - a), (b - a).perp_dot(q - a));
                out.push(p + (q - p) * (dp / (dp - dq)));
            }
        }
        if out.is_empty() {
            break;
        }
    }
    out
}

/// Crop a parent's geometry to a circle and re-center it on the circle center.
pub fn crop(parent: &ViewGeometry, center: DVec2, radius: f64) -> ViewGeometry {
    let shift = |ls: Vec<Polyline2>| {
        ls.into_iter().map(|l| Polyline2::new(l.points.into_iter().map(|p| p - center).collect())).collect::<Vec<_>>()
    };
    let circle: Vec<DVec2> = (0..96)
        .map(|k| {
            let a = k as f64 / 96.0 * std::f64::consts::TAU;
            center + DVec2::new(a.cos(), a.sin()) * radius
        })
        .collect();
    let regions = parent
        .section_hatch_regions
        .iter()
        .map(|r| HatchRegion {
            loops: r
                .loops
                .iter()
                .map(|l| clip_polygon(l, &circle).into_iter().map(|p| p - center).collect::<Vec<_>>())
                .filter(|l| l.len() >= 3)
                .collect(),
            pattern: r.pattern,
        })
        .filter(|r| !r.loops.is_empty())
        .collect();
    ViewGeometry {
        visible: shift(clip_polylines(&parent.visible, center, radius)),
        hidden: shift(clip_polylines(&parent.hidden, center, radius)),
        silhouettes: shift(clip_polylines(&parent.silhouettes, center, radius)),
        thin: shift(clip_polylines(&parent.thin, center, radius)),
        section_hatch_regions: regions,
        crop_circle: Some((DVec2::ZERO, radius)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clip_line_through_circle() {
        let l = Polyline2::new(vec![DVec2::new(-10.0, 0.0), DVec2::new(10.0, 0.0)]);
        let r = clip_polylines(&[l], DVec2::ZERO, 2.0);
        assert_eq!(r.len(), 1);
        assert!((r[0].length() - 4.0).abs() < 1e-9);
    }
}
