//! Helpers for edge-based features.

use crate::ids::{BodyId, FeatureId};
use crate::refs::EdgeRef;
use crate::regen::error::{RResult, RegenError};
use crate::regen::state::RegenState;
use cad_core::EdgeTag;
use std::sync::Arc;

pub fn group_edges_by_body(state: &RegenState, edges: &[EdgeRef], tangent: bool) -> RResult<Vec<(BodyId, Vec<EdgeTag>)>> {
    if edges.is_empty() {
        return Err(RegenError::Invalid("no edges selected".into()));
    }
    let mut out: Vec<(BodyId, Vec<EdgeTag>)> = Vec::new();
    for e in edges {
        let b = state.body(e.body).ok_or_else(|| RegenError::MissingRef(format!("body {}", e.body)))?;
        let tags = if tangent { cad_kernel::tangent_chain(&b.solid, e.tag) } else { vec![e.tag] };
        let entry = match out.iter_mut().find(|(id, _)| *id == e.body) {
            Some(x) => x,
            None => {
                out.push((e.body, Vec::new()));
                out.last_mut().unwrap()
            }
        };
        for t in tags {
            if !entry.1.contains(&t) {
                entry.1.push(t);
            }
        }
    }
    Ok(out)
}

pub fn replace_body(state: &mut RegenState, body: BodyId, solid: cad_kernel::Solid, feature: FeatureId) {
    if let Some(b) = state.body_mut(body) {
        b.solid = Arc::new(solid);
        b.last_feature = feature;
    }
}
