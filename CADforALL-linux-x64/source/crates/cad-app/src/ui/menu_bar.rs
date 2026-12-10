//! Top menu bar. Every entry is an [`Action`] so shortcuts show automatically.

use crate::app::state::AppState;
use crate::input::Action;
use crate::ui::layout::{Layout, Pane};

fn item(ui: &mut egui::Ui, s: &mut AppState, a: Action) {
    let mut b = egui::Button::new(a.label());
    if let Some(k) = s.settings.keymap.shortcut_text(a) {
        b = b.shortcut_text(k);
    }
    if ui.add(b).clicked() {
        s.action(a);
        ui.close();
    }
}

fn check(ui: &mut egui::Ui, s: &mut AppState, a: Action, on: bool) {
    if toggle(ui, s, a, on) {
        ui.close();
    }
}

/// Highlighted (= on) toggle button; returns true when clicked. Leaves the menu open.
fn toggle(ui: &mut egui::Ui, s: &mut AppState, a: Action, on: bool) -> bool {
    let mut b = egui::Button::new(a.label()).selected(on);
    if let Some(k) = s.settings.keymap.shortcut_text(a) {
        b = b.shortcut_text(k);
    }
    let clicked = ui.add(b).clicked();
    if clicked {
        s.action(a);
    }
    clicked
}

pub fn show(ui: &mut egui::Ui, s: &mut AppState, layout: &Layout) {
    egui::MenuBar::new().ui(ui, |ui| {
        ui.menu_button("File", |ui| {
            for a in [Action::NewDocument, Action::Open] {
                item(ui, s, a);
            }
            recent_menu(ui, s);
            for a in [Action::Save, Action::SaveAs] {
                item(ui, s, a);
            }
            ui.separator();
            item(ui, s, Action::Import);
            item(ui, s, Action::Export);
            ui.separator();
            item(ui, s, Action::Settings);
            ui.separator();
            item(ui, s, Action::CloseDocument);
            item(ui, s, Action::Quit);
        });
        ui.menu_button("Edit", |ui| {
            for a in [Action::Undo, Action::Redo] {
                item(ui, s, a);
            }
            ui.separator();
            for a in [Action::Delete, Action::Rename, Action::SelectAll, Action::ClearSelection] {
                item(ui, s, a);
            }
        });
        ui.menu_button("View", |ui| view_menu(ui, s, layout));
        ui.menu_button("Insert", |ui| {
            for a in [Action::NewPartStudio, Action::NewAssembly, Action::NewDrawing] {
                item(ui, s, a);
            }
            ui.separator();
            for a in [Action::Gear, Action::Thread, Action::StandardPart, Action::Fit] {
                item(ui, s, a);
            }
        });
        category_menu(ui, s, "Sketch");
        category_menu(ui, s, "Constraints");
        category_menu(ui, s, "Features");
        ui.menu_button("Tools", |ui| {
            for a in [Action::Measure, Action::MassProperties, Action::PrintCheck] {
                item(ui, s, a);
            }
            ui.separator();
            item(ui, s, Action::ModelResolution);
            item(ui, s, Action::Settings);
        });
        ui.menu_button("Help", |ui| item(ui, s, Action::About));
    });
}

fn category_menu(ui: &mut egui::Ui, s: &mut AppState, cat: &str) {
    ui.menu_button(cat, |ui| {
        for a in Action::ALL.iter().filter(|a| a.category() == cat) {
            item(ui, s, *a);
        }
    });
}

fn view_menu(ui: &mut egui::Ui, s: &mut AppState, layout: &Layout) {
    ui.menu_button("Standard views", |ui| {
        for a in [Action::ViewFront, Action::ViewBack, Action::ViewLeft, Action::ViewRight, Action::ViewTop, Action::ViewBottom, Action::ViewIso] {
            item(ui, s, a);
        }
    });
    for a in [Action::NormalTo, Action::ZoomFit, Action::ZoomIn, Action::ZoomOut] {
        item(ui, s, a);
    }
    ui.separator();
    let vp = s.settings.viewport.clone();
    check(ui, s, Action::ToggleProjection, vp.projection == crate::settings::viewport::Projection::Perspective);
    check(ui, s, Action::ToggleGrid, vp.show_grid);
    check(ui, s, Action::TogglePlanes, vp.show_planes);
    check(ui, s, Action::ToggleEdges, vp.show_edges);
    let sec = s.viewport.section.enabled;
    check(ui, s, Action::SectionView, sec);
    ui.separator();
    ui.label("Panes (highlighted = shown)");
    toggle(ui, s, Action::ToggleFeatureTree, layout.is_open(Pane::FeatureTree));
    toggle(ui, s, Action::ToggleProperties, layout.is_open(Pane::Properties));
    toggle(ui, s, Action::ToggleErrorLog, layout.is_open(Pane::Log));
    toggle(ui, s, Action::ToggleVariables, layout.is_open(Pane::Variables));
    toggle(ui, s, Action::ToggleToolbar, layout.show_toolbar);
    toggle(ui, s, Action::ToggleStatusBar, layout.show_status_bar);
    toggle(ui, s, Action::ToggleDocTabs, layout.show_doc_tabs);
    let locked = s.settings.general.lock_panes;
    let b = egui::Button::new("Lock panes in place").selected(locked).shortcut_text(crate::ui::settings_window::lock_text(locked));
    if ui.add(b).on_hover_text("Locked: panes can't be dragged to another place or resized").clicked() {
        s.settings.general.lock_panes = !locked;
        s.settings_dirty = true;
    }
    ui.separator();
    item(ui, s, Action::ResetLayout);
}

fn recent_menu(ui: &mut egui::Ui, s: &mut AppState) {
    let recent = s.settings.general.recent_files.clone();
    ui.add_enabled_ui(!recent.is_empty(), |ui| {
        ui.menu_button("Open recent", |ui| {
            for p in recent {
                let label = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                if ui.button(label).on_hover_text(p.display().to_string()).clicked() {
                    let open = crate::commands::AppCommand::File(crate::commands::FileCommand::Open(p));
                    if s.backend.view().dirty {
                        s.push(crate::commands::AppCommand::Confirm { title: "Discard changes?".into(), message: "The document has unsaved changes. Open another document anyway?".into(), then: Box::new(open) });
                    } else {
                        s.push(open);
                    }
                    ui.close();
                }
            }
        });
    });
}
