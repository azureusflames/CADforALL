//! Automatic exploded view (display only).

use super::super::library::PartLibrary;
use cad_assembly::util::{radial_explode, ExplodeStep};
use cad_assembly::Assembly;
use cad_core::BBox3;
use std::collections::HashMap;

/// Radial explode steps from the world bbox centers of the instances.
pub fn auto_steps(asm: &Assembly, parts: &PartLibrary, factor: f64) -> Vec<ExplodeStep> {
    let centers = asm
        .active_instances()
        .filter_map(|i| {
            let p = parts.get(&i.part)?;
            let b = BBox3::from_points(p.mesh.mesh.positions.iter().map(|q| i.transform.transform_point3(*q)));
            (!b.is_empty()).then(|| (i.id, b.center()))
        })
        .collect::<HashMap<_, _>>();
    radial_explode(&centers, asm, factor)
}
