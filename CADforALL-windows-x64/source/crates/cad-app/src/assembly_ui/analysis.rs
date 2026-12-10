//! Cached assembly analysis: degrees of freedom, solver report, interference.

use super::library::PartLibrary;
use super::scene_build::display_transforms;
use super::AssemblyEditor;
use cad_assembly::util::{find_interferences, InterferenceInput};
use cad_assembly::Assembly;
use std::hash::{DefaultHasher, Hash, Hasher};

/// Hash of everything the solver looks at (never 0).
pub fn asm_hash(asm: &Assembly) -> u64 {
    let mut h = DefaultHasher::new();
    for i in &asm.instances {
        (i.id, i.fixed, i.suppressed).hash(&mut h);
        for v in i.transform.to_cols_array() {
            v.to_bits().hash(&mut h);
        }
    }
    for m in &asm.mates {
        (m.id, m.kind, m.a, m.b, m.flip, m.reorient, m.suppressed, m.offset.distance.to_bits(), m.offset.angle.to_bits()).hash(&mut h);
        m.limits.map(|l| (l.min.to_bits(), l.max.to_bits())).hash(&mut h);
    }
    for g in &asm.groups {
        (g.id, &g.instances, g.suppressed).hash(&mut h);
    }
    asm.mate_connectors.len().hash(&mut h);
    h.finish().max(1)
}

/// Refresh DOF + conflicts when the assembly changed (cheap no-op otherwise).
pub fn refresh(ed: &mut AssemblyEditor, asm: &Assembly) {
    let key = asm_hash(asm);
    if ed.analysis.key == key {
        return;
    }
    ed.analysis.key = key;
    ed.analysis.dof = Some(cad_assembly::solver::degrees_of_freedom(asm));
    let mut probe = asm.clone();
    ed.analysis.solve = Some(cad_assembly::solver::solve(&mut probe));
    // Interference results go stale when anything moves.
    ed.analysis.interference = None;
}

/// Run the interference check on the displayed configuration; returns the pair count.
pub fn run_interference(ed: &mut AssemblyEditor, asm: &Assembly, parts: &PartLibrary) -> usize {
    refresh(ed, asm);
    let xf = display_transforms(ed, asm);
    let inputs: Vec<InterferenceInput> = asm
        .active_instances()
        .filter_map(|i| Some(InterferenceInput { instance: i.id, mesh: &parts.get(&i.part)?.mesh.mesh, transform: *xf.get(&i.id)? }))
        .collect();
    let list = find_interferences(&inputs);
    let n = list.len();
    ed.analysis.interference = Some(list);
    ed.show_interference = true;
    n
}

#[cfg(test)]
mod tests {
    use super::super::infer::tests::box_mesh;
    use super::super::library::{PartEntry, PartLibrary};
    use super::*;
    use cad_core::{DMat4, DVec3};

    #[test]
    fn interference_and_dof() {
        let lib = PartLibrary::new(vec![PartEntry::new("1/a", "A", box_mesh(10.0, 10.0, 10.0))]);
        let mut asm = Assembly::new();
        asm.add_fixed_instance("a", lib.parts[0].as_part_ref(), DMat4::IDENTITY);
        asm.add_instance("b", lib.parts[0].as_part_ref(), DMat4::from_translation(DVec3::new(5.0, 3.0, 2.0)));
        asm.add_instance("c", lib.parts[0].as_part_ref(), DMat4::from_translation(DVec3::new(50.0, 0.0, 0.0)));
        let mut ed = AssemblyEditor::new();
        assert_eq!(run_interference(&mut ed, &asm, &lib), 1);
        assert_eq!(ed.analysis.dof.as_ref().unwrap().total, 12);
        let k = asm_hash(&asm);
        asm.instances[1].transform = DMat4::IDENTITY;
        assert_ne!(k, asm_hash(&asm));
    }
}
