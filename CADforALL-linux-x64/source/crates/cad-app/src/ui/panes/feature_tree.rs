//! Feature tree pane: feature list with rollback bar + parts list.

use crate::app::state::AppState;
use crate::commands::AppCommand;
use crate::ui::widgets::tree::view;
use egui::RichText;

pub fn show(ui: &mut egui::Ui, s: &mut AppState) {
    let selection = s.highlights.selected.clone();
    let mut u = crate::backend::UiCtx { theme: &s.theme, settings: &s.settings, selection: &selection, queue: &mut s.queue };
    if s.backend.pane_ui(crate::backend::BackendPane::FeatureTree, ui, &mut u) {
        return;
    }
    let v = s.backend.view();
    let (tree, parts, rollback) = (v.tree.to_vec(), v.parts.to_vec(), v.rollback);
    let name = v.document_name.to_owned();
    ui.label(RichText::new(name).strong());
    ui.separator();
    let cmds = view::show_list(ui, &tree, Some(rollback), &mut s.tree_state, &s.theme);
    if !parts.is_empty() {
        ui.add_space(8.0);
        ui.label(RichText::new(format!("Parts ({})", parts.len())).strong());
        ui.separator();
        let more = view::show_list(ui, &parts, None, &mut s.tree_state, &s.theme);
        s.queue.extend(more.into_iter().map(AppCommand::Tree));
    }
    view::fill_rest(ui, &mut s.tree_state);
    s.queue.extend(cmds.into_iter().map(AppCommand::Tree));
}
