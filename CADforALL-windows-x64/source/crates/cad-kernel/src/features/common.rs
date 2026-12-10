//! Helpers shared by the feature builders.

use crate::error::{KResult, KernelError};
use crate::tess::profile::SegmentId;
use crate::tess::{sample_region, SampledRegion, TessParams};
use cad_core::{BBox3, DVec2, DVec3, FaceTag, Plane, Role};
use cad_geom::{Curve2, Region2};
use std::collections::{HashMap, HashSet};

/// Bounding box of all regions in plane coordinates (as 3D with z = 0).
pub fn regions_bbox(regions: &[Region2]) -> BBox3 {
    let mut b = BBox3::EMPTY;
    for r in regions {
        for l in std::iter::once(&r.outer).chain(r.holes.iter()) {
            for s in &l.segments {
                for i in 0..=8 {
                    let p = s.curve.point_at(i as f64 / 8.0);
                    b.extend(DVec3::new(p.x, p.y, 0.0));
                }
            }
        }
    }
    b
}

/// Sample all regions with shared source counters.
pub fn sample_regions(regions: &[Region2], p: &TessParams) -> KResult<Vec<SampledRegion>> {
    if regions.is_empty() {
        return Err(KernelError::EmptyProfile);
    }
    let mut counters = HashMap::new();
    regions.iter().map(|r| sample_region(r, p, &mut counters)).collect()
}

fn qkey(p: DVec2, tol: f64) -> (i64, i64) {
    ((p.x / tol).round() as i64, (p.y / tol).round() as i64)
}

/// Polygon edges shared (in opposite directions) by two regions: these are
/// internal walls that must not produce side faces. Returns the set of
/// (region, loop, edge) triples.
type EdgeKey = ((i64, i64), (i64, i64));

pub fn internal_edges(regions: &[SampledRegion], tol: f64) -> HashSet<(usize, usize, usize)> {
    let mut map: HashMap<EdgeKey, (usize, usize, usize)> = HashMap::new();
    for (ri, r) in regions.iter().enumerate() {
        for (li, l) in r.loops.iter().enumerate() {
            let n = l.points.len();
            for i in 0..n {
                map.insert((qkey(l.points[i], tol), qkey(l.points[(i + 1) % n], tol)), (ri, li, i));
            }
        }
    }
    let mut out = HashSet::new();
    for (k, v) in &map {
        if map.get(&(k.1, k.0)).is_some_and(|o| o.0 != v.0) {
            out.insert(*v);
        }
    }
    out
}

pub fn side_tag(feature: u64, id: SegmentId) -> FaceTag {
    FaceTag::new(feature, Role::Side, id.source, id.sub)
}
pub fn cap_tag(feature: u64, end: bool, region: usize) -> FaceTag {
    FaceTag::new(feature, if end { Role::EndCap } else { Role::StartCap }, region as u64, 0)
}

/// Exact unit tangent of a 2D curve at normalised parameter t.
pub fn tangent2(c: &Curve2, t: f64) -> DVec2 {
    let h = 1e-6;
    let (a, b) = if t < 0.5 { (t, t + h) } else { (t - h, t) };
    (c.point_at(b) - c.point_at(a)).normalize_or_zero()
}

/// Map a profile point to 3D at distance `h` along `dir` from the plane.
pub fn lift(plane: &Plane, p: DVec2, dir: DVec3, h: f64) -> DVec3 {
    plane.to_world(p) + dir * h
}
