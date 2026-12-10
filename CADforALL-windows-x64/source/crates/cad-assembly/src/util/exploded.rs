//! Exploded-view offsets (display only; the assembly is not modified).

use crate::assembly::Assembly;
use crate::ids::InstanceId;
use cad_core::{DMat4, DVec3};
use std::collections::HashMap;

/// Move a set of instances along a direction. Steps accumulate in order.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ExplodeStep {
    pub instances: Vec<InstanceId>,
    pub direction: DVec3,
    pub distance: f64,
}

/// Transforms of all active instances after applying the explode steps,
/// with `progress` in [0, 1] scaling every distance (for animation).
pub fn exploded_transforms(asm: &Assembly, steps: &[ExplodeStep], progress: f64) -> HashMap<InstanceId, DMat4> {
    let mut offsets: HashMap<InstanceId, DVec3> = HashMap::new();
    for s in steps {
        let d = s.direction.normalize_or_zero() * s.distance * progress;
        for i in &s.instances {
            *offsets.entry(*i).or_insert(DVec3::ZERO) += d;
        }
    }
    asm.active_instances()
        .map(|i| (i.id, DMat4::from_translation(offsets.get(&i.id).copied().unwrap_or(DVec3::ZERO)) * i.transform))
        .collect()
}

/// Automatic radial explosion: each instance moves away from the assembly
/// center by `factor` times its center's distance. `centers` maps an instance
/// to its world-space center (e.g. mesh bbox center).
pub fn radial_explode(centers: &HashMap<InstanceId, DVec3>, asm: &Assembly, factor: f64) -> Vec<ExplodeStep> {
    let active: Vec<_> = asm.active_instances().filter(|i| centers.contains_key(&i.id)).collect();
    if active.is_empty() {
        return Vec::new();
    }
    let c = active.iter().map(|i| centers[&i.id]).sum::<DVec3>() / active.len() as f64;
    active
        .iter()
        .filter(|i| !i.fixed)
        .map(|i| {
            let d = centers[&i.id] - c;
            ExplodeStep { instances: vec![i.id], direction: d, distance: d.length() * factor }
        })
        .collect()
}
