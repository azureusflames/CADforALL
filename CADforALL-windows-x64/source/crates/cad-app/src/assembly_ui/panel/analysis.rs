//! Interference results and exploded-view controls.

use super::super::library::PartLibrary;
use super::super::state::PanelView;
use super::super::tools::explode;
use super::super::AssemblyEditor;
use cad_assembly::Assembly;
use egui::Ui;

pub fn interference(ed: &mut AssemblyEditor, ui: &mut Ui, asm: &Assembly, parts: &PartLibrary) {
    ui.heading("Interference");
    let name = |id| asm.instance(id).map(|i| i.name.clone()).unwrap_or_default();
    match &ed.analysis.interference {
        None => {
            ui.label("Results are out of date.");
        }
        Some(list) if list.is_empty() => {
            ui.colored_label(ed.theme.ui.success, "No interfering instances.");
        }
        Some(list) => {
            for i in list.clone() {
                if ui.selectable_label(false, format!("{}  ×  {}", name(i.a), name(i.b))).clicked() {
                    ed.sel.clear();
                    ed.sel.instances.extend([i.a, i.b]);
                }
            }
        }
    }
    if ui.checkbox(&mut ed.show_interference, "Highlight in viewport").changed() {
        ed.scene_cache.invalidate();
    }
    ui.horizontal(|ui| {
        if ui.button("Check again").clicked() {
            super::super::analysis::run_interference(ed, asm, parts);
        }
        if ui.button("Close").clicked() {
            ed.panel_view = PanelView::Properties;
            ed.analysis.interference = None;
        }
    });
}

pub fn explode(ed: &mut AssemblyEditor, ui: &mut Ui, asm: &Assembly, parts: &PartLibrary) {
    ui.heading("Exploded view");
    ui.checkbox(&mut ed.explode.enabled, "Show exploded");
    ui.add(egui::Slider::new(&mut ed.explode.progress, 0.0..=1.0).text("progress"));
    let r = ui.add(egui::Slider::new(&mut ed.explode.factor, 0.1..=4.0).text("spread"));
    if r.changed() || (ed.explode.enabled && ed.explode.steps.is_empty()) {
        ed.explode.steps = explode::auto_steps(asm, parts, ed.explode.factor);
    }
    ui.label("Display only: the assembly itself does not move.");
    if ui.button("Close").clicked() {
        ed.explode.enabled = false;
        ed.panel_view = PanelView::Properties;
    }
}
