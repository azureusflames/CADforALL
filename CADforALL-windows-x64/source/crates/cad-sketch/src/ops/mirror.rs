//! Mirror entities about a line.

use super::copy::copy_entities;
use crate::error::{SketchError, SketchResult};
use crate::model::{ConstraintKind, Geometry, Sketch};
use cad_core::{cross2, DVec2};

/// Mirror `ids` about line `axis`. Mirrored points get `Symmetric` constraints,
/// mirrored circles/arcs `Equal` radius; points on the axis are shared.
/// Returns the new entity ids (same order as `ids`).
pub fn mirror(sk: &mut Sketch, ids: &[u64], axis: u64) -> SketchResult<Vec<u64>> {
    let (a, b) = sk.line_endpoints(axis).ok_or(SketchError::WrongType { id: axis, expected: "line" })?;
    let d = (b - a).normalize_or_zero();
    if d == DVec2::ZERO {
        return Err(SketchError::Degenerate("zero-length mirror axis".into()));
    }
    let tol = 1e-9 * sk.characteristic_size();
    let reflect = move |p: DVec2| {
        let v = p - a;
        a + d * (2.0 * v.dot(d)) - v
    };
    let on_axis = move |p: DVec2| cross2(d, p - a).abs() <= tol;
    let ids: Vec<u64> = ids.iter().copied().filter(|i| *i != axis).collect();
    let res = copy_entities(sk, &ids, &reflect, true, &on_axis);
    for (old, new) in &res.point_map {
        if old != new {
            sk.add_constraint(ConstraintKind::Symmetric { a: *old, b: *new, axis });
        }
    }
    for (old, new) in ids.iter().zip(&res.new_ids) {
        if matches!(sk.geometry(*old), Some(Geometry::Circle { .. })) {
            sk.add_constraint(ConstraintKind::Equal { a: *old, b: *new });
        }
    }
    Ok(res.new_ids)
}
