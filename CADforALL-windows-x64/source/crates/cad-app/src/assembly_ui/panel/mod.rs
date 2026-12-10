//! Properties-pane content of the assembly editor.

mod analysis;
mod bom;
mod insert;
mod props;
mod tools;

use super::library::PartLibrary;
use super::state::{PanelView, Tool};
use super::types::{AsmCtx, AsmEvent};
use super::{actions, dialogs, AssemblyEditor};
use crate::input::Action;
use cad_assembly::Assembly;
use egui::Ui;

/// Run an action from a panel button.
pub(super) fn run(ed: &mut AssemblyEditor, a: Action, asm: &mut Assembly, parts: &PartLibrary, out: &mut Vec<AsmEvent>) {
    let mut ctx = AsmCtx::new();
    actions::handle(ed, a, asm, parts, &mut ctx);
    out.extend(ctx.events);
}

/// Small icon+label button for an action.
pub(super) fn action_button(ui: &mut Ui, a: Action) -> bool {
    ui.button(a.label()).on_hover_text(a.label()).clicked()
}

fn header(ed: &mut AssemblyEditor, ui: &mut Ui, asm: &mut Assembly, parts: &PartLibrary, out: &mut Vec<AsmEvent>) {
    ui.horizontal_wrapped(|ui| {
        for a in [Action::AsmInsert, Action::AsmMate, Action::AsmBom, Action::AsmInterference, Action::AsmExplode] {
            if action_button(ui, a) {
                run(ed, a, asm, parts, out);
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        if ui.checkbox(&mut ed.show_connectors, "Show mate connectors").changed() {
            ed.scene_cache.invalidate();
        }
        if let Some(d) = &ed.analysis.dof {
            ui.label(format!("Assembly DOF: {}", d.total));
        }
    });
    if let Some(s) = &ed.analysis.solve
        && !s.conflicts.is_empty()
    {
        ui.colored_label(ed.theme.ui.error, format!("{} mate(s) cannot be satisfied", s.conflicts.len()));
    }
    ui.separator();
}

pub fn show(ed: &mut AssemblyEditor, ui: &mut Ui, asm: &mut Assembly, parts: &PartLibrary) -> Vec<AsmEvent> {
    let mut out = Vec::new();
    super::analysis::refresh(ed, asm);
    header(ed, ui, asm, parts, &mut out);
    if ed.dialog.is_some() {
        dialog(ed, ui, asm, parts, &mut out);
        return out;
    }
    match &ed.tool {
        Tool::Insert { .. } => insert::show(ed, ui, asm, parts, &mut out),
        Tool::Mate(_) => tools::mate(ed, ui, asm, &mut out),
        Tool::Animate(_) => tools::animate(ed, ui, asm, &mut out),
        Tool::None => match ed.panel_view {
            PanelView::Properties => props::show(ed, ui, asm, parts, &mut out),
            PanelView::Bom => bom::show(ed, ui, asm, parts),
            PanelView::Interference => analysis::interference(ed, ui, asm, parts),
            PanelView::Explode => analysis::explode(ed, ui, asm, parts),
        },
    }
    out
}

fn dialog(ed: &mut AssemblyEditor, ui: &mut Ui, asm: &mut Assembly, parts: &PartLibrary, out: &mut Vec<AsmEvent>) {
    let Some(d) = ed.dialog.as_mut() else { return };
    if let super::state::DialogPurpose::Mate { mate, .. } = d.purpose
        && let Some(m) = asm.mate(mate)
    {
        for (label, c) in [("First", m.a), ("Second", m.b)] {
            let text = asm
                .connector(c)
                .and_then(|c| asm.instance(c.instance).map(|i| format!("{label}: {} — {}", i.name, c.name)))
                .unwrap_or_default();
            ui.label(text);
        }
        if let Some(v) = cad_assembly::solver::mate_value(asm, mate) {
            let txt = match m.kind.primary_value() {
                Some(cad_assembly::mate::ValueKind::Angle) => ed.units.fmt_angle(v),
                _ => ed.units.fmt_length(v),
            };
            ui.label(format!("Current value: {txt}"));
        }
        ui.separator();
    }
    let cmds = crate::ui::widgets::dialog::view::show(ui, &mut d.dialog, &ed.units, &ed.theme);
    out.extend(dialogs::handle_commands(ed, cmds, asm, parts));
}
