//! Viewport interaction: hover (connector previews), clicks (selection,
//! mate picks, part placement, dialog selections) and instance dragging.

use super::dialogs;
use super::ids::{decode_body, BodyKind};
use super::library::PartLibrary;
use super::state::{DialogPurpose, Tool};
use super::tools::{drag, insert, mate};
use super::types::{AsmEvent, AsmViewportInput, DragPhase};
use super::AssemblyEditor;
use crate::scene::{PickResult, SceneRef};
use cad_assembly::Assembly;

fn body_of(r: &SceneRef) -> Option<u64> {
    match *r {
        SceneRef::Body(b) | SceneRef::Face { body: b, .. } | SceneRef::Edge { body: b, .. } | SceneRef::Vertex { body: b, .. } => Some(b),
        _ => None,
    }
}

fn wants_connectors(ed: &AssemblyEditor) -> bool {
    matches!(ed.tool, Tool::Mate(_))
}

pub fn handle(ed: &mut AssemblyEditor, inp: &AsmViewportInput, asm: &mut Assembly, parts: &PartLibrary) -> Vec<AsmEvent> {
    let mut out = Vec::new();
    hover(ed, inp, asm, parts);
    if let Some(d) = inp.drag {
        handle_drag(ed, inp, d.phase, d.start, asm, &mut out);
    }
    if let Some(click) = inp.click {
        out.extend(handle_click(ed, click, inp, asm, parts));
    }
    out
}

fn hover(ed: &mut AssemblyEditor, inp: &AsmViewportInput, asm: &Assembly, parts: &PartLibrary) {
    let Some(h) = inp.hover else {
        ed.hover = None;
        ed.hover_ref = None;
        return;
    };
    if body_of(&h.target).is_some_and(|b| decode_body(b) == BodyKind::Preview) {
        return; // the cursor is over the preview triad itself: keep it stable
    }
    ed.hover_ref = Some(h.target);
    ed.hover = if wants_connectors(ed) { mate::connector_from_pick(asm, parts, &h) } else { None };
}

fn handle_drag(ed: &mut AssemblyEditor, inp: &AsmViewportInput, phase: DragPhase, start: Option<PickResult>, asm: &mut Assembly, out: &mut Vec<AsmEvent>) {
    match phase {
        DragPhase::Start => {
            if ed.is_busy() {
                return;
            }
            let Some(p) = start else { return };
            let Some(BodyKind::Instance(id)) = body_of(&p.target).map(decode_body) else { return };
            match drag::begin(asm, id, p.point, inp.view_dir) {
                Ok(st) => {
                    if !ed.sel.instances.contains(&id) {
                        ed.sel.clear();
                        ed.sel.instances.push(id);
                    }
                    ed.drag = Some(st);
                }
                Err(e) => out.push(AsmEvent::Status(e)),
            }
        }
        DragPhase::Move => {
            if let (Some(st), Some(ray)) = (ed.drag.as_mut(), inp.cursor_ray) {
                drag::update(st, asm, ray);
            }
        }
        DragPhase::End => {
            if let Some(st) = ed.drag.take()
                && st.moved
            {
                ed.analysis.key = 0;
                out.push(AsmEvent::Changed);
            }
        }
    }
}

fn handle_click(ed: &mut AssemblyEditor, click: Option<PickResult>, inp: &AsmViewportInput, asm: &mut Assembly, parts: &PartLibrary) -> Vec<AsmEvent> {
    // Dialog selection fields take clicks first.
    if let Some(p) = &click
        && ed.dialog.as_ref().is_some_and(|d| d.dialog.active_selection.is_some())
        && dialogs::offer_pick(ed, p, asm, parts)
    {
        return Vec::new();
    }
    match ed.tool.clone() {
        Tool::Insert { pending: Some(part_ref), filter } => {
            let Some(part) = parts.get_str(&part_ref) else { return vec![AsmEvent::Status("Part no longer exists".into())] };
            let at = insert::placement_point(click.as_ref(), inp.cursor_ray);
            let id = insert::insert(asm, part, at);
            ed.tool = Tool::Insert { pending: None, filter };
            ed.sel.clear();
            ed.sel.instances.push(id);
            ed.analysis.key = 0;
            vec![AsmEvent::Changed, AsmEvent::Status(format!("Inserted {}", asm.instance(id).map(|i| i.name.as_str()).unwrap_or("")))]
        }
        Tool::Mate(mut tool) => {
            let Some(pick) = click.as_ref().and_then(|p| mate::connector_from_pick(asm, parts, p)) else {
                return vec![AsmEvent::Status("Hover a face, edge or vertex of an instance to pick a mate connector".into())];
            };
            let Some(first) = tool.first else {
                tool.first = Some(pick);
                ed.tool = Tool::Mate(tool);
                return vec![AsmEvent::Status("Pick the second mate connector on another instance".into())];
            };
            finish_mate(ed, tool.kind, first, pick, asm)
        }
        _ => select(ed, click, inp.modifiers, asm),
    }
}

/// Create the mate, solve, and open its dialog.
fn finish_mate(ed: &mut AssemblyEditor, kind: cad_assembly::MateKind, a: super::state::ConnectorPick, b: super::state::ConnectorPick, asm: &mut Assembly) -> Vec<AsmEvent> {
    let snapshot = asm.clone();
    let mut base = asm.clone();
    let id = match mate::create_mate(&mut base, kind, &a, &b) {
        Ok(id) => id,
        Err(e) => return vec![AsmEvent::Status(e)],
    };
    let Some(m) = base.mate(id).cloned() else { return Vec::new() };
    ed.tool = Tool::None;
    ed.hover = None;
    ed.sel.clear();
    ed.sel.mates.push(id);
    dialogs::open(ed, dialogs::mate::build(&m, true), DialogPurpose::Mate { mate: id, new: true }, snapshot, base);
    let mut out = Vec::new();
    if let Err(e) = dialogs::preview(ed, asm, &PartLibrary::default()) {
        out.push(AsmEvent::Status(e));
    }
    out.push(AsmEvent::Status(format!("{} mate created — adjust and accept", mate::kind_label(kind))));
    out
}

fn select(ed: &mut AssemblyEditor, click: Option<PickResult>, mods: egui::Modifiers, asm: &Assembly) -> Vec<AsmEvent> {
    let additive = mods.ctrl || mods.shift || mods.command;
    let Some(p) = click else {
        if !additive {
            ed.sel.clear();
        }
        return Vec::new();
    };
    match body_of(&p.target).map(decode_body) {
        Some(BodyKind::Instance(id)) => {
            ed.sel.mates.clear();
            ed.sel.toggle_instance(id, additive);
            let name = asm.instance(id).map(|i| i.name.clone()).unwrap_or_default();
            vec![AsmEvent::Status(name)]
        }
        Some(BodyKind::Connector(cid)) => {
            if !additive {
                ed.sel.clear();
            }
            for m in asm.mates.iter().filter(|m| m.a == cid || m.b == cid) {
                if !ed.sel.mates.contains(&m.id) {
                    ed.sel.mates.push(m.id);
                }
            }
            Vec::new()
        }
        _ => Vec::new(),
    }
}
