//! Sweep of planar regions along a path of 3D curves.

use super::common::{cap_tag, internal_edges, regions_bbox, sample_regions, side_tag};
use super::path::{chain_curves, rmf_rotations, sample_path, PathStation};
use crate::error::{invalid, KResult};
use crate::solid::Solid;
use crate::tess::{triangulate_polygon, SampledRegion, ShellBuilder, TessParams};
use cad_core::{DMat3, DQuat, DVec3, Plane};
use cad_geom::{Curve3, NurbsSurface, Region2, Surface};
use std::collections::{HashMap, HashSet};

type StationTransform = Box<dyn Fn(DVec3) -> DVec3>;

fn station_transforms(st: &[PathStation], total: f64, closed: bool, keep_orientation: bool, twist: f64) -> Vec<StationTransform> {
    let mut rots = if keep_orientation { vec![DMat3::IDENTITY; st.len()] } else { rmf_rotations(st) };
    if closed && !keep_orientation {
        let mut ext = st.to_vec();
        ext.push(st[0]);
        ext.last_mut().unwrap().s = total;
        let r = rmf_rotations(&ext);
        let rl = *r.last().unwrap();
        let x = cad_core::any_perpendicular(st[0].t);
        let y = rl * x;
        let phi = x.cross(y).dot(st[0].t).atan2(x.dot(y));
        for (i, q) in rots.iter_mut().enumerate() {
            *q = DMat3::from_quat(DQuat::from_axis_angle(st[i].t, -phi * st[i].s / total)) * *q;
        }
    }
    let p0 = st[0].p;
    st.iter()
        .zip(&rots)
        .map(|(s, q)| {
            let tw = DMat3::from_quat(DQuat::from_axis_angle(s.t, twist * s.s / total));
            let m = tw * *q;
            let (pi, miter) = (s.p, s.miter);
            Box::new(move |x: DVec3| {
                let mut v = m * (x - p0);
                if let Some((b, k)) = miter {
                    v += b * ((k - 1.0) * v.dot(b));
                }
                pi + v
            }) as StationTransform
        })
        .collect()
}

fn emit_sweep_caps(feature: u64, ri: usize, r: &SampledRegion, plane: &Plane, xf: &[StationTransform], ids: &[Vec<Vec<u32>>], b: &mut ShellBuilder) {
    let ns = xf.len();
    let tris = triangulate_polygon(&r.polygons());
    for (k, is_end) in [(0usize, false), (ns - 1, true)] {
        let o = xf[k](plane.origin);
        let n = (xf[k](plane.origin + plane.normal) - o).normalize();
        let x = xf[k](plane.origin + plane.x_dir) - o;
        let f = b.add_face(cap_tag(feature, is_end, ri), Surface::Plane(Plane::new(o, n, x)));
        let flat: Vec<u32> = ids.iter().flat_map(|l| l[k].iter().copied()).collect();
        for t in &tris {
            let (x0, x1, x2) = (flat[t[0]], flat[t[1]], flat[t[2]]);
            if is_end { b.tri(x0, x1, x2, f) } else { b.tri(x0, x2, x1, f) }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_sweep_sides(
    feature: u64,
    ri: usize,
    r: &SampledRegion,
    ns: usize,
    closed: bool,
    internal: &HashSet<(usize, usize, usize)>,
    ids: &[Vec<Vec<u32>>],
    b: &mut ShellBuilder,
) {
    for (li, l) in r.loops.iter().enumerate() {
        let np = l.points.len();
        let mut face_of: HashMap<usize, u32> = HashMap::new();
        for i in 0..np {
            if internal.contains(&(ri, li, i)) {
                continue;
            }
            let si = l.edge_segment[i];
            let f = *face_of.entry(si).or_insert_with(|| {
                let idx: Vec<usize> = (0..np).filter(|&k| l.edge_segment[k] == si).chain([(i_last(l, si) + 1) % np]).collect();
                let grid: Vec<Vec<DVec3>> = (0..ns)
                    .chain(closed.then_some(0))
                    .map(|k| idx.iter().map(|&p| b.position(ids[li][k][p])).collect())
                    .collect();
                b.add_face(side_tag(feature, l.segments[si].0), Surface::Nurbs(NurbsSurface::from_grid_bilinear(&grid)))
            });
            let j = (i + 1) % np;
            let nk = if closed { ns } else { ns - 1 };
            for k in 0..nk {
                let k2 = (k + 1) % ns;
                b.quad(ids[li][k][i], ids[li][k][j], ids[li][k2][j], ids[li][k2][i], f);
            }
        }
    }
}

/// Sweep `regions` along `path`. The profile stays where it is at the path
/// start and is carried along with rotation-minimising frames (or only
/// translated when `keep_orientation`); `twist` (radians) is applied
/// linearly along the path. Sharp path corners are mitred.
pub fn sweep(feature: u64, plane: &Plane, regions: &[Region2], path: &[Curve3], keep_orientation: bool, twist: f64) -> KResult<Solid> {
    if !twist.is_finite() {
        return invalid("sweep twist must be finite");
    }
    let pb = regions_bbox(regions);
    let plen: f64 = path.iter().map(|c| c.length()).sum();
    if !plen.is_finite() {
        return invalid("sweep path coordinates must be finite");
    }
    let size = pb.diagonal().max(plen).max(1e-6);
    let curves = chain_curves(path, size * 1e-6)?;
    if plen < size * 1e-9 {
        return invalid("sweep path has zero length");
    }
    if let [Curve3::Line { a, b }] = curves.as_slice()
        && twist == 0.0
        && (*b - *a).dot(plane.normal).abs() > 1e-9 * (*b - *a).length()
    {
        return super::extrude::extrude(feature, plane, regions, *b - *a, 0.0, (*b - *a).length(), 0.0);
    }
    let tp = TessParams::for_size(size);
    let max_seg = if twist != 0.0 { plen * tp.angle_tol / twist.abs() } else { f64::INFINITY };
    let closed = (curves[0].start() - curves.last().unwrap().end()).length() < size * 1e-7;
    let mut st = sample_path(&curves, &tp, max_seg, closed)?;
    if closed {
        st.pop();
    }
    if st.len() < if closed { 3 } else { 2 } {
        return invalid("sweep path has too few stations");
    }
    let total = if closed { st.last().unwrap().s + (st[0].p - st.last().unwrap().p).length() } else { st.last().unwrap().s }.max(1e-12);
    let xf = station_transforms(&st, total, closed, keep_orientation, twist);
    let sampled = sample_regions(regions, &tp)?;
    let internal = internal_edges(&sampled, size * 1e-9);
    let mut b = ShellBuilder::new(size * 1e-9);
    let ns = st.len();
    for (ri, r) in sampled.iter().enumerate() {
        let ids: Vec<Vec<Vec<u32>>> = r
            .loops
            .iter()
            .map(|l| xf.iter().map(|f| l.points.iter().map(|p| b.vertex(f(plane.to_world(*p)))).collect()).collect())
            .collect();
        if !closed {
            emit_sweep_caps(feature, ri, r, plane, &xf, &ids, &mut b);
        }
        emit_sweep_sides(feature, ri, r, ns, closed, &internal, &ids, &mut b);
    }
    let mut s = b.finish()?;
    s.exact = false;
    Ok(s)
}

fn i_last(l: &crate::tess::SampledLoop, si: usize) -> usize {
    (0..l.points.len()).rev().find(|&k| l.edge_segment[k] == si).unwrap_or(0)
}
