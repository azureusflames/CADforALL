//! Insert parts list: every body of every part studio; click to place.

use super::super::library::PartLibrary;
use super::super::state::Tool;
use super::super::tools::insert;
use super::super::types::AsmEvent;
use super::super::AssemblyEditor;
use cad_assembly::Assembly;
use cad_core::DVec3;
use egui::Ui;

pub fn show(ed: &mut AssemblyEditor, ui: &mut Ui, asm: &mut Assembly, parts: &PartLibrary, out: &mut Vec<AsmEvent>) {
    let Tool::Insert { pending, filter } = &mut ed.tool else { return };
    ui.heading("Insert parts");
    ui.horizontal(|ui| {
        ui.label("Search");
        ui.text_edit_singleline(filter);
    });
    if parts.parts.is_empty() {
        ui.label("No parts yet: create bodies in a Part Studio first.");
    }
    let f = filter.to_lowercase();
    let mut place_now = None;
    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
        for p in parts.parts.iter().filter(|p| f.is_empty() || p.name.to_lowercase().contains(&f)) {
            let on = pending.as_deref() == Some(p.part_ref.as_str());
            if ui.selectable_label(on, &p.name).on_hover_text("Click, then click in the viewport to place").clicked() {
                if asm.instances.is_empty() {
                    place_now = Some(p.part_ref.clone());
                } else {
                    *pending = if on { None } else { Some(p.part_ref.clone()) };
                }
            }
        }
    });
    let mut at_origin = false;
    if pending.is_some() {
        ui.label("Click in the viewport to place the part.");
        at_origin = ui.button("Place at origin").clicked();
    }
    if at_origin {
        place_now = pending.take();
    }
    if ui.button("Done").clicked() {
        ed.tool = Tool::None;
    }
    if let Some(r) = place_now
        && let Some(p) = parts.get_str(&r)
    {
        let id = insert::insert(asm, p, DVec3::ZERO);
        ed.sel.clear();
        ed.sel.instances.push(id);
        ed.analysis.key = 0;
        out.push(AsmEvent::Changed);
        out.push(AsmEvent::ZoomFit);
    }
}
