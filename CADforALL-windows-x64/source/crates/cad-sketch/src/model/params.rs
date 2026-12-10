//! Solver parameters of entities (point coordinates, radii).

use super::{Geometry, Sketch};
use serde::{Deserialize, Serialize};

/// One scalar unknown: `slot` 0/1 = x/y of a point, 0 = radius of a circle,
/// 0 = minor radius of an ellipse, 0 = rotation of a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ParamKey {
    pub entity: u64,
    pub slot: u8,
}

impl Sketch {
    /// Parameters owned by the entity itself.
    pub fn own_params(&self, id: u64) -> Vec<ParamKey> {
        match self.entities.get(&id).map(|e| &e.geom) {
            Some(Geometry::Point { .. }) => vec![ParamKey { entity: id, slot: 0 }, ParamKey { entity: id, slot: 1 }],
            Some(Geometry::Circle { .. }) | Some(Geometry::Ellipse { .. }) | Some(Geometry::Text(_)) => {
                vec![ParamKey { entity: id, slot: 0 }]
            }
            _ => vec![],
        }
    }

    /// All parameters defining an entity: referenced points first, then own parameters.
    pub fn deep_params(&self, id: u64) -> Vec<ParamKey> {
        let mut out = Vec::new();
        if let Some(e) = self.entities.get(&id) {
            for p in e.geom.point_refs() {
                for k in self.own_params(p) {
                    if !out.contains(&k) {
                        out.push(k);
                    }
                }
            }
        }
        out.extend(self.own_params(id));
        out
    }

    /// Current value of a parameter (0 if missing).
    pub fn param_value(&self, k: ParamKey) -> f64 {
        match self.entities.get(&k.entity).map(|e| &e.geom) {
            Some(Geometry::Point { pos }) => {
                if k.slot == 0 {
                    pos.x
                } else {
                    pos.y
                }
            }
            Some(Geometry::Circle { radius, .. }) => *radius,
            Some(Geometry::Ellipse { minor_radius, .. }) => *minor_radius,
            Some(Geometry::Text(t)) => t.rotation,
            _ => 0.0,
        }
    }

    pub fn set_param_value(&mut self, k: ParamKey, v: f64) {
        match self.entities.get_mut(&k.entity).map(|e| &mut e.geom) {
            Some(Geometry::Point { pos }) => {
                if k.slot == 0 {
                    pos.x = v
                } else {
                    pos.y = v
                }
            }
            Some(Geometry::Circle { radius, .. }) => *radius = v,
            Some(Geometry::Ellipse { minor_radius, .. }) => *minor_radius = v,
            Some(Geometry::Text(t)) => t.rotation = v,
            _ => {}
        }
    }

    /// Is the parameter fixed because its owner (or a curve using it) is external?
    pub fn param_is_external(&self, k: ParamKey) -> bool {
        if self.entities.get(&k.entity).is_some_and(|e| e.external) {
            return true;
        }
        self.entities.values().any(|e| e.external && e.geom.point_refs().contains(&k.entity))
    }
}
