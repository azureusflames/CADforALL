//! Linear and circular sketch patterns (unconstrained copies).

use super::copy::copy_entities;
use crate::model::Sketch;
use cad_core::DVec2;
use std::f64::consts::TAU;

/// `count - 1` copies of `ids`, the k-th translated by `k * step`.
/// Returns the new ids per instance.
pub fn linear_pattern(sk: &mut Sketch, ids: &[u64], step: DVec2, count: usize) -> Vec<Vec<u64>> {
    (1..count)
        .map(|k| {
            let off = step * k as f64;
            copy_entities(sk, ids, &move |p| p + off, false, &|_| false).new_ids
        })
        .collect()
}

/// `count - 1` rotated copies about `center`. A `total_angle` of 2pi spreads the
/// instances evenly around the full circle; otherwise the last instance lands
/// exactly at `total_angle`.
pub fn circular_pattern(sk: &mut Sketch, ids: &[u64], center: DVec2, count: usize, total_angle: f64) -> Vec<Vec<u64>> {
    if count < 2 {
        return vec![];
    }
    let full = (total_angle.abs() - TAU).abs() < 1e-9;
    let step = if full { total_angle / count as f64 } else { total_angle / (count - 1) as f64 };
    (1..count)
        .map(|k| {
            let ang = step * k as f64;
            let (s, c) = ang.sin_cos();
            let rot = move |p: DVec2| {
                let v = p - center;
                center + DVec2::new(v.x * c - v.y * s, v.x * s + v.y * c)
            };
            let new_ids = copy_entities(sk, ids, &rot, false, &|_| false).new_ids;
            for &nid in &new_ids {
                if let Some(crate::model::Geometry::Text(t)) = sk.entities.get_mut(&nid).map(|e| &mut e.geom) {
                    t.rotation += ang;
                }
            }
            new_ids
        })
        .collect()
}
