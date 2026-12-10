//! Display tessellations cached per solid (keyed by the `Arc<Solid>` pointer,
//! which regeneration keeps for unchanged bodies).

use cad_kernel::{DisplayMesh, Solid};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Default)]
pub struct TessCache {
    /// Arc kept alive so the pointer key cannot be reused by another solid.
    map: HashMap<usize, (Arc<Solid>, Arc<DisplayMesh>)>,
    used: Vec<usize>,
    /// Number of tessellations computed (for tests / diagnostics).
    pub computed: usize,
}

fn key(s: &Arc<Solid>) -> usize {
    Arc::as_ptr(s) as usize
}

impl TessCache {
    /// Display mesh of a solid (tessellated once per distinct solid).
    pub fn get(&mut self, s: &Arc<Solid>) -> Arc<DisplayMesh> {
        let k = key(s);
        self.used.push(k);
        if let Some((_, m)) = self.map.get(&k) {
            return m.clone();
        }
        self.computed += 1;
        let m = Arc::new(cad_kernel::tessellate(s));
        self.map.insert(k, (s.clone(), m.clone()));
        m
    }

    /// Cached mesh without tessellating.
    pub fn peek(&self, s: &Arc<Solid>) -> Option<Arc<DisplayMesh>> {
        self.map.get(&key(s)).map(|(_, m)| m.clone())
    }

    /// Drop entries not requested since the last call.
    pub fn retain_used(&mut self) {
        let used: std::collections::HashSet<usize> = self.used.drain(..).collect();
        self.map.retain(|k, _| used.contains(k));
    }
}
