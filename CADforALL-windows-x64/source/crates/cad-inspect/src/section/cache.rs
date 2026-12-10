//! Per-body cap cache: re-sections a body only when its mesh or the section
//! changed, so dragging one plane does not redo bodies the plane misses.

use super::cap::{body_caps, Cap};
use super::spec::SectionSpec;
use cad_mesh::Mesh;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Default)]
pub struct CapCache {
    /// body key → (mesh key, spec key, caps)
    entries: HashMap<u64, (u64, u64, Arc<Vec<Cap>>)>,
}

impl CapCache {
    /// Caps of one body. `body` identifies the body, `mesh_key` must change
    /// whenever its mesh changes (e.g. the scene revision).
    pub fn get(&mut self, body: u64, mesh_key: u64, mesh: &Mesh, spec: &SectionSpec) -> Arc<Vec<Cap>> {
        let sk = spec.key();
        if let Some((mk, k, caps)) = self.entries.get(&body)
            && *mk == mesh_key
            && *k == sk
        {
            return caps.clone();
        }
        let caps = Arc::new(body_caps(mesh, spec));
        self.entries.insert(body, (mesh_key, sk, caps.clone()));
        caps
    }

    /// Drop entries of bodies not in `keep`.
    pub fn retain(&mut self, keep: &[u64]) {
        self.entries.retain(|k, _| keep.contains(k));
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}
