//! Loft through planar single-loop sections.

use super::common::cap_tag;
use super::resample::{best_shift, resample_open};
use crate::error::{invalid, KResult};
use crate::solid::Solid;
use crate::tess::profile::sample_curve2;
use crate::tess::{triangulate_polygon, ShellBuilder, TessParams};
use cad_core::{DVec3, FaceTag, Plane, Role};
use cad_geom::{NurbsSurface, Region2, Surface};

/// Loft through `sections` (each a plane + single-loop region). Loops are
/// resampled to equal point counts: segment by segment when every section
/// has the same number of segments (one side face per segment, tagged with
/// the first section's segment sources), otherwise as a whole loop (one
/// side face) with the start point aligned by best fit. With three or more
/// sections the surface interpolates them (Catmull-Rom). `closed` connects
/// the last section back to the first (no caps).
pub fn loft(feature: u64, sections: &[(Plane, Region2)], closed: bool) -> KResult<Solid> {
    if sections.len() < 2 {
        return invalid("loft needs at least two sections");
    }
    if sections.iter().any(|(pl, r)| !pl.origin.is_finite() || !pl.normal.is_finite() || !r.holes.is_empty() || r.outer.segments.is_empty()) {
        return invalid("loft sections must be finite single loops");
    }
    let mut bb = cad_core::BBox3::EMPTY;
    for (pl, r) in sections {
        for s in &r.outer.segments {
            for i in 0..=4 {
                bb.extend(pl.to_world(s.curve.point_at(i as f64 / 4.0)));
            }
        }
    }
    let size = bb.diagonal().max(1e-6);
    let tp = TessParams::for_size(size);
    let per_segment = sections.iter().all(|(_, r)| r.outer.segments.len() == sections[0].1.outer.segments.len());
    // 3D sample loops per section, split into runs (one per side face), all
    // oriented consistently along the 3D loft progression.
    let mut ref_dir: Option<DVec3> = None;
    let first_center = loop_centroid_3d(&sections[0].0, &sections[0].1);
    let second_center = loop_centroid_3d(&sections[1].0, &sections[1].1);
    let travel0 = second_center - first_center;
    if travel0.length_squared() > 1e-18 {
        ref_dir = Some(travel0);
    }
    let mut runs: Vec<Vec<Vec<DVec3>>> = Vec::with_capacity(sections.len());
    let mut first_sources: Vec<u64> = Vec::new();
    for (idx, (pl, r)) in sections.iter().enumerate() {
        let want = if idx == 0 {
            ref_dir.unwrap_or(pl.normal)
        } else {
            let cur_c = loop_centroid_3d(pl, r);
            let prev_c = loop_centroid_3d(&sections[idx - 1].0, &sections[idx - 1].1);
            let step = cur_c - prev_c;
            if step.length_squared() > 1e-18 { step } else { ref_dir.unwrap_or(pl.normal) }
        };
        let (sec_runs, sources, n3) = loop_runs(pl, r, &tp, want);
        if n3.length_squared() > 1e-18 {
            ref_dir = Some(n3);
        }
        if idx == 0 {
            first_sources = sources;
        }
        runs.push(sec_runs);
    }
    let mut rings: Vec<Vec<DVec3>> = Vec::new();
    let mut run_of_point: Vec<usize> = Vec::new();
    if per_segment {
        let nseg = runs[0].len();
        let counts: Vec<usize> = (0..nseg).map(|k| runs.iter().map(|r| r[k].len()).max().unwrap().max(2) - 1).collect();
        for r in &runs {
            let mut ring = Vec::new();
            for (k, run) in r.iter().enumerate() {
                ring.extend(resample_open(run, counts[k]));
            }
            rings.push(ring);
        }
        for (k, c) in counts.iter().enumerate() {
            run_of_point.extend(std::iter::repeat_n(k, *c));
        }
    } else {
        let n = runs.iter().map(|r| r.iter().map(|x| x.len() - 1).sum::<usize>()).max().unwrap().max(3);
        for r in &runs {
            let mut poly: Vec<DVec3> = Vec::new();
            for run in r {
                let skip = if poly.is_empty() { 0 } else { 1 };
                poly.extend(run.iter().skip(skip));
            }
            rings.push(resample_open(&poly, n));
        }
        for i in 1..rings.len() {
            let sh = best_shift(&rings[i - 1], &rings[i]);
            rings[i].rotate_left(sh);
        }
        run_of_point = vec![0; n];
    }
    let stations = interpolate(&rings, closed);
    build(&LoftBuild {
        feature,
        sections,
        sources: &first_sources,
        st: &stations,
        run_of: &run_of_point,
        per_seg: per_segment,
        closed,
        size,
    })
}

fn loop_centroid_3d(pl: &Plane, r: &Region2) -> DVec3 {
    let mut sum = DVec3::ZERO;
    let mut cnt = 0usize;
    for s in &r.outer.segments {
        for i in 0..4 {
            sum += pl.to_world(s.curve.point_at(i as f64 / 4.0));
            cnt += 1;
        }
    }
    if cnt == 0 { pl.origin } else { sum / cnt as f64 }
}

