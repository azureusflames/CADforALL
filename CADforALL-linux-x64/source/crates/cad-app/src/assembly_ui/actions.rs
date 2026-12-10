//! Action (toolbar / menu / shortcut) handling.

use super::dialogs;
use super::library::PartLibrary;
use super::state::{DialogPurpose, MateTool, PanelView, Tool};
use super::tools::{animate, explode, mate};
use super::types::{AsmCtx, AsmEvent};
use super::AssemblyEditor;
use crate::input::Action;
use cad_assembly::{Assembly, MateKind};

fn mate_kind(a: Action) -> Option<MateKind> {
    Some(match a {
        Action::AsmMate | Action::AsmMateFastened => MateKind::Fastened,
        Action::AsmMateRevolute => MateKind::Revolute,
        Action::AsmMateSlider => MateKind::Slider,
        Action::AsmMateCylindrical => MateKind::Cylindrical,
        Action::AsmMatePlanar => MateKind::Planar,
        Action::AsmMateBall => MateKind::Ball,
        Action::AsmMatePinSlot => MateKind::PinSlot,
        Action::AsmMateParallel => MateKind::Parallel,
        Action::AsmMateTangent => MateKind::Tangent,
        _ => return None,
    })
}

/// Close tools / dialogs before starting something new.
fn reset(ed: &mut AssemblyEditor, asm: &mut Assembly, ctx: &mut AsmCtx) {
    if ed.dialog.is_some() {
        ctx.events.extend(dialogs::cancel(ed, asm));
    }
    if let Tool::Animate(t) = std::mem::replace(&mut ed.tool, Tool::None) {
        *asm = t.snapshot;
    }
    ed.hover = None;
}

pub fn handle(ed: &mut AssemblyEditor, a: Action, asm: &mut Assembly, parts: &PartLibrary, ctx: &mut AsmCtx) -> bool {
    if let Some(kind) = mate_kind(a) {
        reset(ed, asm, ctx);
        ed.tool = Tool::Mate(MateTool { kind, first: None });
        ctx.push(AsmEvent::Status(format!("{} mate: pick the first mate connector", mate::kind_label(kind))));
        return true;
    }
    match a {
        Action::AsmInsert => {
            reset(ed, asm, ctx);
            ed.tool = Tool::Insert { pending: None, filter: String::new() };
        }
        Action::Escape => {
            if ed.dialog.is_none() && matches!(ed.tool, Tool::None) && ed.sel.is_empty() {
                return false;
            }
            reset(ed, asm, ctx);
            ed.sel.clear();
        }
        Action::Confirm => {
            if ed.dialog.is_none() {
                return false;
            }
            ctx.events.extend(dialogs::accept(ed, asm, parts));
        }
        Action::Delete => return delete_selection(ed, asm, ctx),
        Action::SelectAll => {
            ed.sel.instances = asm.instances.iter().map(|i| i.id).collect();
        }
        Action::ClearSelection => ed.sel.clear(),
        Action::AsmTransform => {
            let ids = ed.sel.instances.clone();
            if ids.is_empty() {
                ctx.push(AsmEvent::Status("Select instances to transform".into()));
                return true;
            }
            reset(ed, asm, ctx);
            dialogs::open(ed, dialogs::transform::build(), DialogPurpose::Transform { instances: ids }, asm.clone(), asm.clone());
        }
        Action::AsmLinearPattern | Action::AsmCircularPattern => {
            let seeds = ed.sel.instances.clone();
            if seeds.is_empty() {
                ctx.push(AsmEvent::Status("Select instances to pattern".into()));
                return true;
            }
            reset(ed, asm, ctx);
            let (d, p) = if a == Action::AsmLinearPattern {
                (dialogs::pattern::build_linear(), DialogPurpose::LinearPattern { seeds })
            } else {
                (dialogs::pattern::build_circular(), DialogPurpose::CircularPattern { seeds })
            };
            dialogs::open(ed, d, p, asm.clone(), asm.clone());
            let _ = dialogs::preview(ed, asm, parts);
        }
        Action::AsmToggleFixed | Action::AsmToggleHidden | Action::AsmToggleSuppressed => toggle_flags(ed, a, asm, ctx),
        Action::AsmGroup => {
            if ed.sel.instances.len() < 2 {
                ctx.push(AsmEvent::Status("Select at least two instances to group".into()));
                return true;
            }
            let n = asm.groups.len() + 1;
            let id = asm.add_group(format!("Group {n}"), ed.sel.instances.clone());
            ed.sel.clear();
            ed.sel.groups.push(id);
            changed(ed, ctx, "Group created");
        }
        Action::AsmAnimate => {
            let Some(m) = ed.sel.mates.first().copied().or_else(|| asm.mates.iter().find(|m| m.kind.primary_value().is_some()).map(|m| m.id)) else {
                ctx.push(AsmEvent::Status("Select a revolute, slider, cylindrical or pin-slot mate".into()));
                return true;
            };
            reset(ed, asm, ctx);
            match animate::start(asm, m) {
                Ok(t) => ed.tool = Tool::Animate(t),
                Err(e) => ctx.push(AsmEvent::Status(e)),
            }
        }
        Action::AsmInterference => {
            ed.panel_view = PanelView::Interference;
            let n = super::analysis::run_interference(ed, asm, parts);
            ctx.push(AsmEvent::Notify(if n == 0 { "No interference found".into() } else { format!("{n} interfering pair(s)") }));
        }
        Action::AsmBom => ed.panel_view = if ed.panel_view == PanelView::Bom { PanelView::Properties } else { PanelView::Bom },
        Action::AsmExplode => {
            ed.explode.enabled = !ed.explode.enabled;
            if ed.explode.enabled {
                ed.explode.steps = explode::auto_steps(asm, parts, ed.explode.factor);
                ed.panel_view = PanelView::Explode;
            }
        }
        Action::AsmSolve => {
            let rep = cad_assembly::solver::solve(asm);
            ed.analysis.solve = Some(rep.clone());
            ed.analysis.key = 0;
            let msg = if rep.conflicts.is_empty() { "Mates solved".to_string() } else { format!("{} conflicting mate(s)", rep.conflicts.len()) };
            changed(ed, ctx, &msg);
        }
        _ => return false,
    }
    true
}

