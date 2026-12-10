//! A part studio: an ordered feature history producing bodies.

use crate::feature::{Feature, FeatureKind};
use crate::ids::{FeatureId, ItemId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartStudio {
    pub id: ItemId,
    pub name: String,
    pub features: Vec<Feature>,
    /// Rollback bar position: number of features that are active
    /// (`None` = all features active).
    #[serde(default)]
    pub rollback: Option<usize>,
    /// Per-body display overrides (name, color, visibility).
    #[serde(default)]
    pub body_props: Vec<BodyProps>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BodyProps {
    pub body: crate::ids::BodyId,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub color: Option<[f32; 4]>,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub material: Option<String>,
    #[serde(default)]
    pub density: Option<f64>,
}

impl PartStudio {
    pub fn new(id: ItemId, name: impl Into<String>) -> Self {
        PartStudio { id, name: name.into(), features: Vec::new(), rollback: None, body_props: Vec::new() }
    }

    /// Number of features that are active (before the rollback bar).
    pub fn active_len(&self) -> usize {
        self.rollback.unwrap_or(self.features.len()).min(self.features.len())
    }

    pub fn index_of(&self, id: FeatureId) -> Option<usize> {
        self.features.iter().position(|f| f.id == id)
    }
    pub fn feature(&self, id: FeatureId) -> Option<&Feature> {
        self.features.iter().find(|f| f.id == id)
    }
    pub fn feature_mut(&mut self, id: FeatureId) -> Option<&mut Feature> {
        self.features.iter_mut().find(|f| f.id == id)
    }

    /// Insert a feature at the rollback bar (and advance the bar if it is set).
    pub fn insert_at_rollback(&mut self, f: Feature) -> usize {
        let idx = self.active_len();
        self.features.insert(idx, f);
        if let Some(r) = &mut self.rollback {
            *r += 1;
        }
        idx
    }

    /// Generate a unique default name like "Extrude 3".
    pub fn default_name(&self, kind: &FeatureKind) -> String {
        let base = kind.type_name();
        let mut n = 1;
        loop {
            let name = format!("{base} {n}");
            if !self.features.iter().any(|f| f.name == name) {
                return name;
            }
            n += 1;
        }
    }

    /// Features (after `id`) that reference `id` directly or transitively.
    pub fn dependents(&self, id: FeatureId) -> Vec<FeatureId> {
        let mut dep = vec![id];
        for f in &self.features {
            if f.id == id {
                continue;
            }
            let refs = f.kind.referenced_features();
            if refs.iter().any(|r| dep.contains(r)) {
                dep.push(f.id);
            }
        }
        dep.remove(0);
        dep
    }

    /// Move a feature to a new index; refuses moves that would place it before
    /// something it references.
    pub fn move_feature(&mut self, id: FeatureId, new_index: usize) -> Result<(), String> {
        let from = self.index_of(id).ok_or("no such feature")?;
        let f = self.features.remove(from);
        let to = new_index.min(self.features.len());
        let refs = f.kind.referenced_features();
        let before: Vec<FeatureId> = self.features[..to].iter().map(|x| x.id).collect();
        let after_dependents = self.features[..to].iter().any(|x| x.kind.referenced_features().contains(&id));
        let missing = refs.iter().any(|r| self.features.iter().any(|x| x.id == *r) && !before.contains(r));
        if missing || after_dependents {
            self.features.insert(from, f);
            return Err("cannot move a feature before its references or after its dependents".into());
        }
        self.features.insert(to, f);
        Ok(())
    }
}
