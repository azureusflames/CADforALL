//! Tests of the sketch editor (tool state machines, inference, dimensions, edits).

mod text;
mod dimension;
mod draw;
mod edit;
mod infer;
mod overlay;

use super::{SketchEditor, SketchEvent, SketchHit, ToolKind, ViewportInput};
use crate::input::Action;
use crate::settings::units::UnitSettings;
use cad_core::{DVec2, Plane};
use cad_sketch::{ConstraintKind, Geometry, Sketch};

pub fn v(x: f64, y: f64) -> DVec2 {
    DVec2::new(x, y)
}

pub fn editor(sk: Sketch) -> SketchEditor {
    let mut ed = SketchEditor::new(sk, Plane::XY, &UnitSettings::default());
    ed.handle_viewport(&input(v(1e6, 1e6)));
    ed
}

pub fn input(p: DVec2) -> ViewportInput {
    ViewportInput { cursor_plane: Some(p), pixel_size: 0.1, ..Default::default() }
}

/// Move the cursor (for previews / hover).
pub fn hover(ed: &mut SketchEditor, p: DVec2) -> Vec<SketchEvent> {
    ed.handle_viewport(&input(p))
}

/// Move + click.
pub fn click(ed: &mut SketchEditor, p: DVec2) -> Vec<SketchEvent> {
    hover(ed, p);
    ed.handle_viewport(&ViewportInput { primary_pressed: true, primary_released: true, primary_clicked: true, ..input(p) })
}

pub fn shift_click(ed: &mut SketchEditor, p: DVec2) -> Vec<SketchEvent> {
    let mods = egui::Modifiers { shift: true, ..Default::default() };
    ed.handle_viewport(&ViewportInput { modifiers: mods, ..input(p) });
    ed.handle_viewport(&ViewportInput { primary_pressed: true, primary_released: true, primary_clicked: true, modifiers: mods, ..input(p) })
}

pub fn double_click(ed: &mut SketchEditor, p: DVec2) -> Vec<SketchEvent> {
    click(ed, p);
    ed.handle_viewport(&ViewportInput { primary_pressed: true, primary_released: true, primary_clicked: true, double_clicked: true, ..input(p) })
}

pub fn drag(ed: &mut SketchEditor, from: DVec2, to: DVec2) -> Vec<SketchEvent> {
    hover(ed, from);
    ed.handle_viewport(&ViewportInput { primary_pressed: true, ..input(from) });
    let mid = (from + to) * 0.5;
    ed.handle_viewport(&ViewportInput { dragging: true, drag_delta_plane: mid - from, ..input(mid) });
    ed.handle_viewport(&ViewportInput { dragging: true, drag_delta_plane: to - mid, ..input(to) });
    ed.handle_viewport(&ViewportInput { primary_released: true, ..input(to) })
}

pub fn typed(ed: &mut SketchEditor, text: &str) -> Vec<SketchEvent> {
    let p = ed.cursor.as_ref().map_or(v(1e6, 1e6), |c| c.raw);
    ed.handle_viewport(&ViewportInput { keys_typed: text.into(), ..input(p) })
}

pub fn tool(ed: &mut SketchEditor, a: Action) {
    assert!(ed.handle_action(a));
}

pub fn count<F: Fn(&ConstraintKind) -> bool>(sk: &Sketch, f: F) -> usize {
    sk.constraints.values().filter(|c| f(&c.kind)).count()
}

pub fn lines(sk: &Sketch) -> Vec<u64> {
    sk.entities.values().filter(|e| e.geom.is_line()).map(|e| e.id).collect()
}

pub fn line_ends(sk: &Sketch, l: u64) -> (u64, u64) {
    match sk.geometry(l) {
        Some(Geometry::Line { p1, p2 }) => (*p1, *p2),
        _ => panic!("not a line"),
    }
}

#[test]
fn api_basics() {
    let mut ed = editor(Sketch::new());
    assert_eq!(ed.active_tool(), ToolKind::Select);
    tool(&mut ed, Action::SketchLine);
    assert_eq!(ed.active_tool(), ToolKind::Line);
    let ev = ed.take_events();
    assert!(ev.iter().any(|e| matches!(e, SketchEvent::Status(s) if s.contains("Line"))), "{ev:?}");
    assert!(ed.handle_action(Action::Escape));
    assert_eq!(ed.active_tool(), ToolKind::Select);
    assert!(!ed.handle_action(Action::Escape));
    assert!(ed.handle_action(Action::FinishSketch));
    assert!(ed.take_events().contains(&SketchEvent::Finished));
    assert_eq!(SketchHit::from_scene_ref(&crate::scene::SceneRef::SketchEntity { sketch: 0, entity: 4 }, 0), Some(SketchHit::Entity(4)));
}