/// Sampled 3D runs (one per segment, endpoints included), oriented so the 3D
/// Newell normal aligns with `want_dir` (the loft progression direction).
fn loop_runs(pl: &Plane, r: &Region2, tp: &TessParams, want_dir: DVec3) -> (Vec<Vec<DVec3>>, Vec<u64>, DVec3) {
    let mut l = r.outer.clone();
    if l.signed_area(tp.chord_tol) < 0.0 {
        l.reverse();
    }
    // In local 2D CCW winding, the 3D right-hand Newell normal points along `+pl.normal`.
    if pl.normal.dot(want_dir) < 0.0 {
        l.reverse();
    }
    let sources: Vec<u64> = l.segments.iter().map(|s| s.source).collect();
    let runs: Vec<Vec<DVec3>> =
        l.segments.iter().map(|s| sample_curve2(&s.curve, tp).into_iter().map(|p| pl.to_world(p)).collect()).collect();
    let n3 = if pl.normal.dot(want_dir) < 0.0 { -pl.normal } else { pl.normal };
    (runs, sources, n3)
}

/// Rings through the sections; Catmull-Rom with intermediate rings for 3+ sections.
fn interpolate(rings: &[Vec<DVec3>], closed: bool) -> Vec<Vec<DVec3>> {
    let n = rings.len();
    if n == 2 && !closed {
        return rings.to_vec();
    }
    let sub = 8;
    let spans = if closed { n } else { n - 1 };
    let get = |i: isize| -> &Vec<DVec3> {
        if closed { &rings[i.rem_euclid(n as isize) as usize] } else { &rings[i.clamp(0, n as isize - 1) as usize] }
    };
    let mut out = Vec::new();
    for s in 0..spans {
        let (p0, p1, p2, p3) = (get(s as isize - 1), get(s as isize), get(s as isize + 1), get(s as isize + 2));
        for k in 0..sub {
            let t = k as f64 / sub as f64;
            let (t2, t3) = (t * t, t * t * t);
            out.push(
                (0..p1.len())
                    .map(|i| {
                        (p1[i] * 2.0 + (p2[i] - p0[i]) * t + (p0[i] * 2.0 - p1[i] * 5.0 + p2[i] * 4.0 - p3[i]) * t2
                            + (p1[i] * 3.0 - p0[i] - p2[i] * 3.0 + p3[i]) * t3)
                            * 0.5
                    })
                    .collect(),
            );
        }
    }
    if !closed {
        out.push(rings[n - 1].clone());
    }
    out
}

struct LoftBuild<'a> {
    feature: u64,
    sections: &'a [(Plane, Region2)],
    sources: &'a [u64],
    st: &'a [Vec<DVec3>],
    run_of: &'a [usize],
    per_seg: bool,
    closed: bool,
    size: f64,
}

fn build(lb: &LoftBuild<'_>) -> KResult<Solid> {
    let LoftBuild { feature, sections, sources, st, run_of, per_seg, closed, size } = *lb;
    let mut b = ShellBuilder::new(size * 1e-9);
    let ids: Vec<Vec<u32>> = st.iter().map(|r| r.iter().map(|p| b.vertex(*p)).collect()).collect();
    let np = st[0].len();
    let ns = st.len();
    let nruns = run_of.iter().max().map_or(1, |m| m + 1);
    let mut counters = std::collections::HashMap::new();
    let mut faces = Vec::new();
    for k in 0..nruns {
        let pts: Vec<usize> = (0..np).filter(|&i| run_of[i] == k).chain([(run_of.iter().rposition(|&r| r == k).unwrap() + 1) % np]).collect();
        let grid: Vec<Vec<DVec3>> = st.iter().map(|r| pts.iter().map(|&i| r[i]).collect()).collect();
        let tag = if per_seg {
            let src = sources[k];
            let c = counters.entry(src).or_insert(0u32);
            *c += 1;
            FaceTag::new(feature, Role::Side, src, *c - 1)
        } else {
            FaceTag::new(feature, Role::Side, 0, 0)
        };
        faces.push(b.add_face(tag, Surface::Nurbs(NurbsSurface::from_grid_bilinear(&grid))));
    }
    let nk = if closed { ns } else { ns - 1 };
    for k in 0..nk {
        let k2 = (k + 1) % ns;
        for i in 0..np {
            let j = (i + 1) % np;
            b.quad(ids[k][i], ids[k][j], ids[k2][j], ids[k2][i], faces[run_of[i]]);
        }
    }
    if !closed {
        let centroid = |r: &Vec<DVec3>| r.iter().copied().sum::<DVec3>() / r.len() as f64;
        for (k, nb, is_end, pl) in [(0usize, 1usize, false, &sections[0].0), (ns - 1, ns - 2, true, &sections[sections.len() - 1].0)] {
            let poly: Vec<_> = st[k].iter().map(|p| pl.to_local(*p)).collect();
            let f = b.add_face(cap_tag(feature, is_end, 0), Surface::Plane(*pl));
            // Cap normal must point away from the neighbouring ring.
            let away = centroid(&st[k]) - centroid(&st[nb]);
            for t in triangulate_polygon(&[poly]) {
                let (x, y, z) = (ids[k][t[0]], ids[k][t[1]], ids[k][t[2]]);
                let n = (st[k][t[1]] - st[k][t[0]]).cross(st[k][t[2]] - st[k][t[0]]);
                if n.dot(away) > 0.0 { b.tri(x, y, z, f) } else { b.tri(x, z, y, f) }
            }
        }
    }
    let mut s = b.finish()?;
    s.exact = false;
    Ok(s)
}
