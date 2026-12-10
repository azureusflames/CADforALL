//! Internal plumbing: running tools with undo bookkeeping, post-edit solving.

use super::api::SketchEvent;
use super::editor::SketchEditor;
use super::tools::{Tool, ToolCx};

impl SketchEditor {
    pub(super) fn tool_cx(&mut self) -> ToolCx<'_> {
        ToolCx {
            sk: &mut self.sketch,
            sel: &mut self.sel,
            ext: &mut self.ext,
            units: &self.units,
            vars: &self.vars,
            construction: self.construction_mode,
            changed: false,
            status: None,
            edit_dim: None,
            exit_tool: false,
        }
    }

    /// Run `f` on the active tool; records undo, solves and reports.
    pub(super) fn with_tool(&mut self, f: impl FnOnce(&mut dyn Tool, &mut ToolCx)) -> Vec<SketchEvent> {
        let Some(mut t) = self.tool.take() else { return vec![] };
        let before = self.sketch.clone();
        let (changed, status, edit, exit) = {
            let mut cx = self.tool_cx();
            f(t.as_mut(), &mut cx);
            (cx.changed, cx.status, cx.edit_dim, cx.exit_tool)
        };
        self.tool = (!exit).then_some(t);
        let mut ev = vec![];
        if changed {
            self.history.push(before);
            ev.extend(self.after_edit());
        }
        if let Some(d) = edit {
            ev.extend(self.start_edit(d));
        }
        match status {
            Some(s) => ev.push(self.set_status(s)),
            None if !changed => ev.extend(self.refresh_status()),
            None => {}
        }
        ev
    }

    /// Apply a direct edit (not via a tool) with undo.
    pub(super) fn edit_sketch(&mut self, f: impl FnOnce(&mut cad_sketch::Sketch) -> bool) -> Vec<SketchEvent> {
        let before = self.sketch.clone();
        if !f(&mut self.sketch) {
            return vec![];
        }
        self.history.push(before);
        self.after_edit()
    }

    /// After any mutation: prune stale references, solve, report.
    pub(super) fn after_edit(&mut self) -> Vec<SketchEvent> {
        self.sel.prune(&self.sketch);
        self.ext.prune(&self.sketch);
        if let Some(e) = &self.edit
            && !self.sketch.constraints.contains_key(&e.constraint)
        {
            self.edit = None;
        }
        self.solve();
        let mut ev = vec![SketchEvent::Changed];
        ev.extend(self.refresh_status());
        ev
    }

    pub(super) fn undo(&mut self) -> Vec<SketchEvent> {
        match self.history.undo(&self.sketch) {
            Some(s) => {
                self.sketch = s;
                self.edit = None;
                self.after_edit()
            }
            None => vec![],
        }
    }

    pub(super) fn redo(&mut self) -> Vec<SketchEvent> {
        match self.history.redo(&self.sketch) {
            Some(s) => {
                self.sketch = s;
                self.after_edit()
            }
            None => vec![],
        }
    }
}
