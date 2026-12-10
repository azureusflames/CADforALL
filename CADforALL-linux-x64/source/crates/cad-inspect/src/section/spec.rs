//! Section definition: up to three clip planes and how they combine.

use cad_core::{DVec3, Plane};
use serde::{Deserialize, Serialize};

/// Removes everything with `normal·p > offset` (the side the normal points to).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClipPlane {
    /// Unit normal.
    pub normal: DVec3,
    pub offset: f64,
}

impl ClipPlane {
    /// Plane through `origin` removing the side `normal` points to.
    pub fn new(origin: DVec3, normal: DVec3) -> Self {
        let n = normal.normalize_or_zero();
        let n = if n == DVec3::ZERO { DVec3::Z } else { n };
        ClipPlane { normal: n, offset: n.dot(origin) }
    }

    /// Signed distance; positive = removed side.
    pub fn distance(&self, p: DVec3) -> f64 {
        self.normal.dot(p) - self.offset
    }

    pub fn flipped(&self) -> ClipPlane {
        ClipPlane { normal: -self.normal, offset: -self.offset }
    }

    /// The plane as a frame (origin = closest point to the world origin).
    pub fn plane(&self) -> Plane {
        Plane::from_normal(self.normal * self.offset, self.normal)
    }
}

/// How several planes combine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SectionMode {
    /// Remove what ANY plane removes: keeps the box/wedge behind all planes.
    #[default]
    KeepInside,
    /// Remove only what ALL planes remove: cuts a corner out of the model.
    CutCorner,
}

/// A complete section view (empty = no section).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SectionSpec {
    pub planes: Vec<ClipPlane>,
    #[serde(default)]
    pub mode: SectionMode,
}

impl SectionSpec {
    pub fn single(plane: ClipPlane) -> Self {
        SectionSpec { planes: vec![plane], mode: SectionMode::KeepInside }
    }

    pub fn is_active(&self) -> bool {
        !self.planes.is_empty()
    }

    /// True if `p` is cut away (`tol` > 0 keeps points slightly on the removed side).
    pub fn removes(&self, p: DVec3, tol: f64) -> bool {
        if self.planes.is_empty() {
            return false;
        }
        match self.mode {
            SectionMode::KeepInside => self.planes.iter().any(|c| c.distance(p) > tol),
            SectionMode::CutCorner => self.planes.iter().all(|c| c.distance(p) > tol),
        }
    }

    /// Planes that bound the cap of plane `i` (the cap is kept where all of
    /// them keep it).
    pub fn cap_bounds(&self, i: usize) -> Vec<ClipPlane> {
        let others = self.planes.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, c)| *c);
        match self.mode {
            SectionMode::KeepInside => others.collect(),
            SectionMode::CutCorner => others.map(|c| c.flipped()).collect(),
        }
    }

    /// Stable hash of the spec (cache key).
    pub fn key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (self.mode as u8).hash(&mut h);
        for c in &self.planes {
            for v in [c.normal.x, c.normal.y, c.normal.z, c.offset] {
                v.to_bits().hash(&mut h);
            }
        }
        h.finish()
    }
}
