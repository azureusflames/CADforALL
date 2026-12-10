//! CPU picking against a [`RenderScene`]: faces by ray casting (per-body BVH),
//! edges/vertices/sketch entities by screen-space distance with occlusion test.

pub mod bvh;
pub mod ray;
mod screen;

use crate::render::camera::Camera;
use crate::scene::pick_result::SelectKind;
use crate::scene::{PickResult, RenderScene, SceneRef};
use bvh::Bvh;
use cad_core::DVec3;
use egui::{Pos2, Rect};
use std::collections::HashMap;

/// What may be picked.
#[derive(Clone, Debug)]
pub struct PickOptions {
    pub tolerance: f32,
    /// `None` = everything.
    pub filter: Option<Vec<SelectKind>>,
    pub planes: bool,
    pub edges: bool,
    pub vertices: bool,
}

impl Default for PickOptions {
    fn default() -> Self {
        Self { tolerance: 6.0, filter: None, planes: true, edges: true, vertices: true }
    }
}

impl PickOptions {
    fn allows(&self, k: SelectKind) -> bool {
        self.filter.as_ref().is_none_or(|f| f.contains(&k) || (k == SelectKind::Face && f.contains(&SelectKind::SketchRegion)))
    }
}

/// Holds per-body BVHs, rebuilt when the scene revision changes.
#[derive(Default)]
pub struct Picker {
    revision: Option<u64>,
    bvhs: HashMap<u64, Bvh>,
}

/// Candidate priority: lower wins (vertex/point < edge/curve < face < plane).
fn priority(r: &SceneRef) -> u8 {
    match r {
        SceneRef::Vertex { .. } | SceneRef::Origin => 0,
        SceneRef::SketchEntity { .. } | SceneRef::SketchDimension { .. } => 1,
        SceneRef::Edge { .. } => 2,
        SceneRef::Face { .. } | SceneRef::Body(_) => 3,
        SceneRef::Plane(_) => 4,
    }
}

impl Picker {
    pub fn sync(&mut self, scene: &RenderScene) {
        if self.revision == Some(scene.revision) {
            return;
        }
        self.bvhs = scene.bodies.iter().map(|b| (b.id, Bvh::build(&b.mesh))).collect();
        self.revision = Some(scene.revision);
    }

    /// Closest surface hit along the ray: (t, body, face, point).
    pub fn raycast(&mut self, scene: &RenderScene, o: DVec3, d: DVec3) -> Option<(f64, u64, u32, DVec3)> {
        self.sync(scene);
        let mut best: Option<(f64, u64, u32, DVec3)> = None;
        for b in scene.bodies.iter().filter(|b| b.visible && b.pickable) {
            let Some(bvh) = self.bvhs.get(&b.id) else { continue };
            if let Some((t, tri)) = bvh.raycast(&b.mesh, o, d)
                && best.is_none_or(|x| t < x.0) {
                    best = Some((t, b.id, b.mesh.face_ids[tri], o + d * t));
                }
        }
        best
    }

    /// Surface point under a screen position (used as orbit pivot / zoom anchor).
    pub fn surface_point(&mut self, scene: &RenderScene, cam: &Camera, rect: Rect, pos: Pos2) -> Option<DVec3> {
        let ray = cam.ray_screen(rect, pos);
        self.raycast(scene, ray.origin, ray.dir).map(|h| h.3)
    }

    pub fn pick(&mut self, scene: &RenderScene, cam: &Camera, rect: Rect, pos: Pos2, opt: &PickOptions) -> Option<PickResult> {
        let ray = cam.ray_screen(rect, pos);
        let surface = self.raycast(scene, ray.origin, ray.dir);
        let occl_eps = cam.world_per_point(rect.height()) * opt.tolerance as f64 * 2.0 + cam.distance * 1e-3;
        let visible_depth = surface.map(|s| s.0 + occl_eps).unwrap_or(f64::INFINITY);
        let ctx = screen::Ctx { cam, rect, pos, ray, tol: opt.tolerance, visible_depth };
        let mut cands: Vec<PickResult> = Vec::new();
        if opt.vertices && opt.allows(SelectKind::Vertex) {
            screen::vertices(&ctx, scene, &mut cands);
        }
        if opt.edges && opt.allows(SelectKind::Edge) {
            screen::edges(&ctx, scene, &mut cands);
        }
        if opt.allows(SelectKind::SketchEntity) {
            screen::sketches(&ctx, scene, &mut cands);
        }
        // section caps occlude but are never picked
        if let Some((t, body, face, p)) = surface.filter(|s| s.2 != crate::render::section::CAP_FACE) {
            if opt.allows(SelectKind::Face) {
                cands.push(PickResult { target: SceneRef::Face { body, face }, point: p, depth: t, screen_distance: 0.0 });
            } else if opt.allows(SelectKind::Body) {
                cands.push(PickResult { target: SceneRef::Body(body), point: p, depth: t, screen_distance: 0.0 });
            }
        }
        if opt.planes && opt.allows(SelectKind::Plane) {
            screen::planes(&ctx, scene, &mut cands);
        }
        cands.into_iter().min_by(|a, b| {
            (priority(&a.target), a.screen_distance, a.depth)
                .partial_cmp(&(priority(&b.target), b.screen_distance, b.depth))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::camera::StandardView;
    use crate::scene::demo::{demo_scene, faces};

    fn setup() -> (RenderScene, Camera, Rect) {
        let mut s = demo_scene();
        s.sketches.clear();
        let mut cam = Camera { rot: StandardView::Top.rotation(), ..Default::default() };
        cam.fit(&s.bbox());
        (s, cam, Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0)))
    }

    #[test]
    fn picks_top_face_and_nothing_in_hole() {
        let (s, cam, rect) = setup();
        let mut p = Picker::default();
        let opt = PickOptions { planes: false, ..Default::default() };
        let at = cam.project(rect, DVec3::new(20.0, 5.0, 20.0)).unwrap();
        let r = p.pick(&s, &cam, rect, at, &opt).unwrap();
        assert_eq!(r.target, SceneRef::Face { body: 1, face: faces::TOP });
        let hole = cam.project(rect, DVec3::new(0.0, 0.0, 20.0)).unwrap();
        assert!(p.pick(&s, &cam, rect, hole, &opt).is_none());
    }

    #[test]
    fn edges_win_near_boundary() {
        let (s, cam, rect) = setup();
        let mut p = Picker::default();
        let at = cam.project(rect, DVec3::new(10.0, -20.0, 20.0)).unwrap() + egui::vec2(0.0, -2.0);
        let r = p.pick(&s, &cam, rect, at, &PickOptions::default()).unwrap();
        assert!(matches!(r.target, SceneRef::Edge { body: 1, .. }), "{r:?}");
    }
}
