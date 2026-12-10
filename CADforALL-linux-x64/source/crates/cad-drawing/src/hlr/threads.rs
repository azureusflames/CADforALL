//! Cosmetic threads in views (ISO 6410): a thin line at the thread root
//! (external) or major diameter (internal) along both silhouette sides, or
//! a thin ¾ circle in end views. Visibility is decided on a proxy on the
//! threaded surface itself (the thin line usually lies inside material),
//! hidden pieces become dashed hidden lines.

use super::classify::{classify, Context, Seg};
use super::HlrOptions;
use crate::geometry::{Polyline2, ThreadMark, ViewGeometry};
use crate::view::ViewFrame;
use cad_core::{DVec2, DVec3};
use std::f64::consts::{FRAC_PI_2, TAU};

/// (thin line, proxy line on the surface) pairs of 3D points.
fn lines(m: &ThreadMark, frame: &ViewFrame) -> Vec<(Vec<DVec3>, Vec<DVec3>)> {
    let d = m.dir.normalize();
    let toward = frame.dir * (1e-3 * m.surface_radius.max(0.01));
    let end = m.origin + d * m.length;
    if d.dot(frame.dir).abs() > 0.999 {
        // End view: ¾ circle at the end nearer to the viewer, open in the
        // upper-right quadrant.
        let c = if end.dot(frame.dir) > m.origin.dot(frame.dir) { end } else { m.origin };
        let pts: Vec<DVec3> = (0..=36)
            .map(|i| {
                let a = FRAC_PI_2 + 0.75 * TAU * i as f64 / 36.0;
                c + (frame.right * a.cos() + frame.up * a.sin()) * m.thin_radius
            })
            .collect();
        let proxy = pts.iter().map(|p| *p + toward).collect();
        return vec![(pts, proxy)];
    }
    let u = d.cross(frame.dir).normalize();
    let w = (frame.dir - d * d.dot(frame.dir)).normalize();
    let mut out = Vec::new();
    for s in [1.0, -1.0] {
        let thin = vec![m.origin + u * (s * m.thin_radius), end + u * (s * m.thin_radius)];
        let on_surface = (u * (s * 0.5) + w * 0.866) * m.surface_radius;
        let proxy = vec![m.origin + on_surface + toward, end + on_surface + toward];
        out.push((thin, proxy));
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub fn add_threads(ctx: &Context, marks: &[ThreadMark], frame: &ViewFrame, anchor: DVec3, opts: &HlrOptions, stamp: &mut [u32], first_id: u32, g: &mut ViewGeometry) {
    let mut id = first_id;
    for m in marks {
        for (thin, proxy) in lines(m, frame) {
            for k in 1..thin.len() {
                let (a, b) = (frame.project(thin[k - 1], anchor), frame.project(thin[k], anchor));
                let seg = Seg { a: frame.project(proxy[k - 1], anchor), b: frame.project(proxy[k], anchor), da: frame.depth(proxy[k - 1], anchor), db: frame.depth(proxy[k], anchor) };
                id = id.wrapping_add(1);
                for (t0, t1, hidden) in classify(ctx, &seg, stamp, id) {
                    let piece = Polyline2::new(vec![a + (b - a) * t0, a + (b - a) * t1]);
                    if hidden {
                        if opts.show_hidden {
                            g.hidden.push(piece);
                        }
                    } else {
                        g.thin.push(piece);
                    }
                }
            }
        }
    }
    merge_runs(&mut g.thin);
}

/// Join consecutive pieces that share end points (keeps output small).
fn merge_runs(v: &mut Vec<Polyline2>) {
    let mut out: Vec<Polyline2> = Vec::new();
    for p in v.drain(..) {
        if let Some(last) = out.last_mut()
            && let (Some(e), Some(s)) = (last.points.last(), p.points.first())
            && (*e - *s).length() < 1e-9
        {
            last.points.extend(p.points.into_iter().skip(1));
            continue;
        }
        out.push(p);
    }
    *v = out;
    let _ = DVec2::ZERO;
}

#[cfg(test)]
mod tests {
    use crate::test_meshes::tube;
    use crate::*;
    use cad_core::{DVec2, DVec3};

    /// Tube Ø20 (outer, z −15…15) with a cosmetic external thread on the
    /// outside: thin root lines in the front view, ¾ circle in the top view.
    #[test]
    fn thread_marks_in_front_and_top_views() {
        let mut body = SourceBody::new(tube(10.0, 4.0, 30.0, 64));
        body.threads.push(ThreadMark { origin: DVec3::new(0.0, 0.0, 15.0), dir: DVec3::NEG_Z, surface_radius: 10.0, thin_radius: 8.8, length: 15.0 });
        let mut d = Drawing::new(Sheet::default());
        let front = d.add_base_view(ViewOrientation::Front, DVec2::new(100.0, 150.0), 1.0);
        let top = d.add_base_view(ViewOrientation::Top, DVec2::new(200.0, 150.0), 1.0);
        let g = d.compute_view(front, std::slice::from_ref(&body)).unwrap();
        let thin: f64 = g.thin.iter().map(|l| l.length()).sum();
        assert!((thin - 30.0).abs() < 0.5, "front thin length {thin}");
        let g = d.compute_view(top, std::slice::from_ref(&body)).unwrap();
        let thin: f64 = g.thin.iter().map(|l| l.length()).sum();
        let arc = 0.75 * std::f64::consts::TAU * 8.8;
        assert!((thin - arc).abs() < 0.5, "top thin length {thin} vs {arc}");
        // Internal thread in the bore: hidden (dashed) in the front view.
        let mut body2 = SourceBody::new(tube(10.0, 4.0, 30.0, 64));
        body2.threads.push(ThreadMark { origin: DVec3::new(0.0, 0.0, 15.0), dir: DVec3::NEG_Z, surface_radius: 4.0, thin_radius: 4.8, length: 10.0 });
        d.view_mut(front).unwrap().show_hidden = true;
        let g0 = d.compute_view(front, &[SourceBody::new(tube(10.0, 4.0, 30.0, 64))]).unwrap();
        let g = d.compute_view(front, &[body2]).unwrap();
        assert!(g.thin.is_empty(), "{:?}", g.thin);
        let hid = |g: &ViewGeometry| g.hidden.iter().map(|l| l.length()).sum::<f64>();
        assert!((hid(&g) - hid(&g0) - 20.0).abs() < 0.5, "{} {}", hid(&g), hid(&g0));
        let svg = d.to_svg(&[body]).unwrap();
        assert!(svg.contains("polyline") || svg.contains("path"));
    }
}
