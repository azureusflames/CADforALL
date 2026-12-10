//! Bill of materials table.

use super::super::library::PartLibrary;
use super::super::AssemblyEditor;
use cad_assembly::util::bill_of_materials;
use cad_assembly::{Assembly, PartRef};
use egui::Ui;

pub fn show(ed: &mut AssemblyEditor, ui: &mut Ui, asm: &Assembly, parts: &PartLibrary) {
    ui.heading("Bill of materials");
    let rows = bill_of_materials(asm);
    if rows.is_empty() {
        ui.label("No active instances.");
    }
    egui::Grid::new("asm_bom").striped(true).num_columns(4).show(ui, |ui| {
        for h in ["Item", "Part", "Qty", "Mass"] {
            ui.strong(h);
        }
        ui.end_row();
        for r in &rows {
            ui.label(r.item.to_string());
            let name = match &r.part {
                PartRef::Part(_) => parts.get(&r.part).map(|p| super::super::tools::insert::short_name(&p.name).to_string()).unwrap_or_else(|| r.name.clone()),
                PartRef::SubAssembly(s) => s.clone(),
            };
            ui.label(name);
            ui.label(r.quantity.to_string());
            let mass = parts.get(&r.part).and_then(|p| p.mass).map(|m| format!("{:.4}", m.mass * r.quantity as f64)).unwrap_or_else(|| "-".into());
            ui.label(mass);
            ui.end_row();
        }
    });
    let total = cad_assembly::util::aggregate_mass_properties(asm, |p| parts.get(p).and_then(|e| e.mass));
    if total.mass > 0.0 {
        let c = total.center_of_mass;
        ui.label(format!("Total mass: {:.4}", total.mass));
        ui.label(format!("Center of mass: {}, {}, {}", ed.units.fmt_length(c.x), ed.units.fmt_length(c.y), ed.units.fmt_length(c.z)));
    }
    if ui.button("Close").clicked() {
        ed.panel_view = super::super::state::PanelView::Properties;
    }
}
