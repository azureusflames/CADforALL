//! Cascading deletion.

use crate::model::Sketch;
use std::collections::BTreeSet;

/// Delete entities, every entity depending on them, constraints referencing any
/// deleted entity, and points left unused by the deleted curves.
/// Returns all deleted entity ids.
pub fn delete_entities(sk: &mut Sketch, ids: &[u64]) -> Vec<u64> {
    let mut del: BTreeSet<u64> = ids.iter().copied().filter(|i| sk.entities.contains_key(i)).collect();
    loop {
        let extra: Vec<u64> = sk
            .entities
            .values()
            .filter(|e| !del.contains(&e.id) && e.geom.point_refs().iter().any(|p| del.contains(p)))
            .map(|e| e.id)
            .collect();
        if extra.is_empty() {
            break;
        }
        del.extend(extra);
    }
    let candidates: BTreeSet<u64> = del.iter().flat_map(|id| sk.entities[id].geom.point_refs()).collect();
    for p in candidates {
        let used = sk.entities.values().any(|e| !del.contains(&e.id) && e.geom.point_refs().contains(&p));
        if !used {
            del.insert(p);
        }
    }
    for id in &del {
        sk.entities.remove(id);
    }
    sk.constraints.retain(|_, c| !c.kind.refs().iter().any(|r| del.contains(r)));
    del.into_iter().collect()
}

pub fn delete_entity(sk: &mut Sketch, id: u64) -> Vec<u64> {
    delete_entities(sk, &[id])
}

pub fn delete_constraint(sk: &mut Sketch, id: u64) -> bool {
    sk.constraints.remove(&id).is_some()
}

/// Delete a point if no entity references it any more (with its constraints).
pub(crate) fn delete_if_orphan(sk: &mut Sketch, p: u64) {
    if sk.users_of(p).is_empty() {
        sk.entities.remove(&p);
        sk.constraints.retain(|_, c| !c.kind.refs().contains(&p));
    }
}
