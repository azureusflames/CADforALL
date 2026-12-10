//! The evolving result of regeneration.

use crate::ids::{BodyId, FeatureId};
use cad_core::{Axis, Plane};
use cad_kernel::Solid;
use std::collections::BTreeMap;
use std::sync::Arc;

/// A solid body (part) in the part studio.
#[derive(Clone, Debug)]
pub struct Body {
    pub id: BodyId,
    pub name: String,
    pub solid: Arc<Solid>,
    /// Feature that last modified this body.
    pub last_feature: FeatureId,
}

/// A sketch after solving, with its plane and closed regions.
#[derive(Clone, Debug)]
pub struct SolvedSketch {
    pub plane: Plane,
    pub sketch: cad_sketch::Sketch,
    pub regions: Vec<cad_sketch::SketchRegion>,
    pub status: String,
    pub fully_constrained: bool,
}

#[derive(Clone, Debug, Default)]
pub struct RegenState {
    pub bodies: Vec<Body>,
    pub sketches: BTreeMap<FeatureId, SolvedSketch>,
    pub planes: BTreeMap<FeatureId, Plane>,
    pub axes: BTreeMap<FeatureId, Axis>,
    /// Errors per feature (feature still listed, but did nothing).
    pub errors: BTreeMap<FeatureId, String>,
    /// Non-fatal warnings per feature.
    pub warnings: BTreeMap<FeatureId, String>,
    /// Cosmetic threads (annotation only), in feature order.
    pub cosmetic_threads: Vec<CosmeticThread>,
    /// Holes made by Hole features (positions + drawing callouts), in feature order.
    pub holes: Vec<super::features::hole::HoleRecord>,
}

/// A cosmetic thread: no geometry, drawn as a dashed helix / annotation.
#[derive(Clone, Debug, PartialEq)]
pub struct CosmeticThread {
    pub feature: FeatureId,
    pub body: BodyId,
    /// Thread start point on the axis and unit direction into the thread.
    pub origin: cad_core::DVec3,
    pub dir: cad_core::DVec3,
    /// Radius of the selected cylinder and of the thread root.
    pub radius: f64,
    pub root_radius: f64,
    pub length: f64,
    pub pitch: f64,
    pub internal: bool,
    /// Designation, e.g. "M8x1.25 - 20 mm".
    pub label: String,
}

impl CosmeticThread {
    /// Annotation polylines for a view along `view_dir`: the thread-root
    /// lines on both silhouette sides (axis × view) and the root circles at
    /// both ends, ISO 6410 style.
    pub fn view_lines(&self, view_dir: cad_core::DVec3) -> Vec<Vec<cad_core::DVec3>> {
        let d = self.dir.normalize();
        let mut u = d.cross(view_dir);
        if u.length_squared() < 1e-12 {
            u = cad_core::any_perpendicular(d);
        }
        let u = u.normalize();
        let v = d.cross(u);
        let end = self.origin + d * self.length;
        let r = self.root_radius;
        let mut out = vec![vec![self.origin + u * r, end + u * r], vec![self.origin - u * r, end - u * r]];
        for c in [self.origin, end] {
            out.push((0..=48).map(|i| {
                let a = std::f64::consts::TAU * i as f64 / 48.0;
                c + (u * a.cos() + v * a.sin()) * r
            }).collect());
        }
        out
    }

    /// Points of the helix drawn for the annotation (on the root radius,
    /// one point every 15°).
    pub fn helix_points(&self) -> Vec<cad_core::DVec3> {
        let e1 = cad_core::any_perpendicular(self.dir).normalize();
        let e2 = self.dir.cross(e1);
        let turns = (self.length / self.pitch.max(1e-9)).min(2000.0);
        let n = ((turns * 24.0).ceil() as usize).max(2);
        (0..=n)
            .map(|i| {
                let t = i as f64 / n as f64;
                let a = std::f64::consts::TAU * turns * t;
                self.origin + self.dir * (self.length * t) + (e1 * a.cos() + e2 * a.sin()) * self.root_radius
            })
            .collect()
    }
}

impl RegenState {
    pub fn body(&self, id: BodyId) -> Option<&Body> {
        self.bodies.iter().find(|b| b.id == id)
    }
    pub fn body_mut(&mut self, id: BodyId) -> Option<&mut Body> {
        self.bodies.iter_mut().find(|b| b.id == id)
    }
    pub fn remove_body(&mut self, id: BodyId) -> Option<Body> {
        let i = self.bodies.iter().position(|b| b.id == id)?;
        Some(self.bodies.remove(i))
    }
    /// A body as drawing input, with its cosmetic threads (ISO 6410 marks).
    pub fn drawing_source(&self, id: BodyId) -> Option<cad_drawing::SourceBody> {
        let b = self.body(id)?;
        let mut src = cad_drawing::SourceBody::new(b.solid.mesh.clone());
        src.threads = self
            .cosmetic_threads
            .iter()
            .filter(|t| t.body == id)
            .map(|t| cad_drawing::ThreadMark { origin: t.origin, dir: t.dir, surface_radius: t.radius, thin_radius: t.root_radius, length: t.length })
            .collect();
        Some(src)
    }

    pub fn next_body_name(&self) -> String {
        let mut n = self.bodies.len() + 1;
        loop {
            let name = format!("Part {n}");
            if !self.bodies.iter().any(|b| b.name == name) {
                return name;
            }
            n += 1;
        }
    }
}
