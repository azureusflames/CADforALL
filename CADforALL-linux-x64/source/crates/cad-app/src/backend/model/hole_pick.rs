//! Hole dialog: clicking a planar face in the viewport adds a hole point at
//! the clicked location (the face becomes the dialog's placement face).
//!
//! The viewport click is consumed (so it does not toggle selection) and
//! remembered; a `FieldChanged` command then runs the normal dialog update,
//! which calls [`ModelBackend::apply_hole_click`] first.

use super::dialogs::hole_refresh::push_point;
use super::refmap::RefMap;
use super::{ids, ModelBackend};
use crate::backend::{BackendCtx, BackendEvent, ViewportPointer};
use crate::commands::{AppCommand, DialogCommand};
use crate::scene::SceneRef;
use crate::ui::widgets::dialog::{FeatureDialog, FieldKind};
use cad_model::regen::features::hole::face_point_coords;
use cad_model::Selection;

impl ModelBackend {
    /// Take a face click while the Hole dialog is open.
    pub(crate) fn hole_viewport(&mut self, p: &ViewportPointer, ctx: &mut BackendCtx) -> bool {
        if !p.clicked || !ctx.dialog.is_some_and(|d| d.kind == "hole") {
            return false;
        }
        let Some(pick) = p.hovered else { return false };
        let SceneRef::Face { body, .. } = pick.target else { return false };
        if ids::region_sketch(body).is_some() {
            return false;
        }
        let Some(ds) = self.dialog.as_mut() else { return false };
        ds.hole_click = Some((pick.target, pick.point));
        ctx.events.push(BackendEvent::Command(AppCommand::Dialog(DialogCommand::FieldChanged { key: "face_points".into() })));
        true
    }

    /// Apply a pending face click: select the face and append the point
    /// (in the face's hole frame). Clicking another face starts a new list.
    pub(crate) fn apply_hole_click(&mut self, d: &mut FeatureDialog) {
        if d.kind != "hole" {
            return;
        }
        let Some(ds) = self.dialog.as_mut() else { return };
        let Some((target, point)) = ds.hole_click.take() else { return };
        let base = match &ds.live {
            Some(l) => &l.base,
            None => return,
        };
        let map = RefMap::new(base, &self.cache);
        let Some(Selection::Face(face)) = map.to_model(&target) else { return };
        let Ok(xy) = face_point_coords(base, &face, point) else { return };
        if let Some(FieldKind::Selection { items, .. }) = d.field_mut("face").map(|f| &mut f.kind) {
            if items.first() != Some(&target) {
                items.clear();
                items.push(target);
                if let Some(FieldKind::Text(t)) = d.field_mut("face_points").map(|f| &mut f.kind) {
                    t.clear();
                }
            }
        }
        push_point(d, xy.x, xy.y);
    }
}
