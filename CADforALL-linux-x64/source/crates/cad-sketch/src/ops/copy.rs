//! Copying entities through a point transform (used by mirror and patterns).

use crate::model::{Entity, Geometry, Sketch};
use cad_core::DVec2;
use std::collections::BTreeMap;

/// Result of a copy: new curve/point ids (in input order) and old→new point map.
pub(crate) struct CopyResult {
    pub new_ids: Vec<u64>,
    pub point_map: BTreeMap<u64, u64>,
}

/// Copy `ids` mapping every point with `f`. Points for which `reuse` returns
/// true are shared instead of copied. `flip` reverses arc orientation (mirror).
pub(crate) fn copy_entities(
    sk: &mut Sketch,
    ids: &[u64],
    f: &dyn Fn(DVec2) -> DVec2,
    flip: bool,
    reuse: &dyn Fn(DVec2) -> bool,
) -> CopyResult {
    let mut point_map = BTreeMap::new();
    let mut points: Vec<u64> = Vec::new();
    for id in ids {
        let Some(e) = sk.entities.get(id) else { continue };
        match &e.geom {
            Geometry::Point { .. } => points.push(*id),
            g => points.extend(g.point_refs()),
        }
    }
    for p in points {
        if point_map.contains_key(&p) {
            continue;
        }
        let Some(pos) = sk.point_pos(p) else { continue };
        let construction = sk.entities[&p].construction;
        let np = if reuse(pos) {
            p
        } else {
            let np = sk.add_point(f(pos));
            sk.set_construction(np, construction);
            np
        };
        point_map.insert(p, np);
    }
    let mut new_ids = Vec::new();
    for id in ids {
        let Some(e) = sk.entities.get(id).cloned() else { continue };
        if e.geom.is_point() {
            new_ids.push(point_map[id]);
            continue;
        }
        let mut g = e.geom.clone();
        g.visit_point_refs_mut(|p| {
            if let Some(&np) = point_map.get(p) {
                *p = np;
            }
        });
        if flip && let Geometry::Arc { start, end, .. } = &mut g {
            // a mirrored arc runs the other way: swap its ends to keep the orientation flag
            std::mem::swap(start, end);
        }
        let nid = sk.alloc_id();
        sk.entities.insert(nid, Entity { id: nid, geom: g, construction: e.construction, external: false });
        new_ids.push(nid);
    }
    CopyResult { new_ids, point_map }
}
