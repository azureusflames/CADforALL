//! Which regeneration errors/warnings a command caused (or fixed).

use cad_model::{FeatureId, Session};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Errors and warnings of every studio before a command.
pub struct RegenSnapshot {
    errors: BTreeMap<FeatureId, String>,
    warnings: BTreeMap<FeatureId, String>,
}

fn collect(s: &Session) -> (BTreeMap<FeatureId, String>, BTreeMap<FeatureId, String>) {
    let mut e = BTreeMap::new();
    let mut w = BTreeMap::new();
    for st in &s.doc.studios {
        if let Some(r) = s.result(st.id) {
            e.extend(r.errors.iter().map(|(k, v)| (*k, v.clone())));
            w.extend(r.warnings.iter().map(|(k, v)| (*k, v.clone())));
        }
    }
    (e, w)
}

fn name_of(s: &Session, id: FeatureId) -> String {
    s.doc.studios.iter().find_map(|st| st.feature(id)).map(|f| f.name.clone()).unwrap_or_default()
}

impl RegenSnapshot {
    pub fn take(s: &Session) -> Self {
        let (errors, warnings) = collect(s);
        RegenSnapshot { errors, warnings }
    }

    /// JSON describing new / fixed problems, or None when nothing changed.
    pub fn diff(&self, s: &Session) -> Option<Value> {
        let (e, w) = collect(s);
        let new = |now: &BTreeMap<FeatureId, String>, old: &BTreeMap<FeatureId, String>| -> Vec<Value> {
            now.iter()
                .filter(|(k, v)| old.get(k) != Some(v))
                .map(|(k, v)| json!({"feature": k.0, "name": name_of(s, *k), "message": v}))
                .collect()
        };
        let new_errors = new(&e, &self.errors);
        let new_warnings = new(&w, &self.warnings);
        let fixed: Vec<u64> = self.errors.keys().filter(|k| !e.contains_key(k)).map(|k| k.0).collect();
        if new_errors.is_empty() && new_warnings.is_empty() && fixed.is_empty() {
            return None;
        }
        let mut out = json!({});
        if !new_errors.is_empty() {
            out["new_errors"] = json!(new_errors);
            out["hint"] = json!("these features now fail to regenerate; fix them (update_feature) or undo");
        }
        if !new_warnings.is_empty() {
            out["new_warnings"] = json!(new_warnings);
        }
        if !fixed.is_empty() {
            out["fixed_errors"] = json!(fixed);
        }
        Some(out)
    }
}
