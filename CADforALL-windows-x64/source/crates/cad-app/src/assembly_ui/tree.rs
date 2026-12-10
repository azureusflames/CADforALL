//! Feature-tree items (instances, mates, groups) and tree commands.

use super::dialogs;
use super::ids::{FOLDER_GROUPS, FOLDER_INSTANCES, FOLDER_MATES};
use super::library::PartLibrary;
use super::state::DialogPurpose;
use super::tools::mate::{delete_mate, kind_icon};
use super::types::AsmEvent;
use super::AssemblyEditor;
use crate::commands::TreeCommand;
use crate::icons::Icon;
use crate::ui::widgets::tree::TreeItem;
use cad_assembly::{Assembly, GroupId, InstanceId, MateId};

enum Item {
    Instance(InstanceId),
    Mate(MateId),
    Group(GroupId),
    None,
}

fn classify(asm: &Assembly, id: u64) -> Item {
    if asm.instances.iter().any(|i| i.id.0 == id) {
        Item::Instance(InstanceId(id))
    } else if asm.mates.iter().any(|m| m.id.0 == id) {
        Item::Mate(MateId(id))
    } else if asm.groups.iter().any(|g| g.id.0 == id) {
        Item::Group(GroupId(id))
    } else {
        Item::None
    }
}

fn instance_item(ed: &AssemblyEditor, asm: &Assembly, i: &cad_assembly::Instance) -> TreeItem {
    let mut label = i.name.clone();
    if i.fixed {
        label.push_str("  (fixed)");
    } else if let Some(d) = ed.analysis.dof.as_ref().and_then(|d| d.per_instance.get(&i.id)) {
        label.push_str(&format!("  ({d} DOF)"));
    }
    let mut t = TreeItem::new(i.id.0, &label, if i.fixed { Icon::Fix } else { Icon::Body }).fixed().with_visibility(!i.hidden);
    t.suppressed = i.suppressed;
    let _ = asm;
    t
}

pub fn items(ed: &AssemblyEditor, asm: &Assembly) -> Vec<TreeItem> {
    let conflicts = ed.analysis.solve.as_ref().map(|s| s.conflicts.clone()).unwrap_or_default();
    let instances = asm.instances.iter().map(|i| instance_item(ed, asm, i)).collect();
    let mates = asm
        .mates
        .iter()
        .map(|m| {
            let mut t = TreeItem::new(m.id.0, &m.name, kind_icon(m.kind)).fixed();
            t.suppressed = m.suppressed;
            if conflicts.contains(&m.id) {
                t.error = Some("Mate cannot be satisfied".into());
            }
            t
        })
        .collect();
    let groups = asm
        .groups
        .iter()
        .map(|g| {
            let mut t = TreeItem::new(g.id.0, &g.name, Icon::Folder).fixed();
            t.suppressed = g.suppressed;
            t.children = g.instances.iter().filter_map(|i| asm.instance(*i)).map(|i| TreeItem::new(i.id.0 | (g.id.0 << 32), &i.name, Icon::Body).fixed()).collect();
            t
        })
        .collect();
    let mut out = vec![
        TreeItem::new(FOLDER_INSTANCES, "Instances", Icon::Folder).fixed().with_children(instances),
        TreeItem::new(FOLDER_MATES, "Mates", Icon::Folder).fixed().with_children(mates),
    ];
    if !asm.groups.is_empty() {
        out.push(TreeItem::new(FOLDER_GROUPS, "Groups", Icon::Folder).fixed().with_children(groups));
    }
    out
}

/// Group-member rows encode `instance | group << 32`; map them back.
fn resolve(asm: &Assembly, id: u64) -> u64 {
    let low = id & 0xFFFF_FFFF;
    if id >> 32 != 0 && id < (1 << 60) && asm.groups.iter().any(|g| g.id.0 == id >> 32) { low } else { id }
}

