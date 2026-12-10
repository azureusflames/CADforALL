//! Live (preview) editing of one feature without creating undo steps.
//!
//! On begin, the document is snapshotted and the history rolled to the
//! feature (`base` = state just before it, sharing solids with the session
//! cache). Updates change the feature in place and regenerate. `commit`
//! restores the snapshot and applies the final definition through the
//! undoable `Session` API (exactly one undo step); `cancel` restores the snapshot.

use cad_model::feature::{DeleteBodiesFeature, Feature};
use cad_model::regen::RegenState;
use cad_model::{Document, FeatureId, FeatureKind, ItemId, Session};

pub struct LiveEdit {
    pub studio: ItemId,
    pub feature: FeatureId,
    pub index: usize,
    pub is_new: bool,
    /// State before the feature (what the viewport shows and picks resolve against).
    pub base: RegenState,
    snapshot: Document,
    /// Suppression of the edited feature before editing.
    orig_suppressed: bool,
}

/// Placeholder definition for a new feature whose dialog is still incomplete.
pub fn placeholder_kind() -> FeatureKind {
    FeatureKind::DeleteBodies(DeleteBodiesFeature { bodies: vec![] })
}

impl LiveEdit {
    /// Insert a new (suppressed) feature at the rollback bar and roll to it.
    pub fn begin_new(s: &mut Session, studio: ItemId, kind: FeatureKind) -> Option<LiveEdit> {
        let snapshot = s.doc.clone();
        let id = s.doc.alloc_feature_id();
        let st = s.doc.studio_mut(studio)?;
        let index = st.active_len();
        let name = st.default_name(&kind);
        st.features.insert(index, Feature { id, name, suppressed: true, kind });
        Some(Self::roll(s, studio, id, index, true, false, snapshot))
    }

    /// Roll the history to an existing feature for editing.
    pub fn begin_edit(s: &mut Session, studio: ItemId, id: FeatureId) -> Option<LiveEdit> {
        let snapshot = s.doc.clone();
        let st = s.doc.studio(studio)?;
        let index = st.index_of(id)?;
        let orig = st.features[index].suppressed;
        Some(Self::roll(s, studio, id, index, false, orig, snapshot))
    }

    fn roll(s: &mut Session, studio: ItemId, feature: FeatureId, index: usize, is_new: bool, orig_suppressed: bool, snapshot: Document) -> LiveEdit {
        set_rollback(s, studio, index);
        s.regenerate(studio);
        let base = s.result(studio).cloned().unwrap_or_default();
        set_rollback(s, studio, index + 1);
        s.regenerate(studio);
        LiveEdit { studio, feature, index, is_new, base, snapshot, orig_suppressed }
    }

    /// Show `kind` as the preview (None = no preview: the feature is suppressed).
    pub fn update(&self, s: &mut Session, kind: Option<FeatureKind>) {
        if let Some(st) = s.doc.studio_mut(self.studio) {
            let new_name = match (&kind, self.is_new) {
                (Some(k), true) if st.feature(self.feature).is_some_and(|f| f.kind.type_name() != k.type_name()) => {
                    if let Some(f) = st.feature_mut(self.feature) {
                        f.name.clear();
                    }
                    Some(st.default_name(k))
                }
                _ => None,
            };
            if let Some(f) = st.feature_mut(self.feature) {
                if let Some(n) = new_name {
                    f.name = n;
                }
                match kind {
                    Some(k) => {
                        f.kind = k;
                        f.suppressed = !self.is_new && self.orig_suppressed;
                    }
                    None => f.suppressed = true,
                }
            }
        }
        s.regenerate(self.studio);
    }

    /// Current (live) definition of the feature.
    pub fn current<'a>(&self, s: &'a Session) -> Option<&'a Feature> {
        s.doc.studio(self.studio)?.feature(self.feature)
    }

    /// Preview error of the feature, if regeneration failed.
    pub fn error(&self, s: &Session) -> Option<String> {
        s.result(self.studio)?.errors.get(&self.feature).cloned()
    }

    /// Restore the document and apply `kind` as one undo step.
    pub fn commit(self, s: &mut Session, kind: FeatureKind) -> Option<FeatureId> {
        s.doc = self.snapshot;
        if self.is_new {
            s.add_feature(self.studio, kind, None)
        } else {
            s.update_feature(self.studio, self.feature, kind).then_some(self.feature)
        }
    }

    /// Restore the document as it was before editing.
    pub fn cancel(self, s: &mut Session) {
        s.doc = self.snapshot;
        s.regenerate(self.studio);
    }
}

fn set_rollback(s: &mut Session, studio: ItemId, active: usize) {
    if let Some(st) = s.doc.studio_mut(studio) {
        st.rollback = Some(active.min(st.features.len()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_model::feature::{PrimitiveFeature, PrimitiveShape};
    use cad_model::{Expr, PlaneRef};

    fn cube(size: &str) -> FeatureKind {
        let e = || Expr::new(size);
        FeatureKind::Primitive(PrimitiveFeature { shape: PrimitiveShape::Box { x: e(), y: e(), z: e() }, plane: PlaneRef::Top, op: Default::default() })
    }

    #[test]
    fn preview_makes_no_undo_steps_and_commit_makes_one() {
        let mut s = Session::default();
        let st = s.doc.studios[0].id;
        let live = LiveEdit::begin_new(&mut s, st, placeholder_kind()).unwrap();
        assert!(live.base.bodies.is_empty());
        live.update(&mut s, Some(cube("10 mm")));
        assert_eq!(s.result(st).unwrap().bodies.len(), 1);
        live.update(&mut s, Some(cube("20 mm")));
        assert!(!s.history.can_undo());
        let id = live.commit(&mut s, cube("20 mm")).unwrap();
        assert!(s.history.can_undo());
        assert_eq!(s.result(st).unwrap().bodies.len(), 1);
        assert_eq!(s.doc.studios[0].rollback, None);
        // edit → cancel restores the original
        let live = LiveEdit::begin_edit(&mut s, st, id).unwrap();
        assert!(live.base.bodies.is_empty());
        live.update(&mut s, Some(cube("5 mm")));
        live.cancel(&mut s);
        assert_eq!(s.doc.studios[0].features[0].kind, cube("20 mm"));
        s.undo();
        assert!(s.doc.studios[0].features.is_empty());
    }

    #[test]
    fn base_shares_solids_with_preview() {
        let mut s = Session::default();
        let st = s.doc.studios[0].id;
        s.add_feature(st, cube("10 mm"), None);
        let live = LiveEdit::begin_new(&mut s, st, placeholder_kind()).unwrap();
        live.update(&mut s, Some(cube("3 mm")));
        let res = s.result(st).unwrap();
        assert_eq!(res.bodies.len(), 2);
        assert!(std::sync::Arc::ptr_eq(&res.bodies[0].solid, &live.base.bodies[0].solid));
        live.cancel(&mut s);
    }
}
