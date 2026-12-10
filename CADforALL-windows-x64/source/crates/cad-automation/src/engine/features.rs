//! Feature-history commands (list/get/add/update/delete/rename/suppress/
//! rollback/move) and undo/redo.

use super::patch::merge_patch;
use super::Ctx;
use crate::protocol::command::*;
use crate::protocol::{CmdError, CmdResult};
use cad_model::FeatureKind;
use serde_json::{json, Value};

const KINDS: [&str; 24] = [
    "Sketch", "Plane", "Axis", "Extrude", "Revolve", "Sweep", "Loft", "Fillet", "Chamfer", "Shell", "Boolean", "LinearPattern",
    "CircularPattern", "Mirror", "Transform", "Split", "DeleteBodies", "Primitive", "Import", "Gear", "Thread", "StandardPart", "Fit",
    "FaceEdit",
];

/// Accept `{"extrude": ...}` / `{"linear_pattern": ...}` as well as `{"Extrude": ...}`.
fn normalize_kind_key(v: &mut Value) {
    let Some(o) = v.as_object_mut() else { return };
    if o.len() != 1 {
        return;
    }
    let key = o.keys().next().cloned().unwrap_or_default();
    let flat: String = key.chars().filter(|c| *c != '_').collect::<String>().to_ascii_lowercase();
    if let Some(k) = KINDS.iter().find(|k| k.to_ascii_lowercase() == flat)
        && *k != key
    {
        let val = o.remove(&key).unwrap_or(Value::Null);
        o.insert(k.to_string(), val);
    }
}

