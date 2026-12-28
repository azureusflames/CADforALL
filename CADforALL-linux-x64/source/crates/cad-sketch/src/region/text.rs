//! Region helpers for text: "all text" selection (letters without their counters).

use super::SketchRegion;
use crate::model::Sketch;
use cad_core::point_in_poly;
use std::collections::BTreeSet;

/// Is region `r` the filling of a hole of another text region (the inside of an "O")?
fn fills_hole(r: &SketchRegion, letters: &[&SketchRegion]) -> bool {
    let chord = (r.area.abs().sqrt() * 1e-3).clamp(1e-6, 0.1);
    let r_outer = r.region.outer.signed_area(chord).abs();
    letters.iter().filter(|q| q.id != r.id).any(|q| {
        q.region.holes.iter().any(|h| {
            let poly = h.polyline(chord);
            point_in_poly(r.sample_point, &poly)
                && (h.signed_area(chord).abs() - r_outer).abs() <= 1e-2 * r_outer.max(1e-12)
        })
    })
}

/// Ids of the regions formed by text glyphs (outer loop entirely made of text
/// curves), without the counters that fill letter holes — i.e. exactly the letter
/// shapes to emboss or engrave. With `only`, restrict to those text entities.
pub fn text_regions(sk: &Sketch, regions: &[SketchRegion], only: Option<&[u64]>) -> Vec<u64> {
    let texts: BTreeSet<u64> = sk.text_ids().into_iter().filter(|t| only.is_none_or(|o| o.contains(t))).collect();
    if texts.is_empty() {
        return vec![];
    }
    let textual: Vec<&SketchRegion> = regions
        .iter()
        .filter(|r| !r.region.outer.segments.is_empty() && r.region.outer.segments.iter().all(|s| texts.contains(&s.source)))
        .collect();
    textual.iter().filter(|r| !fills_hole(r, &textual)).map(|r| r.id).collect()
}
