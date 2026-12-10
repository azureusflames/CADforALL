//! Document tabs: part studios (add / rename / delete), assemblies and
//! drawings (create / rename / delete; their editors are hosted in the
//! graphics area when the tab is active).

use super::ModelBackend;
use crate::backend::{BackendCtx, BackendEvent, DocTab};
use crate::commands::{AppCommand, DocCommand, DocKind, Notification};
use crate::input::Action;
use cad_model::ItemId;

impl ModelBackend {
    pub(crate) fn rebuild_tabs(&mut self) {
        let d = &self.session.doc;
        let mut tabs: Vec<DocTab> = d.studios.iter().map(|s| DocTab { id: s.id.0, name: s.name.clone(), kind: DocKind::PartStudio }).collect();
        tabs.extend(d.assemblies.iter().map(|a| DocTab { id: a.id.0, name: a.name.clone(), kind: DocKind::Assembly }));
        tabs.extend(d.drawings.iter().map(|x| DocTab { id: x.id.0, name: x.name.clone(), kind: DocKind::Drawing }));
        self.tabs = tabs;
    }

    pub(crate) fn active_kind(&self) -> DocKind {
        self.tabs.iter().find(|t| t.id == self.active_tab).map(|t| t.kind).unwrap_or(DocKind::PartStudio)
    }

    fn unique_name(&self, base: &str) -> String {
        (1..).map(|n| format!("{base} {n}")).find(|n| !self.tabs.iter().any(|t| &t.name == n)).unwrap_or_default()
    }

    pub(crate) fn document_cmd(&mut self, c: &DocCommand, ctx: &mut BackendCtx) {
        match c {
            DocCommand::Activate(id) => {
                self.active_tab = *id;
                if self.session.doc.studio(ItemId(*id)).is_some() && self.studio != ItemId(*id) {
                    self.studio = ItemId(*id);
                    self.sync.errors_seen.clear();
                    ctx.events.push(BackendEvent::ZoomFit);
                }
                self.sync.force = true;
            }
            DocCommand::New(kind) => {
                let name = self.unique_name(kind.label());
                let source = self.studio;
                let id = self.session.edit(&format!("New {}", kind.label()), |d| match kind {
                    DocKind::PartStudio => d.add_studio(name),
                    DocKind::Assembly => d.add_assembly(name),
                    DocKind::Drawing => d.add_drawing(name, source),
                });
                self.document_cmd(&DocCommand::Activate(id.0), ctx);
            }
            DocCommand::Rename { id, name } => {
                let (id, name) = (*id, name.clone());
                self.session.edit("Rename tab", |d| {
                    if let Some(s) = d.studios.iter_mut().find(|s| s.id.0 == id) {
                        s.name = name;
                    } else if let Some(a) = d.assemblies.iter_mut().find(|a| a.id.0 == id) {
                        a.name = name;
                    } else if let Some(x) = d.drawings.iter_mut().find(|x| x.id.0 == id) {
                        x.name = name;
                    }
                });
            }
            DocCommand::Close(id) => {
                let Some(tab) = self.tabs.iter().find(|t| t.id == *id).cloned() else { return };
                if tab.kind == DocKind::PartStudio && self.session.doc.studios.len() <= 1 {
                    ctx.notify(Notification::info("A document needs at least one Part Studio"));
                    return;
                }
                ctx.events.push(BackendEvent::Command(AppCommand::Confirm {
                    title: format!("Delete {}?", tab.name),
                    message: format!("The {} \"{}\" will be deleted (undo restores it).", tab.kind.label(), tab.name),
                    then: Box::new(AppCommand::Document(DocCommand::Delete(*id))),
                }));
            }
            DocCommand::Delete(id) => {
                let id = *id;
                self.session.edit("Delete tab", |d| {
                    if d.studios.len() > 1 {
                        d.studios.retain(|s| s.id.0 != id);
                    }
                    d.assemblies.retain(|a| a.id.0 != id);
                    d.drawings.retain(|x| x.id.0 != id);
                });
                self.sync.force = true;
            }
        }
    }

    /// Actions while an assembly / drawing tab is active. `None` = not handled here.
    pub(crate) fn tab_action(&mut self, a: Action, ctx: &mut BackendCtx) -> Option<bool> {
        let kind = self.active_kind();
        if kind == DocKind::PartStudio || matches!(a, Action::Undo | Action::Redo | Action::Save | Action::SaveAs | Action::NewDocument | Action::CloseDocument | Action::Measure | Action::MassProperties | Action::ModelResolution | Action::PrintCheck) {
            return None;
        }
        if let Some(h) = self.editor_action(a, ctx) {
            return Some(h);
        }
        if a.category() == "Features" || a.category() == "Sketch" || a.category() == "Constraints" {
            ctx.notify(Notification::info(format!("{}: switch to a Part Studio tab", a.label())));
            return Some(true);
        }
        None
    }
}
