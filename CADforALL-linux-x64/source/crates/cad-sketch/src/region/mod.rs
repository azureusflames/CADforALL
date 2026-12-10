//! Region (profile) detection.
//!
//! All non-construction curves are split at every intersection, T-junction and
//! overlap; the resulting planar graph's minimal faces are traced with a
//! half-edge walk, outer boundaries of nested components become holes of the
//! smallest enclosing face, and each face is returned as a [`Region2`].

mod arrangement;
mod assemble;
mod chains;
mod faces;
mod graph;
mod nesting;
mod sample;
mod stable_id;
mod text;

pub use text::text_regions;

use crate::model::Sketch;
use cad_core::DVec2;
use cad_geom::{Curve2, Region2};
use serde::{Deserialize, Serialize};

/// A closed region of a sketch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SketchRegion {
    /// Stable id: hash of the bounding entity ids and loop structure.
    pub id: u64,
    /// Outer loop CCW, holes CW; segment `source` = sketch entity id.
    pub region: Region2,
    /// A point strictly inside the region (for picking / display).
    pub sample_point: DVec2,
    pub area: f64,
}

/// Connectivity of sketch curves joined at end points.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChainInfo {
    pub entities: Vec<u64>,
    /// True when the chain has no free end points.
    pub closed: bool,
}

/// Full result of region analysis.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RegionAnalysis {
    pub regions: Vec<SketchRegion>,
    pub chains: Vec<ChainInfo>,
    /// Entities with pieces that bound no region (dangling / open geometry).
    pub dangling: Vec<u64>,
}

/// Regions of a sketch (non-construction curves only).
pub fn regions(sk: &Sketch) -> Vec<SketchRegion> {
    analyze_regions(sk).regions
}

/// Regions plus open/closed chain information.
pub fn analyze_regions(sk: &Sketch) -> RegionAnalysis {
    let curves: Vec<(u64, Curve2)> = sk
        .entities
        .values()
        .filter(|e| !e.construction && !e.geom.is_point())
        .flat_map(|e| sk.entity_curves(e.id).into_iter().map(move |c| (e.id, c)))
        .collect();
    let tol = 1e-7 * sk.characteristic_size().max(10.0);
    let mut ra = regions_from_curves(&curves, tol);
    ra.chains = chains::chains(&curves, tol);
    ra
}

/// Region detection on explicit curves `(source id, curve)` with tolerance `tol`.
pub fn regions_from_curves(curves: &[(u64, Curve2)], tol: f64) -> RegionAnalysis {
    let pieces = arrangement::split_all(curves, tol);
    let g = graph::build(pieces, tol);
    let size = g.size().max(tol);
    let chord = (size * 2e-5).max(tol * 10.0);
    let cycles = faces::find_cycles(&g, chord);
    let assigned = nesting::assign_holes(&g, &cycles, tol * tol * 100.0);
    let mut regions = Vec::new();
    for (outer, holes) in assigned {
        let (oloop, osig) = assemble::build_loop(&g, &cycles[outer], tol);
        let mut hl = Vec::new();
        let mut hsig = Vec::new();
        for h in holes {
            let (l, s) = assemble::build_loop(&g, &cycles[h], tol);
            hl.push(l);
            hsig.push(s);
        }
        let region = Region2 { outer: oloop, holes: hl };
        let polys: Vec<Vec<DVec2>> =
            std::iter::once(region.outer.polyline(chord)).chain(region.holes.iter().map(|h| h.polyline(chord))).collect();
        let sample_point = sample::interior_point(&polys);
        let area = region.area(chord);
        regions.push(SketchRegion { id: stable_id::region_id(&osig, &hsig), region, sample_point, area });
    }
    stable_id::dedupe(&mut regions);
    regions.sort_by_key(|r| r.id);
    RegionAnalysis { regions, chains: vec![], dangling: g.dangling.clone() }
}
