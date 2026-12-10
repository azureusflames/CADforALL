//! Settings → General rows for local AI control (drawn inside the page's grid).

use crate::settings::general::GeneralSettings;

/// Draw the rows; returns true when a setting changed.
pub fn settings_rows(ui: &mut egui::Ui, g: &mut GeneralSettings) -> bool {
    let mut changed = false;
    ui.label("Allow local AI control");
    changed |= ui
        .checkbox(&mut g.ai_control, "")
        .on_hover_text("Lets AI agents on this computer (e.g. `cadforall-cli mcp --live`) edit the open document. Off by default. Only 127.0.0.1, token protected.")
        .changed();
    ui.end_row();
    ui.label("AI link port (127.0.0.1)");
    changed |= ui.add(egui::DragValue::new(&mut g.ai_port).range(1024..=65535).speed(1.0)).changed();
    ui.end_row();
    ui.label("AI link status");
    ui.label(super::link::status());
    ui.end_row();
    ui.label("Token file");
    let path = cad_automation::live::link_file().map(|p| p.display().to_string()).unwrap_or_else(|| "(no config directory)".into());
    ui.add(egui::Label::new(egui::RichText::new(path).monospace()).wrap()).on_hover_text("Written while AI control is on: port + random token; clients must send the token first.");
    ui.end_row();
    changed
}
