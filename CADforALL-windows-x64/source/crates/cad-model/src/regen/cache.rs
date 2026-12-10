//! Incremental regeneration cache: stores the state after each feature,
//! keyed by a hash of (variables, all features up to and including it).

use super::eval::Evaluator;
use super::features::execute;
use super::state::RegenState;
use crate::document::Document;
use crate::studio::PartStudio;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Default)]
pub struct RegenCache {
    /// (chain hash, state after feature i)
    steps: Vec<(u64, RegenState)>,
}

fn hash_str(h: &mut DefaultHasher, s: &str) {
    s.hash(h);
}

impl RegenCache {
    pub fn clear(&mut self) {
        self.steps.clear();
    }

    /// Regenerate at the document's model resolution.
    pub fn regenerate(&mut self, doc: &Document, studio: &PartStudio) -> RegenState {
        self.regenerate_with(doc, studio, doc.resolution.to_kernel(), None).unwrap_or_default()
    }

    /// Regenerate at `res`; returns None if `cancel` was set (checked
    /// between features; the cache is left unchanged then).
    pub fn regenerate_with(
        &mut self,
        doc: &Document,
        studio: &PartStudio,
        res: cad_kernel::Resolution,
        cancel: Option<&AtomicBool>,
    ) -> Option<RegenState> {
        cad_kernel::with_resolution(res, || self.replay(doc, studio, res, cancel))
    }

    fn replay(&mut self, doc: &Document, studio: &PartStudio, res: cad_kernel::Resolution, cancel: Option<&AtomicBool>) -> Option<RegenState> {
        let eval = Evaluator::new(doc);
        let mut h = DefaultHasher::new();
        hash_str(&mut h, &serde_json::to_string(&doc.variables).unwrap_or_default());
        hash_str(&mut h, &serde_json::to_string(&doc.units).unwrap_or_default());
        hash_str(&mut h, &serde_json::to_string(&res).unwrap_or_default());
        let active = studio.active_len();
        let mut state = RegenState::default();
        let mut reuse = true;
        let mut new_steps = Vec::with_capacity(active);
        for (i, f) in studio.features[..active].iter().enumerate() {
            // image underlays hash by content key, not by their base64 bytes (ADR-031)
            hash_str(&mut h, &cad_sketch::underlay::with_compact_blobs(|| serde_json::to_string(f).unwrap_or_default()));
            let key = h.finish();
            if reuse {
                if let Some((k, s)) = self.steps.get(i)
                    && *k == key
                {
                    state = s.clone();
                    new_steps.push((key, s.clone()));
                    continue;
                }
                reuse = false;
            }
            if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
                return None;
            }
            if !f.suppressed {
                execute(&eval, &mut state, f);
            }
            new_steps.push((key, state.clone()));
        }
        self.steps = new_steps;
        Some(state)
    }
}
