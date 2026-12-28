//! Solid from per-station outlines with identical point counts (each
//! station computed independently, e.g. hobbed worm-wheel slices) plus
//! fixed holes (bores) that run straight through.

use super::sample::Sampled;
use super::stack::{add_loop_sides, add_planar_cap, attach_surfaces, grid_subsampled, grid_surface, Motion, Stack};
use crate::error::{invalid, MResult};
use cad_core::{DVec2, DVec3, FaceTag, Role};
use cad_geom::Surface;
use cad_kernel::tess::ShellBuilder;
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
        add_planar_cap(&mut b, feature, stations[st], end, &polys, &flat);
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
        add_loop_sides(&mut b, &fixed, h, ids, false, true, &mut deferred, &mut exact);
    }
    let mut s = b.finish()?;
    s.exact = exact;
    attach_surfaces(&mut s, &deferred);
    Ok(s)
}
