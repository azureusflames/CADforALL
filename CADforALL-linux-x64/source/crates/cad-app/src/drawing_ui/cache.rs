//! View geometry cache. Each view's geometry is keyed by a hash of its
//! definition (kind chain, display flags, projection) and of the source
//! bodies; stale views are recomputed on a background thread so the UI stays
//! responsive while hidden-line removal runs.

use super::features::ViewFeatures;
use cad_drawing::{Drawing, SourceBody, ViewGeometry, ViewId};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::mpsc::{channel, Receiver};

/// Fast hash of the source bodies (positions, triangles, transforms, edges).
pub fn hash_sources(sources: &[SourceBody]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ sources.len() as u64;
    let mut mix = |v: u64| {
        h = (h ^ v).wrapping_mul(0x0100_0000_01b3).rotate_left(5);
    };
    for b in sources {
        mix(b.mesh.positions.len() as u64);
        for p in &b.mesh.positions {
            mix(p.x.to_bits());
            mix(p.y.to_bits());
            mix(p.z.to_bits());
        }
        for t in &b.mesh.triangles {
            mix(((t[0] as u64) << 40) ^ ((t[1] as u64) << 20) ^ t[2] as u64);
        }
        for v in b.transform.to_cols_array() {
            mix(v.to_bits());
        }
        if let Some(e) = &b.edges {
            mix(e.len() as u64);
            for p in e.iter().flat_map(|e| e.points.iter()) {
                mix(p.x.to_bits() ^ p.y.to_bits().rotate_left(21) ^ p.z.to_bits().rotate_left(42));
            }
        }
    }
    h
}

/// Hash of everything a view's geometry depends on (except the sources).
pub fn view_key(d: &Drawing, id: ViewId) -> Option<u64> {
    let mut h = DefaultHasher::new();
    let mut cur = Some(id);
    let mut depth = 0;
    while let Some(vid) = cur {
        let v = d.view(vid).ok()?;
        // Debug output of floats is exact (shortest round-trip), so this is a faithful key.
        format!("{:?}", v.kind).hash(&mut h);
        (v.show_hidden, v.show_tangent).hash(&mut h);
        cur = v.kind.parent();
        depth += 1;
        if depth > d.views.len() + 1 {
            return None;
        }
    }
    format!("{:?}", d.projection).hash(&mut h);
    Some(h.finish())
}

#[derive(Clone, Debug)]
pub struct CachedView {
    pub key: u64,
    pub geometry: ViewGeometry,
    pub features: ViewFeatures,
}

type JobResult = Vec<(ViewId, u64, Result<ViewGeometry, String>)>;

#[derive(Default)]
pub struct GeometryCache {
    pub sources_hash: u64,
    pub views: HashMap<ViewId, CachedView>,
    /// Failed views with the key they failed for (not retried until it changes).
    pub errors: HashMap<ViewId, (u64, String)>,
    job: Option<Receiver<JobResult>>,
}

impl GeometryCache {
    fn full_key(&self, d: &Drawing, id: ViewId) -> Option<u64> {
        view_key(d, id).map(|k| k ^ self.sources_hash.rotate_left(17))
    }

    /// Views whose cached geometry is missing or out of date.
    pub fn stale(&self, d: &Drawing) -> Vec<(ViewId, u64)> {
        d.views
            .iter()
            .filter_map(|v| {
                let k = self.full_key(d, v.id)?;
                let cached = self.views.get(&v.id).map(|c| c.key) == Some(k);
                let failed = self.errors.get(&v.id).map(|e| e.0) == Some(k);
                (!cached && !failed).then_some((v.id, k))
            })
            .collect()
    }

    pub fn is_busy(&self) -> bool {
        self.job.is_some()
    }