pub fn handle(ed: &mut AssemblyEditor, cmd: &TreeCommand, asm: &mut Assembly, parts: &PartLibrary) -> Vec<AsmEvent> {
    let _ = parts;
    let changed = |ed: &mut AssemblyEditor| {
        ed.analysis.key = 0;
        vec![AsmEvent::Changed]
    };
    match cmd {
        TreeCommand::Select { id, additive } => {
            if !additive {
                ed.sel.clear();
            }
            match classify(asm, resolve(asm, *id)) {
                Item::Instance(i) => ed.sel.toggle_instance(i, true),
                Item::Mate(m) => ed.sel.mates.push(m),
                Item::Group(g) => {
                    ed.sel.groups.push(g);
                    if let Some(gr) = asm.groups.iter().find(|x| x.id == g) {
                        ed.sel.instances.extend(gr.instances.iter().copied());
                    }
                }
                Item::None => {}
            }
            Vec::new()
        }
        TreeCommand::Hover(_) | TreeCommand::RollTo(_) | TreeCommand::RollToItem(_) | TreeCommand::Reorder { .. } => Vec::new(),
        TreeCommand::Edit(id) => {
            if let Item::Mate(m) = classify(asm, *id)
                && let Some(mate) = asm.mate(m).cloned()
            {
                if ed.dialog.is_some() {
                    dialogs::cancel(ed, asm);
                }
                dialogs::open(ed, dialogs::mate::build(&mate, false), DialogPurpose::Mate { mate: m, new: false }, asm.clone(), asm.clone());
                ed.sel.clear();
                ed.sel.mates.push(m);
            }
            Vec::new()
        }
        TreeCommand::Rename { id, name } => {
            let name = name.trim().to_string();
            if name.is_empty() {
                return Vec::new();
            }
            match classify(asm, resolve(asm, *id)) {
                Item::Instance(i) => asm.instance_mut(i).into_iter().for_each(|x| x.name = name.clone()),
                Item::Mate(m) => asm.mate_mut(m).into_iter().for_each(|x| x.name = name.clone()),
                Item::Group(g) => asm.groups.iter_mut().filter(|x| x.id == g).for_each(|x| x.name = name.clone()),
                Item::None => return Vec::new(),
            }
            changed(ed)
        }
        TreeCommand::Suppress { id, suppressed } => {
            match classify(asm, resolve(asm, *id)) {
                Item::Instance(i) => asm.instance_mut(i).into_iter().for_each(|x| x.suppressed = *suppressed),
                Item::Mate(m) => asm.mate_mut(m).into_iter().for_each(|x| x.suppressed = *suppressed),
                Item::Group(g) => asm.groups.iter_mut().filter(|x| x.id == g).for_each(|x| x.suppressed = *suppressed),
                Item::None => return Vec::new(),
            }
            if !*suppressed {
                cad_assembly::solver::solve(asm);
            }
            changed(ed)
        }
        TreeCommand::ToggleVisibility(id) => match classify(asm, resolve(asm, *id)) {
            Item::Instance(i) => {
                asm.instance_mut(i).into_iter().for_each(|x| x.hidden = !x.hidden);
                changed(ed)
            }
            _ => Vec::new(),
        },
        TreeCommand::Delete(id) | TreeCommand::DeleteForce(id) => {
            match classify(asm, resolve(asm, *id)) {
                Item::Instance(i) => asm.remove_instance(i),
                Item::Mate(m) => delete_mate(asm, m),
                Item::Group(g) => asm.groups.retain(|x| x.id != g),
                Item::None => return Vec::new(),
            }
            ed.sel.clear();
            changed(ed)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_assembly::{Frame, MateKind, PartRef};
    use cad_core::DMat4;

    #[test]
    fn tree_lists_and_commands() {
        let mut asm = Assembly::new();
        let p = PartRef::Part("1/a".into());
        let a = asm.add_fixed_instance("a", p.clone(), DMat4::IDENTITY);
        let b = asm.add_instance("b", p, DMat4::IDENTITY);
        let ca = asm.add_connector(a, Frame::default());
        let cb = asm.add_connector(b, Frame::default());
        let m = asm.add_mate(MateKind::Revolute, cb, ca);
        let g = asm.add_group("G", vec![a, b]);
        let mut ed = AssemblyEditor::new();
        let t = items(&ed, &asm);
        assert_eq!(t.len(), 3);
        assert_eq!(t[0].children.len(), 2);
        assert_eq!(t[1].children[0].id, m.0);
        let lib = PartLibrary::default();
        let member = t[2].children[0].children[1].id;
        handle(&mut ed, &TreeCommand::Select { id: member, additive: false }, &mut asm, &lib);
        assert_eq!(ed.sel.instances, vec![b]);
        handle(&mut ed, &TreeCommand::Select { id: g.0, additive: false }, &mut asm, &lib);
        assert_eq!(ed.sel.instances.len(), 2);
        handle(&mut ed, &TreeCommand::Edit(m.0), &mut asm, &lib);
        assert!(ed.dialog.is_some());
        dialogs::cancel(&mut ed, &mut asm);
        let ev = handle(&mut ed, &TreeCommand::Delete(m.0), &mut asm, &lib);
        assert_eq!(ev, vec![AsmEvent::Changed]);
        assert!(asm.mates.is_empty() && asm.mate_connectors.is_empty());
    }
}
