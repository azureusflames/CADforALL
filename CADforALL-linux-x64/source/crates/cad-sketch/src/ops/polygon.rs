//! Regular polygons.

use crate::error::{SketchError, SketchResult};
use crate::model::{ConstraintKind, Geometry, Sketch};
use cad_core::DVec2;
use std::f64::consts::{PI, TAU};

/// Ids created by [`polygon`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PolygonIds {
    pub lines: Vec<u64>,
    pub vertices: Vec<u64>,
    /// Construction circle through the vertices.
    pub circumcircle: u64,
    /// Construction circle tangent to the edges (circumscribed polygons only).
    pub incircle: Option<u64>,
}

/// Regular `n`-gon around `center`. Inscribed: `point` is the first vertex
/// (polygon inscribed in a construction circle). Circumscribed: `point` is the
/// midpoint of the first edge (polygon circumscribed about a construction circle).
pub fn polygon(sk: &mut Sketch, center: DVec2, point: DVec2, n: usize, inscribed: bool) -> SketchResult<PolygonIds> {
    if n < 3 {
        return Err(SketchError::Degenerate("polygon needs at least 3 sides".into()));
    }
    let d = point - center;
    let r = d.length();
    if r < 1e-12 {
        return Err(SketchError::Degenerate("zero polygon size".into()));
    }
    let a0 = d.y.atan2(d.x);
    let (big_r, start) = if inscribed { (r, a0) } else { (r / (PI / n as f64).cos(), a0 - PI / n as f64) };
    let cpt = sk.add_point(center);
    let circ = sk.add_entity(Geometry::Circle { center: cpt, radius: big_r });
    sk.set_construction(circ, true);
    let vertices: Vec<u64> = (0..n)
        .map(|i| {
            let a = start + TAU * i as f64 / n as f64;
            sk.add_point(center + DVec2::new(a.cos(), a.sin()) * big_r)
        })
        .collect();
    let lines: Vec<u64> = (0..n).map(|i| sk.add_line_between(vertices[i], vertices[(i + 1) % n])).collect();
    for v in &vertices {
        sk.add_constraint(ConstraintKind::PointOnCurve { point: *v, curve: circ });
    }
    for l in &lines[1..] {
        sk.add_constraint(ConstraintKind::Equal { a: lines[0], b: *l });
    }
    let incircle = (!inscribed).then(|| {
        let c = sk.add_entity(Geometry::Circle { center: cpt, radius: r });
        sk.set_construction(c, true);
        sk.add_constraint(ConstraintKind::Tangent { a: lines[0], b: c, internal: false });
        c
    });
    Ok(PolygonIds { lines, vertices, circumcircle: circ, incircle })
}
