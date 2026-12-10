//! Hole callouts in the drawing editor: a combo box listing the source
//! studio's hole callouts (from Hole features), inserted as note / leader
//! text, e.g. "4X ⌀6.6 THRU, ⌴ ⌀11 ↧ 6.5".

use cad_drawing::annotation::AnnotationKind;
use cad_drawing::Drawing;
use egui::Ui;

/// Combo box "Hole callout"; returns the picked callout.
pub fn pick(ui: &mut Ui, callouts: &[String]) -> Option<String> {
    if callouts.is_empty() {
        return None;
    }
    let mut out = None;
    egui::ComboBox::from_label("Hole callout").selected_text("Insert…").show_ui(ui, |ui| {
        for c in callouts {
            if ui.selectable_label(false, c).clicked() {
                out = Some(c.clone());
            }
        }
    });
    out
}

/// For a selected note / leader: replace its text with a picked callout.
pub fn apply_to(ui: &mut Ui, d: &mut Drawing, id: u64, callouts: &[String]) -> bool {
    let Some(a) = d.annotations.iter_mut().find(|a| a.id == id) else { return false };
    let text = match &mut a.kind {
        AnnotationKind::Note { text, .. } | AnnotationKind::Leader { text, .. } => text,
        _ => return false,
    };
    match pick(ui, callouts) {
        Some(c) => {
            *text = c;
            true
        }
        None => false,
    }
}
