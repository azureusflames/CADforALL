//! Graphics pane: hosts the 3D viewport and turns its output into commands.
//! The backend may replace the whole area (assembly / drawing tabs) and
//! receives raw pointer input every frame (sketch mode).

use crate::app::state::AppState;
use crate::backend::{BackendCtx, BackendEvent, UiCtx, ViewportPointer};
use crate::commands::{AppCommand, SelectionCommand};
use crate::render::viewport::{ViewportInputs, ViewportOutput};

pub fn show(ui: &mut egui::Ui, s: &mut AppState) {
    {
        let selection = s.highlights.selected.clone();
        let mut u = UiCtx { theme: &s.theme, settings: &s.settings, selection: &selection, queue: &mut s.queue };
        if s.backend.central_ui(ui, &mut u) {
            return;
        }
    }
    let highlights = s.display_highlights();
    let filter = s.dialog.as_ref().and_then(|d| d.active_filter());
    s.viewport.analysis = s.backend.analysis_overlay();
    s.viewport.underlays = s.backend.underlays();
    let view = s.backend.view();
    let inputs = ViewportInputs { scene: view.scene, highlights: &highlights, theme: &s.theme, settings: &s.settings, pick_filter: filter };
    let out = s.viewport.ui(ui, &inputs);
    s.cursor_world = out.cursor_world;
    let consumed = backend_pointer(ui, s, &out);
    let hovered = out.hovered.map(|h| h.target);
    if hovered != s.highlights.hovered {
        s.queue.push(AppCommand::Selection(SelectionCommand::Hover(hovered)));
    }
    if let Some((pick, additive)) = out.clicked
        && !consumed {
            s.queue.push(AppCommand::Selection(SelectionCommand::Click { pick, additive }));
        }
}

/// Forward pointer state to the backend; returns true if it consumed clicks.
fn backend_pointer(ui: &egui::Ui, s: &mut AppState, out: &ViewportOutput) -> bool {
    let cam = &s.viewport.camera;
    let ray = out.hover_pos.map(|p| {
        let r = cam.ray_screen(out.rect, p);
        (r.origin, r.dir)
    });
    let mut keys = String::new();
    let (pressed, released, down, modifiers) = ui.input(|i| {
        for e in &i.events {
            match e {
                egui::Event::Text(t) => keys.push_str(t),
                egui::Event::Key { key: egui::Key::Backspace, pressed: true, .. } => keys.push('\u{8}'),
                egui::Event::Key { key: egui::Key::Enter, pressed: true, .. } => keys.push('\n'),
                egui::Event::Key { key: egui::Key::Escape, pressed: true, .. } => keys.push('\u{1b}'),
                _ => {}
            }
        }
        (i.pointer.primary_pressed(), i.pointer.primary_released(), i.pointer.primary_down(), i.modifiers)
    });
    let over = out.hover_pos.is_some();
    let p = ViewportPointer {
        ray,
        world_per_point: cam.world_per_point(out.rect.height()),
        primary_pressed: pressed && over,
        primary_released: released,
        primary_down: down,
        clicked: out.clicked.is_some(),
        double_clicked: out.double_clicked.is_some(),
        modifiers,
        hovered: out.hovered,
        keys_typed: if ui.ctx().memory(|m| m.focused().is_none()) { keys } else { String::new() },
    };
    let selection = s.highlights.selected.clone();
    let mut ctx = BackendCtx { selection: &selection, units: &s.settings.units, dialog: s.dialog.as_ref(), events: Vec::new() };
    let used = s.backend.viewport_input(&p, &mut ctx);
    for e in ctx.events {
        match e {
            BackendEvent::Notify(n) => s.queue.push(AppCommand::Notify(n)),
            BackendEvent::Command(c) => s.queue.push(c),
            BackendEvent::SetSelection(v) => s.highlights.selected = v,
            _ => {}
        }
    }
    used
}
