//! Section runtime: cap / hatch vertices (cached per body and section),
//! shader uniforms, the clipped picking scene and the analysis overlay
//! vertices.

use super::handle::Drag;
use super::pick_scene::clipped_scene;
use super::state::SectionView;
use crate::render::geometry::quads;
use crate::render::geometry::style::EDGE_BIAS;
use crate::render::gpu::extra::Keyed;
use crate::render::gpu::types::{MeshVertex, QuadVertex};
use crate::scene::analysis::AnalysisOverlay;
use crate::scene::RenderScene;
use crate::theme::color_util::linear_unmul;
use crate::theme::Theme;
use cad_core::DVec3;
use cad_inspect::section::{clip_polyline, hatch_lines, CapCache, SectionMode, SectionSpec};
use std::sync::Arc;

fn f3(p: DVec3) -> [f32; 3] {
    [p.x as f32, p.y as f32, p.z as f32]
}

type CapInputs = (u64, u64, bool, [u8; 8]);

#[derive(Default)]
pub struct SectionRuntime {
    cache: CapCache,
    caps_inputs: Option<CapInputs>,
    caps: Arc<Keyed<MeshVertex>>,
    lines: Arc<Keyed<QuadVertex>>,
    next_key: u64,
    /// (scene revision, spec key, clipped scene)
    pick: Option<(u64, u64, RenderScene)>,
    pub(super) drag: Option<Drag>,
    analysis_key: Option<u64>,
    analysis: Arc<Keyed<MeshVertex>>,
    /// Total cap area of the last build (shown in the section window).
    pub cap_area: f64,
}

impl SectionRuntime {
    fn key(&mut self) -> u64 {
        self.next_key += 1;
        self.next_key
    }

    /// Cap triangles and cap lines for the current section (cached).
    pub fn caps(&mut self, scene: &RenderScene, view: &SectionView, theme: &Theme) -> (Arc<Keyed<MeshVertex>>, Arc<Keyed<QuadVertex>>) {
        let spec = view.spec();
        let (c, h) = (theme.viewport.section_cap, theme.viewport.section_hatch);
        let colors = [c.r(), c.g(), c.b(), c.a(), h.r(), h.g(), h.b(), h.a()];
        let inputs = (scene.revision, spec.key(), view.hatch, colors);
        if self.caps_inputs != Some(inputs) {
            let (caps, lines, area) = build_caps(&mut self.cache, scene, &spec, view.hatch, theme);
            self.cap_area = area;
            let (k1, k2) = (self.key(), self.key());
            self.caps = Arc::new(Keyed { key: k1, data: caps });
            self.lines = Arc::new(Keyed { key: k2, data: lines });
            self.caps_inputs = Some(inputs);
        }
        (self.caps.clone(), self.lines.clone())
    }

    /// Scene to pick against: the clipped copy while a section is active.
    pub fn pick_scene<'a>(&'a mut self, scene: &'a RenderScene, view: &SectionView) -> &'a RenderScene {
        let spec = view.spec();
        if !spec.is_active() {
            return scene;
        }
        let k = spec.key();
        let stale = self.pick.as_ref().is_none_or(|(r, s, _)| *r != scene.revision || *s != k);
        // while the offset is dragged keep the old copy (picking is paused anyway)
        if stale && (self.drag.is_none() || self.pick.is_none()) {
            let caps: Vec<_> = scene.bodies.iter().map(|b| self.cache.get(b.id, scene.revision, &b.mesh, &spec)).collect();
            self.pick = Some((scene.revision, k, clipped_scene(scene, &spec, &caps)));
        }
        &self.pick.as_ref().expect("built above").2
    }

    /// GPU vertices of an analysis overlay (re-built when its key changes).
    pub fn analysis(&mut self, overlay: Option<&AnalysisOverlay>) -> Arc<Keyed<MeshVertex>> {
        let k = overlay.map(|o| o.key);
        if self.analysis_key != k {
            let mut data = Vec::new();
            if let Some(o) = overlay {
                for (t, c) in &o.tris {
                    let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
                    let col = linear_unmul(*c, 1.0);
                    data.extend(t.iter().map(|p| MeshVertex { pos: f3(*p), normal: f3(n), color: col }));
                }
            }
            let key = self.key();
            self.analysis = Arc::new(Keyed { key, data });
            self.analysis_key = k;
        }
        self.analysis.clone()
    }
}

/// Shader uniforms: planes, (count, mode, tolerance).
pub fn uniforms(view: &SectionView, scene: &RenderScene) -> ([[f32; 4]; 3], [f32; 4]) {
    let spec = view.spec();
    let mut planes = [[0.0f32; 4]; 3];
    for (i, c) in spec.planes.iter().take(3).enumerate() {
        planes[i] = [c.normal.x as f32, c.normal.y as f32, c.normal.z as f32, c.offset as f32];
    }
    let diag = scene.bbox().diagonal();
    let tol = if diag.is_finite() { (diag * 2e-6).max(1e-4) } else { 1e-4 };
    let mode = if spec.mode == SectionMode::CutCorner { 1.0 } else { 0.0 };
    (planes, [spec.planes.len().min(3) as f32, mode, tol as f32, 0.0])
}

fn build_caps(cache: &mut CapCache, scene: &RenderScene, spec: &SectionSpec, hatch: bool, theme: &Theme) -> (Vec<MeshVertex>, Vec<QuadVertex>, f64) {
    let (mut tris, mut lines, mut area) = (Vec::new(), Vec::new(), 0.0);
    if !spec.is_active() {
        cache.clear();
        return (tris, lines, area);
    }
    let cap_col = linear_unmul(theme.viewport.section_cap, 1.0);
    let line_col = linear_unmul(theme.viewport.section_hatch, 1.0);
    let ids: Vec<u64> = scene.bodies.iter().map(|b| b.id).collect();
    cache.retain(&ids);
    for b in scene.bodies.iter().filter(|b| b.visible && b.opacity > 0.999) {
        let caps = cache.get(b.id, scene.revision, &b.mesh, spec);
        let diag = b.mesh.bbox().diagonal();
        for cap in caps.iter() {
            area += cap.area;
            let n = f3(spec.planes[cap.plane].normal);
            for t in &cap.triangles {
                tris.extend(t.iter().map(|p| MeshVertex { pos: f3(*p), normal: n, color: cap_col }));
            }
            let bounds = SectionSpec { planes: spec.cap_bounds(cap.plane), mode: SectionMode::KeepInside };
            for l in &cap.loops {
                let mut closed = l.clone();
                closed.push(l[0]);
                for piece in clip_polyline(&closed, &bounds) {
                    quads::polyline(&mut lines, &piece, line_col, 1.6, EDGE_BIAS);
                }
            }
            if hatch {
                let spacing = (diag / 60.0).max(0.2);
                for s in hatch_lines(cap, spec, spacing) {
                    quads::segment(&mut lines, s[0], s[1], line_col, 1.0, EDGE_BIAS);
                }
            }
        }
    }
    (tris, lines, area)
}
