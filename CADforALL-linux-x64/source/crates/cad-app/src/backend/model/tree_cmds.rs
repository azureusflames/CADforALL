//! Feature-tree commands → Session operations.

use super::ids;
use super::ModelBackend;
use crate::backend::{BackendCtx, BackendEvent};
use crate::commands::{AppCommand, DropPlace, Notification, TreeCommand};
use cad_model::feature::DeleteBodiesFeature;
use cad_model::studio::BodyProps;
use cad_model::{BodyId, FeatureKind};

/// Final index for `move_feature` when dropping `from` before/after `target`.
pub fn drop_index(from: usize, target: usize, place: DropPlace) -> usize {
    let to = if place == DropPlace::After { target + 1 } else { target };
    if from < to { to - 1 } else { to }
}

impl ModelBackend {
    pub(crate) fn tree_cmd(&mut self, c: &TreeCommand, ctx: &mut BackendCtx) {
        let st = self.studio;
        match c {
            TreeCommand::Edit(id) => {
                if let Some(f) = ids::tree_feature(*id) {
                    self.edit_feature(f, ctx);
                }
            }
            TreeCommand::Rename { id, name } => {
                if let Some(f) = ids::tree_feature(*id) {
                    self.session.rename_feature(st, f, name.clone());
                } else if let Some(b) = ids::tree_part(*id) {
                    let n = name.clone();
                    self.edit_body_props("Rename part", b, move |p| p.name = Some(n));
                }
            }
            TreeCommand::Suppress { id, suppressed } => {
                if let Some(f) = ids::tree_feature(*id) {
                    self.session.set_suppressed(st, f, *suppressed);
                }
            }
            TreeCommand::ToggleVisibility(id) => self.toggle_visibility(*id),
            TreeCommand::Delete(id) => self.delete_item(*id, false, ctx),
            TreeCommand::DeleteForce(id) => self.delete_item(*id, true, ctx),
            TreeCommand::RollTo(n) => {
                let len = self.session.doc.studio(st).map(|s| s.features.len()).unwrap_or(0);
                let idx = n.saturating_sub(ids::FIXED_COUNT);
                self.session.set_rollback(st, (idx < len).then_some(idx));
            }
            TreeCommand::RollToItem(id) => {
                let idx = ids::tree_feature(*id).and_then(|f| self.session.doc.studio(st)?.index_of(f));
                if let Some(i) = idx {
                    self.session.set_rollback(st, Some(i + 1));
                }
            }
            TreeCommand::Reorder { id, target, place } => self.reorder(*id, *target, *place, ctx),
            TreeCommand::Select { .. } | TreeCommand::Hover(_) => {}
        }
    }

    fn toggle_visibility(&mut self, id: u64) {
        if let Some(b) = ids::tree_part(id) {
            // display state: not an undo step
            if let Some(st) = self.session.doc.studio_mut(self.studio) {
                let p = props_mut(&mut st.body_props, b);
                p.hidden = !p.hidden;
            }
        } else if !self.hidden.remove(&id) {
            self.hidden.insert(id);
        }
        self.sync.force = true;
    }

    /// Undoable change of a part's display properties.
    pub(crate) fn edit_body_props(&mut self, label: &str, b: BodyId, f: impl FnOnce(&mut BodyProps)) {
        let st = self.studio;
        self.session.edit(label, |doc| {
            if let Some(s) = doc.studio_mut(st) {
                f(props_mut(&mut s.body_props, b));
            }
        });
    }

    fn delete_item(&mut self, id: u64, force: bool, ctx: &mut BackendCtx) {
        let st = self.studio;
        if let Some(b) = ids::tree_part(id) {
            self.delete_bodies(vec![b]);
            return;
        }
        let Some(f) = ids::tree_feature(id) else { return };
        let Some(studio) = self.session.doc.studio(st) else { return };
        let deps = studio.dependents(f);
        if deps.is_empty() || force {
            self.session.delete_feature(st, f, true);
            return;
        }
        let names: Vec<String> = deps.iter().filter_map(|d| studio.feature(*d)).map(|x| x.name.clone()).collect();
        let me = studio.feature(f).map(|x| x.name.clone()).unwrap_or_default();
        ctx.events.push(BackendEvent::Command(AppCommand::Confirm {
            title: format!("Delete {me}?"),
            message: format!("{} depend(s) on it and will be deleted too:\n{}", names.len(), names.join(", ")),
            then: Box::new(AppCommand::Tree(TreeCommand::DeleteForce(id))),
        }));
    }

    /// Delete parts by adding a "Delete parts" feature (undoable, editable).
    pub(crate) fn delete_bodies(&mut self, bodies: Vec<BodyId>) {
        if !bodies.is_empty() {
            self.session.add_feature(self.studio, FeatureKind::DeleteBodies(DeleteBodiesFeature { bodies }), None);
        }
    }

    fn reorder(&mut self, id: u64, target: u64, place: DropPlace, ctx: &mut BackendCtx) {
        let (Some(f), Some(t)) = (ids::tree_feature(id), ids::tree_feature(target)) else { return };
        let Some(studio) = self.session.doc.studio(self.studio) else { return };
        let (Some(from), Some(to)) = (studio.index_of(f), studio.index_of(t)) else { return };
        let new_index = drop_index(from, to, place);
        if new_index == from {
            return;
        }
        if let Err(e) = self.session.move_feature(self.studio, f, new_index) {
            // move_feature recorded an undo step even though nothing changed
            self.session.undo();
            self.session.history.redo_clear();
            ctx.notify(Notification::warn(format!("Cannot move: {e}")));
        }
    }
}

fn props_mut(v: &mut Vec<BodyProps>, b: BodyId) -> &mut BodyProps {
    if let Some(i) = v.iter().position(|p| p.body == b) {
        return &mut v[i];
    }
    v.push(BodyProps { body: b, name: None, color: None, hidden: false, material: None, density: None });
    v.last_mut().unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drop_indices() {
        // move item 0 after item 2 → index 2
        assert_eq!(drop_index(0, 2, DropPlace::After), 2);
        // move item 3 before item 1 → index 1
        assert_eq!(drop_index(3, 1, DropPlace::Before), 1);
        // move item 1 before item 2 → stays
        assert_eq!(drop_index(1, 2, DropPlace::Before), 1);
    }
}
