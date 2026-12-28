//! `Session`: an open document with undo history and regeneration caches.
//! All GUI edits go through here so that every change is undoable.

use crate::document::Document;
use crate::feature::{Feature, FeatureKind};
use crate::history::History;
use crate::ids::{FeatureId, ItemId};
use crate::regen::{RegenCache, RegenState};
use std::collections::HashMap;
use std::path::PathBuf;

pub struct Session {
    pub doc: Document,
    pub history: History,
    pub path: Option<PathBuf>,
    caches: HashMap<ItemId, RegenCache>,
    results: HashMap<ItemId, RegenState>,
    /// Bumped whenever results change (lets the UI know to re-tessellate).
    pub generation: u64,
}

impl Default for Session {
    fn default() -> Self {
        Self::new(Document::default())
    }
}

impl Session {
    pub fn new(doc: Document) -> Self {
        let mut s = Session { doc, history: History::default(), path: None, caches: HashMap::new(), results: HashMap::new(), generation: 0 };
        s.regenerate_all();
        s
    }

    pub fn open(path: PathBuf) -> Result<Self, crate::file::FileError> {
        let doc = crate::file::load(&path)?;
        let mut s = Session::new(doc);
        s.path = Some(path);
        Ok(s)
    }

    pub fn save(&mut self, path: Option<PathBuf>) -> Result<(), crate::file::FileError> {
        if let Some(p) = path {
            self.path = Some(p);
        }
        let p = self.path.clone().ok_or_else(|| std::io::Error::other("no file path"))?;
        crate::file::save(&self.doc, &p)?;
        self.history.mark_saved();
        Ok(())
    }

    pub fn is_dirty(&self) -> bool {
        self.history.dirty > 0
    }

    /// Regenerate every part studio.
    pub fn regenerate_all(&mut self) {
        let ids: Vec<ItemId> = self.doc.studios.iter().map(|s| s.id).collect();
        for id in ids {
            self.regenerate(id);
        }
        self.results.retain(|k, _| self.doc.studios.iter().any(|s| s.id == *k));
    }

    /// Regenerate one part studio (incrementally).
    pub fn regenerate(&mut self, studio: ItemId) {
        let Some(st) = self.doc.studio(studio) else { return };
        let cache = self.caches.entry(studio).or_default();
        let state = cache.regenerate(&self.doc, st);
        self.results.insert(studio, state);
        self.generation += 1;
    }

    pub fn result(&self, studio: ItemId) -> Option<&RegenState> {
        self.results.get(&studio)
    }

    /// Apply an undoable change to the document, then regenerate.
    pub fn edit<R>(&mut self, label: &str, f: impl FnOnce(&mut Document) -> R) -> R {
        self.history.record(&self.doc, label);
        let r = f(&mut self.doc);
        self.regenerate_all();
        r
    }

