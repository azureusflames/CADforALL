//! Cosmetic threads in `render_view`: dashed thread-root lines and end
//! circles drawn on top of the shaded model.

use super::raster::Rgb;
use cad_core::DVec3;
use cad_model::RegenState;

const THREAD: Rgb = [200, 40, 40];

/// Split a polyline into dashes of `dash` length (gaps of `gap`).
pub fn dashes(pts: &[DVec3], dash: f64, gap: f64) -> Vec<Vec<DVec3>> {
    let mut out = Vec::new();
    let (mut cur, mut on, mut left) = (vec![pts[0]], true, dash);
    for w in pts.windows(2) {
        let (mut a, b) = (w[0], w[1]);
        let mut seg = (b - a).length();
        while seg > 1e-12 {
            let step = left.min(seg);
            let p = a + (b - a).normalize() * step;
            if on {
                cur.push(p);
            }
            seg -= step;
            left -= step;
            a = p;
            if left <= 1e-12 {
                if on && cur.len() > 1 {
                    out.push(std::mem::take(&mut cur));
                }
                on = !on;
                left = if on { dash } else { gap };
                cur = vec![a];
            }
        }
    }
    if on && cur.len() > 1 {
        out.push(cur);
    }
    out
}

/// Dashed overlay lines for every cosmetic thread, seen along `view_dir`.
pub fn thread_lines(state: &RegenState, view_dir: DVec3) -> Vec<(Vec<DVec3>, Rgb, f64, bool)> {
    let mut out = Vec::new();
    for t in &state.cosmetic_threads {
        let dash = (t.pitch * 1.5).max(0.3);
        for l in t.view_lines(view_dir) {
            for d in dashes(&l, dash, dash * 0.6) {
                out.push((d, THREAD, 1.4, true));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dash_pattern() {
        let d = dashes(&[DVec3::ZERO, DVec3::X * 10.0], 2.0, 1.0);
        assert_eq!(d.len(), 4); // 0-2, 3-5, 6-8, 9-10
        assert!((d[1][0].x - 3.0).abs() < 1e-9);
    }
}