    fn store(&mut self, results: JobResult) {
        for (id, key, r) in results {
            match r {
                Ok(g) => {
                    let features = ViewFeatures::extract(&g);
                    self.views.insert(id, CachedView { key, geometry: g, features });
                    self.errors.remove(&id);
                }
                Err(e) => {
                    self.views.remove(&id);
                    self.errors.insert(id, (key, e));
                }
            }
        }
    }

    fn compute(d: &Drawing, sources: &[SourceBody], todo: &[(ViewId, u64)]) -> JobResult {
        todo.iter().map(|(id, k)| (*id, *k, d.compute_view(*id, sources).map_err(|e| e.to_string()))).collect()
    }

    /// Synchronous update (tests, small drawings).
    pub fn update_now(&mut self, d: &Drawing, sources: &[SourceBody]) {
        self.sources_hash = hash_sources(sources);
        let todo = self.stale(d);
        let r = Self::compute(d, sources, &todo);
        self.store(r);
        self.prune(d);
    }

    /// Poll a finished job and start a new one for stale views. Returns true
    /// while work is pending.
    pub fn update_async(&mut self, d: &Drawing, sources: &[SourceBody], ctx: &egui::Context) -> bool {
        if let Some(rx) = &self.job {
            match rx.try_recv() {
                Ok(r) => {
                    self.job = None;
                    self.store(r);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return true,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.job = None,
            }
        }
        self.sources_hash = hash_sources(sources);
        self.prune(d);
        let todo = self.stale(d);
        if todo.is_empty() {
            return false;
        }
        let (tx, rx) = channel();
        let (dc, sc, ctx) = (d.clone(), sources.to_vec(), ctx.clone());
        std::thread::spawn(move || {
            let r = Self::compute(&dc, &sc, &todo);
            let _ = tx.send(r);
            ctx.request_repaint();
        });
        self.job = Some(rx);
        true
    }

    /// Drop entries of deleted views.
    pub fn prune(&mut self, d: &Drawing) {
        self.views.retain(|id, _| d.view(*id).is_ok());
        self.errors.retain(|id, _| d.view(*id).is_ok());
    }

    pub fn geometry(&self, id: ViewId) -> Option<&ViewGeometry> {
        self.views.get(&id).map(|c| &c.geometry)
    }

    pub fn features(&self, id: ViewId) -> Option<&ViewFeatures> {
        self.views.get(&id).map(|c| &c.features)
    }

    pub fn geometries(&self) -> HashMap<ViewId, ViewGeometry> {
        self.views.iter().map(|(k, v)| (*k, v.geometry.clone())).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing_ui::test_util::box_body;
    use cad_core::DVec2;
    use cad_drawing::{Sheet, ViewOrientation};

    #[test]
    fn recompute_only_when_needed() {
        let mut d = Drawing::new(Sheet::default());
        let v = d.add_base_view(ViewOrientation::Front, DVec2::new(100.0, 100.0), 1.0);
        let mut src = vec![box_body(10.0, 20.0, 30.0)];
        let mut c = GeometryCache::default();
        assert_eq!(c.stale(&d).len(), 1);
        c.update_now(&d, &src);
        assert!(c.stale(&d).is_empty());
        let (lo, hi) = c.geometry(v).unwrap().bounds().unwrap();
        assert!(((hi - lo) - DVec2::new(10.0, 30.0)).length() < 1e-6);
        // Moving a view does not invalidate; toggling hidden lines does.
        d.view_mut(v).unwrap().position = DVec2::new(50.0, 50.0);
        assert!(c.stale(&d).is_empty());
        d.view_mut(v).unwrap().show_hidden = true;
        assert_eq!(c.stale(&d).len(), 1);
        c.update_now(&d, &src);
        // Changing the part invalidates.
        src[0] = box_body(10.0, 20.0, 40.0);
        c.sources_hash = hash_sources(&src);
        assert_eq!(c.stale(&d).len(), 1);
        d.views.clear();
        c.prune(&d);
        assert!(c.views.is_empty());
    }
}
