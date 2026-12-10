//! Feature tree (origin + default planes + history features) and parts list.

use super::ids;
use super::ModelBackend;
use crate::icons::Icon;
use crate::ui::widgets::tree::TreeItem;
use cad_model::regen::RegenState;
use cad_model::{FeatureKind, PartStudio};
use std::collections::HashSet;

pub fn icon_of(k: &FeatureKind) -> Icon {
    match k {
        FeatureKind::Sketch(_) => Icon::Sketch,
        FeatureKind::Plane(_) => Icon::Plane,
        FeatureKind::Axis(_) => Icon::Edge,
        FeatureKind::Extrude(_) => Icon::Extrude,
        FeatureKind::Revolve(_) => Icon::Revolve,
        FeatureKind::Sweep(_) => Icon::Sweep,
        FeatureKind::Loft(_) => Icon::Loft,
        FeatureKind::Fillet(_) => Icon::Fillet,
        FeatureKind::Chamfer(_) => Icon::Chamfer,
        FeatureKind::Shell(_) => Icon::Shell,
        FeatureKind::Boolean(_) => Icon::Boolean,
        FeatureKind::LinearPattern(_) => Icon::LinearPattern,
        FeatureKind::CircularPattern(_) => Icon::CircularPattern,
        FeatureKind::Mirror(_) => Icon::Mirror,
        FeatureKind::Transform(_) => Icon::Cursor,
        FeatureKind::Split(_) => Icon::Split,
        FeatureKind::SplitForPrint(_) => Icon::Split,
        FeatureKind::DeleteBodies(_) => Icon::Delete,
        FeatureKind::Primitive(_) => Icon::Body,
        FeatureKind::Import(_) => Icon::Import,
        FeatureKind::Gear(_) => Icon::Gear,
        FeatureKind::Thread(_) => Icon::Thread,
        FeatureKind::StandardPart(_) => Icon::StandardPart,
        FeatureKind::Fit(_) => Icon::Fit,
        FeatureKind::FaceEdit(_) => Icon::Draft,
        FeatureKind::Hole(_) => Icon::Hole,
    }
}

/// Sketches, planes and axes get a visibility toggle.
fn has_visibility(k: &FeatureKind) -> bool {
    matches!(k, FeatureKind::Sketch(_) | FeatureKind::Plane(_) | FeatureKind::Axis(_))
}

/// Build the feature list. `state` supplies errors / warnings.
pub fn feature_tree(studio: &PartStudio, state: Option<&RegenState>, hidden: &HashSet<u64>) -> Vec<TreeItem> {
    let fixed_plane = |id: u64, label: &str| TreeItem::new(id, label, Icon::Plane).fixed().with_visibility(!hidden.contains(&id));
    let mut items = vec![
        TreeItem::new(ids::TREE_ORIGIN, "Origin", Icon::Origin).fixed(),
        fixed_plane(ids::TREE_TOP, "Top"),
        fixed_plane(ids::TREE_FRONT, "Front"),
        fixed_plane(ids::TREE_RIGHT, "Right"),
    ];
    for f in &studio.features {
        let mut it = TreeItem::new(f.id.0, &f.name, icon_of(&f.kind));
        it.suppressed = f.suppressed;
        it.error = state.and_then(|s| s.errors.get(&f.id)).cloned();
        it.warning = state.and_then(|s| s.warnings.get(&f.id)).cloned();
        if has_visibility(&f.kind) {
            it.visible = Some(!hidden.contains(&f.id.0));
        }
        items.push(it);
    }
    items
}

/// Parts list from the current bodies.
pub fn parts_list(studio: &PartStudio, state: Option<&RegenState>) -> Vec<TreeItem> {
    let Some(state) = state else { return vec![] };
    state
        .bodies
        .iter()
        .map(|b| {
            let p = studio.body_props.iter().find(|p| p.body == b.id);
            let name = p.and_then(|p| p.name.clone()).unwrap_or_else(|| b.name.clone());
            TreeItem::new(ids::part_tree(b.id), &name, Icon::Body).fixed().with_visibility(!p.is_some_and(|p| p.hidden))
        })
        .collect()
}

impl ModelBackend {
    pub(crate) fn rebuild_tree(&mut self) {
        let Some(st) = self.session.doc.studio(self.studio) else {
            self.tree.clear();
            self.parts.clear();
            return;
        };
        let state = self.session.result(self.studio);
        self.tree = feature_tree(st, state, &self.hidden);
        self.parts = parts_list(st, state);
        // while live editing, the bar sits right after the edited feature
        let active = match self.dialog.as_ref().and_then(|d| d.live.as_ref()).or(self.sketch.as_ref().map(|s| &s.live)) {
            Some(l) => l.index + 1,
            None => st.active_len(),
        };
        self.rollback = ids::FIXED_COUNT + active;
    }
}
