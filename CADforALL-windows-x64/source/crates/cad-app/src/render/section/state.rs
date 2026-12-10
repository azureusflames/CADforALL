//! User-facing section state (persisted only for the session).

use cad_core::{BBox3, DVec3};
use cad_inspect::section::{ClipPlane, SectionMode, SectionSpec};

#[derive(Clone, Debug, PartialEq)]
pub struct SectionPlane {
    /// "Front", "Top", "Right", "Face", "Custom".
    pub label: String,
    /// A point of the base plane.
    pub origin: DVec3,
    /// Unit normal of the base plane; the cut removes the side it points to.
    pub normal: DVec3,
    /// Offset of the cut along `normal`, mm.
    pub offset: f64,
    /// Remove the other side instead.
    pub flip: bool,
}

impl SectionPlane {
    pub fn named(label: &str, normal: DVec3) -> Self {
        SectionPlane { label: label.into(), origin: DVec3::ZERO, normal, offset: 0.0, flip: false }
    }
    pub fn front() -> Self {
        Self::named("Front", -DVec3::Y)
    }
    pub fn top() -> Self {
        Self::named("Top", DVec3::Z)
    }
    pub fn right() -> Self {
        Self::named("Right", DVec3::X)
    }
    /// Point of the cut plane closest to `p`.
    pub fn point_near(&self, p: DVec3) -> DVec3 {
        let c = self.clip();
        p - c.normal * c.distance(p)
    }
    pub fn clip(&self) -> ClipPlane {
        let n = if self.flip { -self.normal } else { self.normal };
        ClipPlane::new(self.origin + self.normal * self.offset, n)
    }
    /// Offset range that sweeps the plane through `bbox` (with a margin).
    pub fn offset_range(&self, bbox: &BBox3) -> (f64, f64) {
        if bbox.is_empty() {
            return (-100.0, 100.0);
        }
        let (a, z) = (bbox.min, bbox.max);
        let (mut lo, mut hi) = (f64::MAX, f64::MIN);
        for i in 0..8 {
            let p = DVec3::new(if i & 1 == 0 { a.x } else { z.x }, if i & 2 == 0 { a.y } else { z.y }, if i & 4 == 0 { a.z } else { z.z });
            let d = (p - self.origin).dot(self.normal);
            lo = lo.min(d);
            hi = hi.max(d);
        }
        let m = (hi - lo) * 0.05 + 1e-3;
        (lo - m, hi + m)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SectionView {
    pub enabled: bool,
    pub window_open: bool,
    /// 1-3 planes.
    pub planes: Vec<SectionPlane>,
    pub mode: SectionMode,
    pub hatch: bool,
    /// Plane whose handle is shown in the viewport.
    pub active: usize,
}

impl Default for SectionView {
    fn default() -> Self {
        SectionView { enabled: false, window_open: false, planes: vec![SectionPlane::front()], mode: SectionMode::KeepInside, hatch: true, active: 0 }
    }
}

impl SectionView {
    /// What is cut (empty when disabled).
    pub fn spec(&self) -> SectionSpec {
        if !self.enabled {
            return SectionSpec::default();
        }
        SectionSpec { planes: self.planes.iter().take(3).map(SectionPlane::clip).collect(), mode: self.mode }
    }
    pub fn toggle(&mut self) {
        self.enabled = !self.enabled;
        self.window_open = self.enabled;
    }
}