fn changed(ed: &mut AssemblyEditor, ctx: &mut AsmCtx, msg: &str) {
    ed.analysis.key = 0;
    ctx.push(AsmEvent::Changed);
    ctx.push(AsmEvent::Status(msg.into()));
}

fn toggle_flags(ed: &mut AssemblyEditor, a: Action, asm: &mut Assembly, ctx: &mut AsmCtx) {
    if ed.sel.instances.is_empty() {
        ctx.push(AsmEvent::Status("Select instances first".into()));
        return;
    }
    let ids = ed.sel.instances.clone();
    let first = ids.first().and_then(|i| asm.instance(*i)).cloned();
    let Some(first) = first else { return };
    for id in ids {
        if let Some(i) = asm.instance_mut(id) {
            match a {
                Action::AsmToggleFixed => i.fixed = !first.fixed,
                Action::AsmToggleHidden => i.hidden = !first.hidden,
                _ => i.suppressed = !first.suppressed,
            }
        }
    }
    changed(ed, ctx, a.label());
}

fn delete_selection(ed: &mut AssemblyEditor, asm: &mut Assembly, ctx: &mut AsmCtx) -> bool {
    if ed.sel.is_empty() || ed.dialog.is_some() {
        return false;
    }
    for m in std::mem::take(&mut ed.sel.mates) {
        mate::delete_mate(asm, m);
    }
    for g in std::mem::take(&mut ed.sel.groups) {
        asm.groups.retain(|x| x.id != g);
    }
    for i in std::mem::take(&mut ed.sel.instances) {
        asm.remove_instance(i);
    }
    changed(ed, ctx, "Deleted");
    true
}

#[cfg(test)]
mod tests {
    use super::super::infer::tests::box_mesh;
    use super::super::library::PartEntry;
    use super::*;
    use cad_core::DMat4;

    #[test]
    fn group_delete_and_tools() {
        let lib = PartLibrary::new(vec![PartEntry::new("1/a", "A", box_mesh(1.0, 1.0, 1.0))]);
        let mut asm = Assembly::new();
        let a = asm.add_instance("a", lib.parts[0].as_part_ref(), DMat4::IDENTITY);
        let b = asm.add_instance("b", lib.parts[0].as_part_ref(), DMat4::IDENTITY);
        let mut ed = AssemblyEditor::new();
        let mut ctx = AsmCtx::new();
        ed.sel.instances = vec![a, b];
        assert!(handle(&mut ed, Action::AsmGroup, &mut asm, &lib, &mut ctx));
        assert_eq!(asm.groups.len(), 1);
        assert!(ctx.events.contains(&AsmEvent::Changed));
        ed.sel.instances = vec![a];
        handle(&mut ed, Action::AsmToggleFixed, &mut asm, &lib, &mut ctx);
        assert!(asm.instance(a).unwrap().fixed);
        handle(&mut ed, Action::AsmMateRevolute, &mut asm, &lib, &mut ctx);
        assert!(matches!(&ed.tool, Tool::Mate(t) if t.kind == MateKind::Revolute));
        handle(&mut ed, Action::Escape, &mut asm, &lib, &mut ctx);
        assert!(matches!(ed.tool, Tool::None));
        ed.sel.instances = vec![b];
        assert!(handle(&mut ed, Action::Delete, &mut asm, &lib, &mut ctx));
        assert_eq!(asm.instances.len(), 1);
        assert!(asm.groups[0].instances == vec![a]);
    }
}
