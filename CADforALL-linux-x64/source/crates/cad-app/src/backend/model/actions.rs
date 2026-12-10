//! Toolbar / menu / shortcut actions handled by the model backend.

use super::refmap::RefMap;
use super::ModelBackend;
use crate::backend::{BackendCtx, BackendEvent};
use crate::commands::{AppCommand, FileCommand, FilePick, Notification};
use crate::input::{Action, ActionContext};

impl ModelBackend {
    pub(crate) fn action(&mut self, a: Action, ctx: &mut BackendCtx) -> bool {
        if let Some(handled) = self.standard_part_action(a, ctx) {
            return handled;
        }
        if let Some(handled) = self.tab_action(a, ctx) {
            return handled;
        }
        if self.sketch.is_some() {
            return self.sketch_action(a, ctx);
        }
        if a.context() == ActionContext::Sketch && a != Action::FinishSketch {
            ctx.notify(Notification::info(format!("{}: start or edit a sketch first", a.label())));
            return true;
        }
        if self.dialog.is_some() && a.category() == "Features" {
            ctx.notify(Notification::info("Finish or cancel the current feature first"));
            return true;
        }
        match a {
            Action::Undo => self.undo_redo(true, ctx),
            Action::Redo => self.undo_redo(false, ctx),
            Action::NewDocument => self.new_document(ctx),
            Action::Save => self.save(ctx),
            Action::CloseDocument => self.new_document(ctx),
            Action::Delete => self.delete_selection(ctx),
            Action::Measure => self.tools.measure_open = !self.tools.measure_open,
            Action::MassProperties => self.tools.mass_open = true,
            Action::PrintCheck => self.print.open = !self.print.open,
            Action::ModelResolution => self.tools.resolution_open = true,
            Action::FinishSketch => {}
            a => {
                if super::dialogs::kind_for_action(a).is_some() {
                    self.open_feature_dialog(a, ctx);
                } else {
                    return false;
                }
            }
        }
        true
    }

    fn undo_redo(&mut self, undo: bool, ctx: &mut BackendCtx) {
        if self.dialog.is_some() {
            ctx.notify(Notification::info("Close the feature dialog first"));
            return;
        }
        let label = if undo { self.session.history.undo_label() } else { self.session.history.redo_label() }.map(str::to_owned);
        let ok = if undo { self.session.undo() } else { self.session.redo() };
        match (ok, label) {
            (true, Some(l)) => ctx.notify(Notification { toast: false, ..Notification::info(format!("{}: {l}", if undo { "Undo" } else { "Redo" })) }),
            (false, _) => ctx.notify(Notification::info(if undo { "Nothing to undo" } else { "Nothing to redo" })),
            _ => {}
        }
        self.sync.force = true;
    }

    fn new_document(&mut self, ctx: &mut BackendCtx) {
        if self.session.is_dirty() {
            ctx.events.push(BackendEvent::Command(AppCommand::Confirm {
                title: "Discard changes?".into(),
                message: "The document has unsaved changes. Start a new document anyway?".into(),
                then: Box::new(AppCommand::File(FileCommand::New)),
            }));
        } else {
            self.file_cmd(&FileCommand::New, ctx);
        }
    }

    fn save(&mut self, ctx: &mut BackendCtx) {
        match self.session.path.clone() {
            Some(p) => self.file_cmd(&FileCommand::SaveAs(p), ctx),
            None => ctx.events.push(BackendEvent::Command(AppCommand::File(FileCommand::Pick(FilePick::SaveAs)))),
        }
    }

    /// Delete key with a viewport selection: selected parts → "Delete parts" feature.
    fn delete_selection(&mut self, ctx: &mut BackendCtx) {
        let map = RefMap::new(self.base_state(), &self.cache);
        let bodies: Vec<_> = ctx.selection.iter().filter_map(|r| match r {
            crate::scene::SceneRef::Body(_) => map.to_model(r).and_then(|s| RefMap::body_of(&s)),
            _ => None,
        }).collect();
        if bodies.is_empty() {
            if !ctx.selection.is_empty() {
                ctx.notify(Notification::info("Select parts (or features in the tree) to delete"));
            }
            return;
        }
        self.delete_bodies(bodies);
        ctx.events.push(BackendEvent::SetSelection(Vec::new()));
    }
}
