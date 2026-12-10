//! Region helpers for text: "all text" selection (letters without their counters).

use super::SketchRegion;
use crate::model::Sketch;
use cad_core::DVec2;
use std::collections::BTreeSet;

const CHORD: f64 = 1e-3;

fn point_in_poly(p: DVec2, poly: &[DVec2]) -> bool {
    let mut inside = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + n - 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
    }
    inside
}

/// Is region `r` the filling of a hole of another text region (the inside of an "O")?
fn fills_hole(r: &SketchRegion, letters: &[&SketchRegion]) -> bool {
    letters.iter().filter(|q| q.id != r.id).any(|q| {
        q.region.holes.iter().any(|h| {
            let poly = h.polyline(CHORD);
            point_in_poly(r.sample_point, &poly) && (h.signed_area(CHORD).abs() - r.area).abs() <= 1e-2 * r.area.max(1e-12)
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
