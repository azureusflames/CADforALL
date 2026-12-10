//! Toolbar / shortcut actions in sketch mode.

use super::api::{SketchEvent, SketchHit};
use super::constrain::{add_all, constraints_for, is_constraint_action};
use super::editor::SketchEditor;
use super::tools::ToolKind;
use crate::input::Action;

impl SketchEditor {
    /// Handle an action; returns true if it was consumed. Resulting events are
    /// queued (see [`SketchEditor::take_events`]).
    pub fn handle_action(&mut self, a: Action) -> bool {
        let (handled, ev) = self.action(a);
        self.pending.extend(ev);
        handled
    }

    fn action(&mut self, a: Action) -> (bool, Vec<SketchEvent>) {
        if let Some(kind) = ToolKind::from_action(a) {
            if self.edit.is_some() {
                let ev = self.commit_edit();
                if self.edit.is_some() {
                    return (true, ev);
                }
            }
            return (true, self.set_tool(kind));
        }
        if is_constraint_action(a) {
            return (true, self.constrain(a));
        }
        match a {
            Action::FinishSketch => {
                let mut ev = self.commit_edit();
                ev.extend(self.with_tool(|t, cx| {
                    t.finish(cx);
                }));
                ev.push(SketchEvent::Finished);
                (true, ev)
            }
            Action::SketchConstruction => (true, self.toggle_construction()),
            Action::SketchImage => (true, self.insert_image_dialog()),
            Action::Delete => (!self.sel.is_empty(), self.delete_selection()),
            Action::Escape => self.escape(),
            Action::Confirm => self.confirm(),
            Action::Undo => {
                self.edit = None;
                let ev = self.undo();
                (!ev.is_empty(), ev)
            }
            Action::Redo => {
                let ev = self.redo();
                (!ev.is_empty(), ev)
            }
            Action::SelectAll => {
                self.sel.entities = self.sketch.curve_ids();
                (true, self.refresh_status())
            }
            Action::ClearSelection => {
                self.sel.clear();
                (true, vec![])
            }
            _ => (false, vec![]),
        }
    }

    fn constrain(&mut self, a: Action) -> Vec<SketchEvent> {
        match constraints_for(&self.sketch, &self.sel, a) {
            Ok(cs) => {
                let mut ev = self.edit_sketch(|sk| !add_all(sk, cs).is_empty());
                self.sel.clear();
                ev.extend(self.refresh_status());
                ev
            }
            Err(msg) => vec![self.set_status(format!("{}: {msg}", a.label()))],
        }
    }

    fn toggle_construction(&mut self) -> Vec<SketchEvent> {
        let curves = self.sel.curves(&self.sketch);
        if curves.is_empty() {
            self.construction_mode = !self.construction_mode;
            let s = if self.construction_mode { "Construction mode on" } else { "Construction mode off" };
            return vec![self.set_status(s.into())];
        }
        let make = !curves.iter().all(|c| self.sketch.entities.get(c).is_some_and(|e| e.construction));
        self.edit_sketch(|sk| {
            cad_sketch::ops::convert_to_construction(sk, &curves, make);
            true
        })
    }

    fn delete_selection(&mut self) -> Vec<SketchEvent> {
        if self.sel.is_empty() {
            return vec![];
        }
        let (ents, cons) = (self.sel.entities.clone(), self.sel.constraints.clone());
        let ev = self.edit_sketch(|sk| {
            for c in &cons {
                cad_sketch::ops::delete_constraint(sk, *c);
            }
            let ents: Vec<u64> = ents.iter().copied().filter(|e| sk.entities.contains_key(e)).collect();
            cad_sketch::ops::delete_entities(sk, &ents);
            true
        });
        self.sel.clear();
        ev
    }

    fn escape(&mut self) -> (bool, Vec<SketchEvent>) {
        if self.edit.take().is_some() {
            return (true, self.refresh_status());
        }
        if self.tool.is_some() {
            let mut consumed = false;
            let mut ev = self.with_tool(|t, cx| consumed = t.escape(cx));
            if !consumed {
                self.tool = None;
                ev.extend(self.refresh_status());
            }
            return (true, ev);
        }
        if !self.sel.is_empty() {
            self.sel.clear();
            return (true, self.refresh_status());
        }
        (false, vec![])
    }

    fn confirm(&mut self) -> (bool, Vec<SketchEvent>) {
        if self.edit.is_some() {
            return (true, self.commit_edit());
        }
        let mut consumed = false;
        let ev = self.with_tool(|t, cx| consumed = t.finish(cx));
        (consumed, ev)
    }

    /// Select a single constraint (e.g. from the constraint list).
    pub fn select_constraint(&mut self, c: u64) {
        self.sel.clear();
        self.sel.add(SketchHit::Constraint(c));
    }
}
