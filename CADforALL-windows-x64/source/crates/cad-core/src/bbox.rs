//! Axis aligned bounding box.

use crate::math::DVec3;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BBox3 {
    pub min: DVec3,
    pub max: DVec3,
}

impl Default for BBox3 {
    fn default() -> Self {
        Self::EMPTY
    }
}

impl BBox3 {
    pub const EMPTY: BBox3 = BBox3 {
        min: DVec3::splat(f64::INFINITY),
        max: DVec3::splat(f64::NEG_INFINITY),
    };

    pub fn from_points<I: IntoIterator<Item = DVec3>>(pts: I) -> Self {
        let mut b = Self::EMPTY;
        for p in pts {
            b.extend(p);
        }
        b
    }
    pub fn is_empty(&self) -> bool {
        self.min.x > self.max.x
            || self.min.y > self.max.y
            || self.min.z > self.max.z
            || self.min.is_nan()
            || self.max.is_nan()
    }
    pub fn extend(&mut self, p: DVec3) {
        if p.is_finite() {
            self.min = self.min.min(p);
            self.max = self.max.max(p);
        }
    }
    pub fn union(&self, o: &BBox3) -> BBox3 {
        BBox3 { min: self.min.min(o.min), max: self.max.max(o.max) }
    }
    pub fn center(&self) -> DVec3 {
        (self.min + self.max) * 0.5
    }
    pub fn size(&self) -> DVec3 {
        self.max - self.min
    }
    pub fn diagonal(&self) -> f64 {
        if self.is_empty() { 0.0 } else { self.size().length() }
    }
    pub fn expanded(&self, d: f64) -> BBox3 {
        BBox3 { min: self.min - DVec3::splat(d), max: self.max + DVec3::splat(d) }
    }
    pub fn intersects(&self, o: &BBox3) -> bool {
        self.min.x <= o.max.x && self.max.x >= o.min.x
            && self.min.y <= o.max.y && self.max.y >= o.min.y
            && self.min.z <= o.max.z && self.max.z >= o.min.z
    }
    pub fn contains(&self, p: DVec3) -> bool {
        p.x >= self.min.x && p.x <= self.max.x
            && p.y >= self.min.y && p.y <= self.max.y
            && p.z >= self.min.z && p.z <= self.max.z
    }
}
