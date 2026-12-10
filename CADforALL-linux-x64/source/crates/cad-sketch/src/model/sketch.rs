//! The sketch container.

use super::{Constraint, Entity};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A 2D sketch: entities and constraints keyed by stable ids (never reused).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sketch {
    pub entities: BTreeMap<u64, Entity>,
    pub constraints: BTreeMap<u64, Constraint>,
    pub next_id: u64,
    /// Reference pictures on the sketch plane (ADR-031); never geometry.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub underlays: Vec<crate::underlay::ImageUnderlay>,
}

impl Default for Sketch {
    fn default() -> Self {
        Self::new()
    }
}

impl Sketch {
    pub fn new() -> Self {
        Sketch { entities: BTreeMap::new(), constraints: BTreeMap::new(), next_id: 1, underlays: Vec::new() }
    }

    /// Allocate a fresh id (shared by entities and constraints).
    pub fn alloc_id(&mut self) -> u64 {
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        id
    }

    /// Visit every non-driven dimensional constraint and every text height
    /// expression: `f(expr, is_angle, &mut value)`.
    pub fn for_each_dimension_mut(&mut self, mut f: impl FnMut(&str, bool, &mut f64)) {
        for c in self.constraints.values_mut() {
            let angular = c.kind.is_angular();
            if let Some(d) = c.dimension.as_mut()
                && !d.driven
            {
                f(&d.expr, angular, &mut d.value);
            }
        }
        for e in self.entities.values_mut() {
            if let super::Geometry::Text(t) = &mut e.geom
                && !t.height_expr.trim().is_empty()
            {
                f(&t.height_expr, false, &mut t.height);
            }
        }
    }
}