impl Ctx<'_> {
    /// Parse a raw FeatureKind JSON (after placeholder expansion).
    pub fn parse_kind(&self, mut v: Value) -> CmdResult<FeatureKind> {
        normalize_kind_key(&mut v);
        self.expand_placeholders(&mut v)?;
        serde_json::from_value(v).map_err(|e| {
            CmdError::bad(format!("invalid feature definition: {e}"))
                .with_hint(format!("a definition is {{\"<Type>\": {{...}}}} with Type one of {}; get_feature on an existing feature shows the exact format", KINDS.join(", ")))
        })
    }

    pub fn list_features(&mut self) -> CmdResult<Value> {
        let st = self.studio()?;
        let list: Vec<Value> = st.features.iter().map(|f| self.feature_summary(f)).collect();
        Ok(json!({"features": list, "rollback_index": st.rollback, "active": st.active_len()}))
    }

    pub fn get_feature(&mut self, a: FeatureArg) -> CmdResult<Value> {
        let id = self.feature_id(&a.feature)?;
        let f = self.feature(id)?;
        let mut v = self.feature_summary(f);
        v["definition"] = serde_json::to_value(&f.kind).map_err(|e| CmdError::invalid(e.to_string()))?;
        v["references"] = json!(f.kind.referenced_features().iter().map(|r| r.0).collect::<Vec<_>>());
        Ok(v)
    }

    pub fn add_feature_cmd(&mut self, a: AddFeature) -> CmdResult<Value> {
        let kind = self.parse_kind(a.definition)?;
        let id = self.add_checked(kind, a.name, a.keep_on_error)?;
        let f = self.feature(id)?;
        Ok(self.feature_summary(f))
    }

    pub fn update_feature_cmd(&mut self, a: UpdateFeature) -> CmdResult<Value> {
        let id = self.feature_id(&a.feature)?;
        if a.definition.is_none() && a.patch.is_none() {
            return Err(CmdError::bad("pass \"definition\" (full) or \"patch\" (merge patch)"));
        }
        let mut def = match a.definition {
            Some(d) => d,
            None => serde_json::to_value(&self.feature(id)?.kind).map_err(|e| CmdError::invalid(e.to_string()))?,
        };
        if let Some(p) = a.patch {
            merge_patch(&mut def, &p);
        }
        let kind = self.parse_kind(def)?;
        let had_error = self.state().errors.contains_key(&id);
        let studio = self.studio_id()?;
        self.session.update_feature(studio, id, kind);
        if !had_error {
            self.check_feature(id, a.keep_on_error, "updated")?;
        }
        Ok(self.feature_summary(self.feature(id)?))
    }

    pub fn delete_feature(&mut self, a: DeleteFeature) -> CmdResult<Value> {
        let id = self.feature_id(&a.feature)?;
        let studio = self.studio_id()?;
        let deps = self.studio()?.dependents(id);
        if !deps.is_empty() && !a.with_dependents {
            let names: Vec<String> = deps.iter().filter_map(|d| self.feature(*d).ok()).map(|f| f.name.clone()).collect();
            return Err(CmdError::invalid(format!("other features depend on it: {}", names.join(", ")))
                .with_hint("pass \"with_dependents\": true to delete them too, or delete/redefine them first"));
        }
        self.session.delete_feature(studio, id, a.with_dependents);
        let mut deleted = vec![id.0];
        if a.with_dependents {
            deleted.extend(deps.iter().map(|d| d.0));
        }
        Ok(json!({"deleted": deleted}))
    }

    pub fn rename_feature(&mut self, a: RenameFeature) -> CmdResult<Value> {
        let id = self.feature_id(&a.feature)?;
        if a.name.trim().is_empty() {
            return Err(CmdError::invalid("name must not be empty"));
        }
        let studio = self.studio_id()?;
        self.session.rename_feature(studio, id, a.name.trim().to_string());
        Ok(self.feature_summary(self.feature(id)?))
    }

    pub fn suppress(&mut self, a: Suppress) -> CmdResult<Value> {
        let id = self.feature_id(&a.feature)?;
        let studio = self.studio_id()?;
        self.session.set_suppressed(studio, id, a.suppressed);
        Ok(self.feature_summary(self.feature(id)?))
    }

    pub fn set_rollback(&mut self, a: SetRollback) -> CmdResult<Value> {
        let studio = self.studio_id()?;
        let n = self.studio()?.features.len();
        let index = match (&a.after, a.index) {
            (Some(f), _) => {
                let id = self.feature_id(f)?;
                Some(self.studio()?.index_of(id).unwrap_or(0) + 1)
            }
            (None, Some(i)) if i > n => return Err(CmdError::invalid(format!("index {i} is past the end ({n} features)"))),
            (None, i) => i,
        };
        self.session.set_rollback(studio, index);
        let st = self.studio()?;
        Ok(json!({"rollback_index": st.rollback, "active": st.active_len(), "total": st.features.len()}))
    }

    pub fn move_feature(&mut self, a: MoveFeature) -> CmdResult<Value> {
        let id = self.feature_id(&a.feature)?;
        let studio = self.studio_id()?;
        let before = self.session.doc.clone();
        if let Err(e) = self.session.move_feature(studio, id, a.index) {
            // The failed edit still recorded an undo step; drop it.
            if self.session.doc.studio(studio) == before.studio(studio) {
                self.session.undo();
                self.session.history.redo_clear();
            }
            return Err(CmdError::invalid(e).with_hint("a feature must stay after the features it references"));
        }
        self.list_features()
    }

    pub fn undo(&mut self) -> CmdResult<Value> {
        let label = self.session.history.undo_label().map(str::to_string);
        if !self.session.undo() {
            return Err(CmdError::invalid("nothing to undo"));
        }
        Ok(json!({"undone": label, "can_undo": self.session.history.can_undo(), "can_redo": true}))
    }

    pub fn redo(&mut self) -> CmdResult<Value> {
        let label = self.session.history.redo_label().map(str::to_string);
        if !self.session.redo() {
            return Err(CmdError::invalid("nothing to redo"));
        }
        Ok(json!({"redone": label, "can_undo": true, "can_redo": self.session.history.can_redo()}))
    }
}
