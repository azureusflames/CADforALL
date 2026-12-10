//! Screen-space candidate collection for points, edges, sketch entities and planes.

use super::ray::point_segment_2d;
use crate::render::camera::{Camera, Ray};
use crate::scene::{PickResult, RenderScene, SceneRef};
use cad_core::DVec3;
use egui::{Pos2, Rect};

pub struct Ctx<'a> {
    pub cam: &'a Camera,
    pub rect: Rect,
    pub pos: Pos2,
    pub ray: Ray,
    pub tol: f32,
    /// Depth of the visible surface (+ epsilon); farther candidates are occluded.
    pub visible_depth: f64,
}

impl Ctx<'_> {
    fn depth(&self, p: DVec3) -> f64 {
        (p - self.ray.origin).dot(self.ray.dir)
    }

    /// Closest point of a 3D polyline to the cursor (screen distance, world point).
    fn polyline(&self, pts: &[DVec3]) -> Option<(f32, DVec3)> {
        let proj: Vec<Option<Pos2>> = pts.iter().map(|p| self.cam.project(self.rect, *p)).collect();
        let mut best: Option<(f32, DVec3)> = None;
        for i in 0..pts.len().saturating_sub(1) {
            let (Some(a), Some(b)) = (proj[i], proj[i + 1]) else { continue };
            let (d, t) = point_segment_2d(self.pos, a, b);
            if d <= self.tol && best.is_none_or(|x| d < x.0) {
                best = Some((d, pts[i].lerp(pts[i + 1], t as f64)));
            }
        }
        best
    }
}

pub fn vertices(c: &Ctx, scene: &RenderScene, out: &mut Vec<PickResult>) {
    for b in scene.bodies.iter().filter(|b| b.visible && b.pickable) {
        for v in &b.vertices {
            let Some(s) = c.cam.project(c.rect, v.position) else { continue };
            let d = (s - c.pos).length();
            let depth = c.depth(v.position);
            if d <= c.tol && depth <= c.visible_depth {
                out.push(PickResult { target: SceneRef::Vertex { body: b.id, vertex: v.id }, point: v.position, depth, screen_distance: d });
            }
        }
    }
}

pub fn edges(c: &Ctx, scene: &RenderScene, out: &mut Vec<PickResult>) {
    for b in scene.bodies.iter().filter(|b| b.visible && b.pickable) {
        for e in &b.edges {
            if let Some((d, p)) = c.polyline(&e.points) {
                let depth = c.depth(p);
                if depth <= c.visible_depth {
                    out.push(PickResult { target: SceneRef::Edge { body: b.id, edge: e.id }, point: p, depth, screen_distance: d });
                }
            }
        }
    }
}

pub fn sketches(c: &Ctx, scene: &RenderScene, out: &mut Vec<PickResult>) {
    for s in scene.sketches.iter().filter(|s| s.visible) {
        for e in &s.entities {
            let pts: Vec<DVec3> = e.geom.polyline().into_iter().map(|p| s.to_world(p)).collect();
            let hit = if pts.len() == 1 {
                c.cam.project(c.rect, pts[0]).map(|q| ((q - c.pos).length(), pts[0])).filter(|h| h.0 <= c.tol)
            } else {
                c.polyline(&pts)
            };
            if let Some((d, p)) = hit {
                let depth = c.depth(p);
                if s.active || depth <= c.visible_depth {
                    // points get a slight bonus so they win over the curves they sit on
                    let d = if pts.len() == 1 { d * 0.5 } else { d };
                    out.push(PickResult { target: SceneRef::SketchEntity { sketch: s.id, entity: e.id }, point: p, depth, screen_distance: d });
                }
            }
        }
        for dim in &s.dimensions {
            let p = s.to_world(dim.anchor);
            if let Some(q) = c.cam.project(c.rect, p) {
                let d = (q - c.pos).length();
                if d <= c.tol * 3.0 {
                    out.push(PickResult { target: SceneRef::SketchDimension { sketch: s.id, dimension: dim.id }, point: p, depth: c.depth(p), screen_distance: d });
                }
            }
        }
    }
}

pub fn planes(c: &Ctx, scene: &RenderScene, out: &mut Vec<PickResult>) {
    for pl in scene.planes.iter().filter(|p| p.visible) {
        let n = pl.normal();
        let denom = c.ray.dir.dot(n);
        if denom.abs() < 1e-9 {
            continue;
        }
        let t = (pl.origin - c.ray.origin).dot(n) / denom;
        if t <= 0.0 || t > c.visible_depth {
            continue;
        }
        let p = c.ray.at(t);
        let local = p - pl.origin;
        if local.dot(pl.x_dir).abs() <= pl.half_size[0] && local.dot(pl.y_dir).abs() <= pl.half_size[1] {
            out.push(PickResult { target: SceneRef::Plane(pl.id), point: p, depth: t, screen_distance: 0.0 });
        }
    }
}
