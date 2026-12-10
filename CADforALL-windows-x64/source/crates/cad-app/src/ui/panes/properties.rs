//! Properties pane: the active feature dialog, or info about the selection.

use crate::app::state::AppState;
use crate::commands::AppCommand;
use crate::ui::widgets::dialog::view;
use egui::RichText;

pub fn show(ui: &mut egui::Ui, s: &mut AppState) {
    if let Some(d) = s.dialog.as_mut() {
        let cmds = view::show(ui, d, &s.settings.units, &s.theme);
        s.queue.extend(cmds.into_iter().map(AppCommand::Dialog));
        return;
    }
    let selection = s.highlights.selected.clone();
    let mut u = crate::backend::UiCtx { theme: &s.theme, settings: &s.settings, selection: &selection, queue: &mut s.queue };
    if s.backend.pane_ui(crate::backend::BackendPane::Properties, ui, &mut u) {
        return;
    }
    ui.label(RichText::new("Selection").strong());
    ui.separator();
    if s.highlights.selected.is_empty() {
        ui.label(RichText::new("Nothing selected. Click faces, edges or features, or start a feature from the toolbar.").color(s.theme.ui.text_weak));
    }
    for r in &s.highlights.selected {
        ui.label(r.label());
    }
    if let Some(p) = s.cursor_world {
        ui.add_space(8.0);
        ui.label(RichText::new("Cursor").strong());
        let u = &s.settings.units;
        ui.label(format!("X {}\nY {}\nZ {}", u.fmt_length(p.x), u.fmt_length(p.y), u.fmt_length(p.z)));
    }
}
