//! Properties of the current selection (instance / mate) or an assembly summary.

use super::super::library::PartLibrary;
use super::super::state::DialogPurpose;
use super::super::types::AsmEvent;
use super::super::{dialogs, AssemblyEditor};
use super::{action_button, run};
use crate::input::Action;
use cad_assembly::Assembly;
use egui::Ui;

pub fn show(ed: &mut AssemblyEditor, ui: &mut Ui, asm: &mut Assembly, parts: &PartLibrary, out: &mut Vec<AsmEvent>) {
    if let Some(&id) = ed.sel.instances.first() {
        instance(ed, ui, asm, parts, id, out);
    } else if let Some(&m) = ed.sel.mates.first() {
        mate(ed, ui, asm, parts, m, out);
    } else {
        summary(ed, ui, asm);
    }
}

fn summary(ed: &AssemblyEditor, ui: &mut Ui, asm: &Assembly) {
    ui.heading("Assembly");
    ui.label(format!("{} instances, {} mates, {} groups", asm.instances.len(), asm.mates.len(), asm.groups.len()));
    if asm.instances.is_empty() {
        ui.label("Use “Insert parts” to add part studio bodies.");
    } else {
        ui.label("Drag instances to move them; use a mate tool to connect them.");
    }
    if let Some(d) = &ed.analysis.dof {
        ui.label(format!("Remaining degrees of freedom: {}", d.total));
    }
}

fn instance(ed: &mut AssemblyEditor, ui: &mut Ui, asm: &mut Assembly, parts: &PartLibrary, id: cad_assembly::InstanceId, out: &mut Vec<AsmEvent>) {
    let Some(inst) = asm.instance(id).cloned() else {
        ed.sel.clear();
        return;
    };
    ui.heading(&inst.name);
    if ed.sel.instances.len() > 1 {
        ui.label(format!("{} instances selected", ed.sel.instances.len()));
    }
    let part_name = parts.get(&inst.part).map(|p| p.name.clone()).unwrap_or_else(|| "missing part".into());
    ui.label(format!("Part: {part_name}"));
    let o = inst.transform.w_axis.truncate();
    ui.label(format!("Origin: {}, {}, {}", ed.units.fmt_length(o.x), ed.units.fmt_length(o.y), ed.units.fmt_length(o.z)));
    if let Some(d) = ed.analysis.dof.as_ref().and_then(|d| d.per_instance.get(&id)) {
        ui.label(format!("Degrees of freedom: {d}"));
    }
    if let Some(m) = parts.get(&inst.part).and_then(|p| p.mass) {
        ui.label(format!("Mass: {:.4}  Volume: {}³", m.mass, ed.units.fmt_length(m.volume.cbrt())));
    }
    let mut changed = false;
    let mut flags = (inst.fixed, inst.hidden, inst.suppressed);
    changed |= ui.checkbox(&mut flags.0, "Fixed").changed();
    changed |= ui.checkbox(&mut flags.1, "Hidden").changed();
    changed |= ui.checkbox(&mut flags.2, "Suppressed").changed();
    if changed {
        for sid in ed.sel.instances.clone() {
            if let Some(i) = asm.instance_mut(sid) {
                (i.fixed, i.hidden, i.suppressed) = flags;
            }
        }
        ed.analysis.key = 0;
        out.push(AsmEvent::Changed);
    }
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        for a in [Action::AsmTransform, Action::AsmLinearPattern, Action::AsmCircularPattern, Action::AsmGroup, Action::Delete] {
            if action_button(ui, a) {
                run(ed, a, asm, parts, out);
            }
        }
    });
}

fn mate(ed: &mut AssemblyEditor, ui: &mut Ui, asm: &mut Assembly, parts: &PartLibrary, id: cad_assembly::MateId, out: &mut Vec<AsmEvent>) {
    let Some(m) = asm.mate(id).cloned() else {
        ed.sel.clear();
        return;
    };
    ui.heading(&m.name);
    ui.label(format!("Type: {}", super::super::tools::mate::kind_label(m.kind)));
    if let Some(v) = cad_assembly::solver::mate_value(asm, id) {
        let t = match m.kind.primary_value() {
            Some(cad_assembly::mate::ValueKind::Angle) => ed.units.fmt_angle(v),
            _ => ed.units.fmt_length(v),
        };
        ui.label(format!("Value: {t}"));
    }
    let mut sup = m.suppressed;
    if ui.checkbox(&mut sup, "Suppressed").changed() {
        if let Some(mm) = asm.mate_mut(id) {
            mm.suppressed = sup;
        }
        if !sup {
            cad_assembly::solver::solve(asm);
        }
        ed.analysis.key = 0;
        out.push(AsmEvent::Changed);
    }
    ui.horizontal_wrapped(|ui| {
        if ui.button("Edit").clicked() {
            dialogs::open(ed, dialogs::mate::build(&m, false), DialogPurpose::Mate { mate: id, new: false }, asm.clone(), asm.clone());
        }
        if m.kind.primary_value().is_some() && action_button(ui, Action::AsmAnimate) {
            run(ed, Action::AsmAnimate, asm, parts, out);
        }
        if action_button(ui, Action::Delete) {
            run(ed, Action::Delete, asm, parts, out);
        }
    });
}
