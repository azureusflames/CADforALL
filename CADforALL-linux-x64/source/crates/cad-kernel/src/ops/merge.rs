//! Merge adjacent faces that lie on the same analytic surface.

use crate::solid::FaceDef;
use cad_mesh::Mesh;
use std::collections::HashMap;

/// Re-label triangles so that edge-adjacent faces with identical analytic
/// surfaces and agreeing orientation share one face id (the smallest tag).
pub(crate) fn merge_coincident(defs: &[FaceDef], m: &mut Mesh) {
    let tol = m.bbox().diagonal() * 1e-7 + 1e-9;
    let mut owner: HashMap<(u32, u32), usize> = HashMap::new();
    for (i, t) in m.triangles.iter().enumerate() {
        for k in 0..3 {
            owner.insert((t[k], t[(k + 1) % 3]), i);
        }
    }
    let mut parent: Vec<usize> = (0..defs.len()).collect();
    fn find(p: &mut [usize], x: usize) -> usize {
        let mut r = x;
        while p[r] != r {
            r = p[r];
        }
        let mut y = x;
        while p[y] != r {
            let n = p[y];
            p[y] = r;
            y = n;
        }
        r
    }
    let normal = |i: usize| {
        let [a, b, c] = m.triangle(i);
        (b - a).cross(c - a)
    };
    let mut checked: HashMap<(usize, usize), bool> = HashMap::new();
    for (i, t) in m.triangles.iter().enumerate() {
        let fi = m.face_ids[i] as usize;
        for k in 0..3 {
            let Some(&j) = owner.get(&(t[(k + 1) % 3], t[k])) else { continue };
            let fj = m.face_ids[j] as usize;
            if fi == fj {
                continue;
            }
            let key = (fi.min(fj), fi.max(fj));
            let same = *checked.entry(key).or_insert_with(|| {
                defs[fi].surface.is_analytic()
                    && defs[fi].surface.same_geometry(&defs[fj].surface, tol)
                    && normal(i).dot(normal(j)) > 0.0
            });
            if same {
                let (ra, rb) = (find(&mut parent, fi), find(&mut parent, fj));
                if ra != rb {
                    let (keep, other) = if defs[ra].tag <= defs[rb].tag { (ra, rb) } else { (rb, ra) };
                    parent[other] = keep;
                }
            }
        }
    }
    for f in &mut m.face_ids {
        *f = find(&mut parent, *f as usize) as u32;
    }
}
