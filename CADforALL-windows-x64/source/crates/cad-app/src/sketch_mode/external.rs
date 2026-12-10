//! Projected model edges ("external geometry"): offered for snapping and turned
//! into fixed sketch entities on demand (Use/project tool, or when a snap lands
//! on one).

use cad_core::DVec2;
use cad_geom::Curve2;
use cad_sketch::{Sketch, SplineKind};
use std::collections::BTreeMap;

/// Where a temporary inference entity came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TempRef {
    pub source: u64,
    /// Index into the entity ids created by [`add_curve`] for that source.
    pub index: usize,
}

#[derive(Clone, Debug, Default)]
pub struct External {
    pub curves: Vec<(u64, Curve2)>,
    /// source id -> sketch entity ids created for it (points first, curve last).
    pub links: BTreeMap<u64, Vec<u64>>,
}

/// Add sketch entities for a 2D curve; returns all created ids in creation order.
pub fn add_curve(sk: &mut Sketch, c: &Curve2) -> Vec<u64> {
    let first = sk.next_id;
    match c {
        Curve2::Line { a, b } => {
            sk.add_line(*a, *b);
        }
        Curve2::Circle { center, radius } => {
            sk.add_circle(*center, *radius);
        }
        Curve2::Arc { center, radius, start_angle, end_angle, ccw } => {
            let p = |a: f64| *center + DVec2::new(a.cos(), a.sin()) * *radius;
            sk.add_arc(*center, p(*start_angle), p(*end_angle), *ccw);
        }
        Curve2::Ellipse { center, major, ratio, start_angle, end_angle }
            if ((end_angle - start_angle).abs() - std::f64::consts::TAU).abs() < 1e-9 =>
        {
            sk.add_ellipse(*center, *center + *major, major.length() * ratio);
        }
        other => {
            let pts: Vec<DVec2> = (0..=16).map(|i| other.point_at(i as f64 / 16.0)).collect();
            sk.add_spline(&pts, SplineKind::Interpolating, 3);
        }
    }
    (first..sk.next_id).filter(|id| sk.entities.contains_key(id)).collect()
}

impl External {
    /// Replace the offered curves (links to already-used sources are kept).
    pub fn set(&mut self, curves: Vec<(u64, Curve2)>) {
        self.curves = curves;
    }

    fn unused(&self) -> impl Iterator<Item = &(u64, Curve2)> {
        self.curves.iter().filter(|(s, _)| !self.links.contains_key(s))
    }

    /// Copy of `sk` with every unused external curve added as fixed entities,
    /// plus the map from temporary ids to their sources.
    pub fn inference_sketch(&self, sk: &Sketch) -> (Sketch, BTreeMap<u64, TempRef>) {
        let mut map = BTreeMap::new();
        if self.unused().next().is_none() {
            return (sk.clone(), map);
        }
        let mut tmp = sk.clone();
        for (source, c) in self.unused() {
            for (index, id) in add_curve(&mut tmp, c).into_iter().enumerate() {
                tmp.set_external(id, true);
                map.insert(id, TempRef { source: *source, index });
            }
        }
        (tmp, map)
    }

    /// Create (once) the fixed entities for `source`; returns their ids.
    pub fn materialize(&mut self, sk: &mut Sketch, source: u64) -> Option<Vec<u64>> {
        if let Some(ids) = self.links.get(&source) {
            return Some(ids.clone());
        }
        let c = self.curves.iter().find(|(s, _)| *s == source)?.1.clone();
        let ids = add_curve(sk, &c);
        for id in &ids {
            sk.set_external(*id, true);
        }
        self.links.insert(source, ids.clone());
        Some(ids)
    }

    /// Map a temporary inference id to a real entity id (materialising its source).
    pub fn resolve(&mut self, sk: &mut Sketch, map: &BTreeMap<u64, TempRef>, id: u64) -> u64 {
        match map.get(&id) {
            Some(t) => self.materialize(sk, t.source).and_then(|ids| ids.get(t.index).copied()).unwrap_or(id),
            None => id,
        }
    }

    /// The unused external curve nearest to `p` within `tol`.
    pub fn nearest(&self, p: DVec2, tol: f64) -> Option<u64> {
        self.unused()
            .map(|(s, c)| (*s, cad_sketch::geom::closest_point(c, p).distance))
            .filter(|(_, d)| *d <= tol)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(s, _)| s)
    }

    /// Drop links whose entities were deleted from the sketch.
    pub fn prune(&mut self, sk: &Sketch) {
        self.links.retain(|_, ids| ids.last().is_some_and(|id| sk.entities.contains_key(id)));
    }
}