    pub fn undo(&mut self) -> bool {
        if let Some(d) = self.history.undo(&self.doc) {
            self.doc = d;
            self.regenerate_all();
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(d) = self.history.redo(&self.doc) {
            self.doc = d;
            self.regenerate_all();
            true
        } else {
            false
        }
    }

    // ---- convenience feature operations -------------------------------

    /// Add a feature at the rollback bar of `studio`. Returns its id.
    pub fn add_feature(&mut self, studio: ItemId, kind: FeatureKind, name: Option<String>) -> Option<FeatureId> {
        self.doc.studio(studio)?;
        let label = format!("Add {}", kind.type_name());
        self.edit(&label, |doc| {
            let id = doc.alloc_feature_id();
            let st = doc.studio_mut(studio).unwrap();
            let name = name.unwrap_or_else(|| st.default_name(&kind));
            st.insert_at_rollback(Feature { id, name, suppressed: false, kind });
            Some(id)
        })
    }

    /// Replace a feature's definition.
    pub fn update_feature(&mut self, studio: ItemId, id: FeatureId, kind: FeatureKind) -> bool {
        if self.doc.studio(studio).and_then(|s| s.feature(id)).is_none() {
            return false;
        }
        let label = format!("Edit {}", kind.type_name());
        self.edit(&label, |doc| {
            if let Some(f) = doc.studio_mut(studio).and_then(|s| s.feature_mut(id)) {
                f.kind = kind;
                true
            } else {
                false
            }
        })
    }

    /// Update a feature without creating an undo step (e.g. live sketch dragging);
    /// call [`Session::commit_live_edit`] afterwards to make it one undo step.
    pub fn update_feature_live(&mut self, studio: ItemId, id: FeatureId, kind: FeatureKind) {
        if let Some(f) = self.doc.studio_mut(studio).and_then(|s| s.feature_mut(id)) {
            f.kind = kind;
        }
        self.regenerate(studio);
    }

    pub fn rename_feature(&mut self, studio: ItemId, id: FeatureId, name: String) {
        if self.doc.studio(studio).and_then(|s| s.feature(id)).is_none() {
            return;
        }
        self.edit("Rename feature", |doc| {
            if let Some(f) = doc.studio_mut(studio).and_then(|s| s.feature_mut(id)) {
                f.name = name;
            }
        });
    }

    pub fn set_suppressed(&mut self, studio: ItemId, id: FeatureId, suppressed: bool) {
        if self.doc.studio(studio).and_then(|s| s.feature(id)).is_none() {
            return;
        }
        self.edit(if suppressed { "Suppress feature" } else { "Unsuppress feature" }, |doc| {
            if let Some(f) = doc.studio_mut(studio).and_then(|s| s.feature_mut(id)) {
                f.suppressed = suppressed;
            }
        });
    }

    /// Delete a feature (and, if `with_dependents`, everything that depends on it).
    pub fn delete_feature(&mut self, studio: ItemId, id: FeatureId, with_dependents: bool) {
        if self.doc.studio(studio).and_then(|s| s.feature(id)).is_none() {
            return;
        }
        self.edit("Delete feature", |doc| {
            let Some(st) = doc.studio_mut(studio) else { return };
            let mut kill = vec![id];
            if with_dependents {
                kill.extend(st.dependents(id));
            }
            let active = st.active_len();
            let removed_before_bar = st.features[..active].iter().filter(|f| kill.contains(&f.id)).count();
            st.features.retain(|f| !kill.contains(&f.id));
            if let Some(r) = &mut st.rollback {
                *r = r.saturating_sub(removed_before_bar);
            }
        });
    }

    /// Move the rollback bar (`None` = end).
    pub fn set_rollback(&mut self, studio: ItemId, index: Option<usize>) {
        if self.doc.studio(studio).is_none() {
            return;
        }
        self.edit("Move rollback bar", |doc| {
            if let Some(st) = doc.studio_mut(studio) {
                st.rollback = index.filter(|i| *i < st.features.len());
            }
        });
    }

    pub fn move_feature(&mut self, studio: ItemId, id: FeatureId, new_index: usize) -> Result<(), String> {
        let mut probe = self.doc.studio(studio).ok_or_else(|| "no studio".to_string())?.clone();
        probe.move_feature(id, new_index)?;
        self.edit("Reorder feature", |doc| {
            *doc.studio_mut(studio).expect("checked") = probe;
            Ok(())
        })
    }

    /// Change the document's model resolution (one undo step; every part
    /// studio regenerates — face tags do not depend on the resolution).
    pub fn set_resolution(&mut self, res: crate::resolution::ModelResolution) {
        if self.doc.resolution != res {
            self.edit("Set model resolution", |doc| doc.resolution = res);
        }
    }

    /// Set or create a variable.
    pub fn set_variable(&mut self, name: &str, expr: &str) -> Result<(), String> {
        let units = cad_expr::DocUnits::new(self.doc.units.length, self.doc.units.angle);
        let mut next = self.doc.variables.clone();
        crate::regen::Evaluator::set_variable_with_units(&mut next, name, expr, units)?;
        self.edit("Set variable", |doc| doc.variables = next);
        Ok(())
    }
}
