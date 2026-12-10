//! Solid from per-station outlines with identical point counts (each
//! station computed independently, e.g. hobbed worm-wheel slices) plus
//! fixed holes (bores) that run straight through.

use super::sample::Sampled;
use super::stack::{attach_surfaces, grid_subsampled, grid_surface, last_of, side_surface, Motion, Stack};
use crate::error::{invalid, MResult};
use cad_core::{DVec2, DVec3, FaceTag, Plane, Role};
use cad_geom::Surface;
use cad_kernel::tess::{triangulate_polygon, ShellBuilder};
use cad_kernel::Solid;
use std::collections::HashMap;

/// `outlines[k]` is the CCW outer loop at height `stations[k]`; edge i → i+1
/// of every outline belongs to face source `labels[i]`.
pub fn loft_solid(feature: u64, stations: &[f64], outlines: &[Vec<DVec2>], labels: &[u64], holes: &[Sampled]) -> MResult<Solid> {
    let ns = stations.len();
    let np = labels.len();
    if ns < 2 || outlines.len() != ns || outlines.iter().any(|o| o.len() != np) {
        return invalid("loft outlines must have one loop per station with equal point counts");
    }
    let size = outlines[0].iter().map(|p| p.length()).fold(0.0, f64::max) * 2.0 + stations[ns - 1] - stations[0];
    let mut b = ShellBuilder::new(size * 1e-10);
    let outer: Vec<Vec<u32>> = outlines.iter().zip(stations).map(|(o, &z)| o.iter().map(|p| b.vertex(DVec3::new(p.x, p.y, z))).collect()).collect();
    let hole_ids: Vec<Vec<Vec<u32>>> = holes
        .iter()
        .map(|h| [stations[0], stations[ns - 1]].iter().map(|&z| h.points.iter().map(|p| b.vertex(DVec3::new(p.x, p.y, z))).collect()).collect())
        .collect();
    for (k, end) in [(0usize, false), (1usize, true)] {
        let st = if end { ns - 1 } else { 0 };
        let mut polys = vec![outlines[st].clone()];
        let mut flat = outer[st].clone();
        for (h, ids) in holes.iter().zip(&hole_ids) {
            polys.push(h.points.clone());
            flat.extend(&ids[k]);
        }
        let z = stations[st];
        let pl = Plane::new(DVec3::new(0.0, 0.0, z), if end { DVec3::Z } else { DVec3::NEG_Z }, DVec3::X);
        let f = b.add_face(FaceTag::new(feature, if end { Role::EndCap } else { Role::StartCap }, 0, 0), Surface::Plane(pl));
        for t in triangulate_polygon(&polys) {
            let (x, y, w) = (flat[t[0]], flat[t[1]], flat[t[2]]);
            if end { b.tri(x, y, w, f) } else { b.tri(x, w, y, f) }
        }
    }
    let mut deferred = HashMap::new();
    let mut exact = true;
    let mut face_of: HashMap<u64, u32> = HashMap::new();
    for i in 0..np {
        let f = *face_of.entry(labels[i]).or_insert_with(|| {
            let tag = FaceTag::new(feature, Role::Side, labels[i], 0);
            let cols: Vec<usize> = (0..np).filter(|&k| labels[k] == labels[i]).chain([((0..np).rev().find(|&k| labels[k] == labels[i]).unwrap() + 1) % np]).collect();
            exact &= !grid_subsampled(outer.len(), cols.len());
            deferred.insert(tag, grid_surface(&b, &outer, &cols));
            b.add_face(tag, Surface::Faceted)
        });
        let j = (i + 1) % np;
        for k in 0..ns - 1 {
            b.quad(outer[k][i], outer[k][j], outer[k + 1][j], outer[k + 1][i], f);
        }
    }
    let none = |_: f64| 0.0;
    let fixed = Stack { feature, stations: vec![0.0, 1.0], motion: Motion::Twist(&none), moving: vec![] };
    for (h, ids) in holes.iter().zip(&hole_ids) {
        let n = h.points.len();
        let mut fo: HashMap<usize, u32> = HashMap::new();
        for i in 0..n {
            let si = h.edge_segment[i];
            let f = match fo.get(&si) {
                Some(f) => *f,
                None => {
                    let (src, sub, curve) = &h.segments[si];
                    let tag = FaceTag::new(feature, Role::Side, *src, *sub);
                    let surf = side_surface(&fixed, curve, false).unwrap_or_else(|| {
                        let cols: Vec<usize> = (0..n).filter(|&k| h.edge_segment[k] == si).chain([(last_of(h, si) + 1) % n]).collect();
                        deferred.insert(tag, grid_surface(&b, ids, &cols));
                        Surface::Faceted
                    });
                    let f = b.add_face(tag, surf);
                    fo.insert(si, f);
                    f
                }
            };
            let j = (i + 1) % n;
            b.quad(ids[0][i], ids[0][j], ids[1][j], ids[1][i], f);
        }
    }
    let mut s = b.finish()?;
    s.exact = exact;
    attach_surfaces(&mut s, &deferred);
    Ok(s)
}
