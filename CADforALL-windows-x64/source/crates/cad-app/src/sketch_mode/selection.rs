//! Ordered selection of sketch entities and constraints (order matters for
//! constraint buttons, e.g. the symmetry axis or the mirror line).

use super::api::SketchHit;
use cad_sketch::Sketch;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Selection {
    /// Entities in click order.
    pub entities: Vec<u64>,
    /// Constraints / dimensions in click order.
    pub constraints: Vec<u64>,
}

impl Selection {
    pub fn is_empty(&self) -> bool {
        self.entities.is_empty() && self.constraints.is_empty()
    }

    pub fn clear(&mut self) {
        self.entities.clear();
        self.constraints.clear();
    }

    pub fn contains(&self, h: SketchHit) -> bool {
        match h {
            SketchHit::Entity(e) => self.entities.contains(&e),
            SketchHit::Dimension(c) | SketchHit::Constraint(c) => self.constraints.contains(&c),
        }
    }

    pub fn add(&mut self, h: SketchHit) {
        if self.contains(h) {
            return;
        }
        match h {
            SketchHit::Entity(e) => self.entities.push(e),
            SketchHit::Dimension(c) | SketchHit::Constraint(c) => self.constraints.push(c),
        }
    }

    pub fn toggle(&mut self, h: SketchHit) {
        if self.contains(h) {
            match h {
                SketchHit::Entity(e) => self.entities.retain(|x| *x != e),
                SketchHit::Dimension(c) | SketchHit::Constraint(c) => self.constraints.retain(|x| *x != c),
            }
        } else {
            self.add(h);
        }
    }

    /// Drop ids that no longer exist in the sketch.
    pub fn prune(&mut self, sk: &Sketch) {
        self.entities.retain(|e| sk.entities.contains_key(e));
        self.constraints.retain(|c| sk.constraints.contains_key(c));
    }

    /// Selected point entities (in order).
    pub fn points(&self, sk: &Sketch) -> Vec<u64> {
        self.entities.iter().copied().filter(|e| sk.point_pos(*e).is_some()).collect()
    }

    /// Selected curve entities (in order).
    pub fn curves(&self, sk: &Sketch) -> Vec<u64> {
        self.entities.iter().copied().filter(|e| sk.geometry(*e).is_some_and(|g| !g.is_point())).collect()
    }
}
