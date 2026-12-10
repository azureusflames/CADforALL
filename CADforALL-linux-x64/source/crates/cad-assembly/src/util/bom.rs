//! Flat bill of materials: quantity per part reference.

use crate::assembly::Assembly;
use crate::ids::PartRef;

#[derive(Clone, Debug, PartialEq)]
pub struct BomRow {
    pub item: usize,
    pub part: PartRef,
    /// Name of the first instance of this part.
    pub name: String,
    pub quantity: usize,
}

/// Count active instances per part, in order of first appearance.
pub fn bill_of_materials(asm: &Assembly) -> Vec<BomRow> {
    let mut rows: Vec<BomRow> = Vec::new();
    for inst in asm.active_instances() {
        match rows.iter_mut().find(|r| r.part == inst.part) {
            Some(r) => r.quantity += 1,
            None => rows.push(BomRow { item: rows.len() + 1, part: inst.part.clone(), name: inst.name.clone(), quantity: 1 }),
        }
    }
    rows
}
