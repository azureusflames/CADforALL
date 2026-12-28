//! The drawing document and view computation.

use crate::annotation::{Annotation, AnnotationKind, DimStyle};
use crate::geometry::{feature_edges_from_mesh, EdgeKind, FeatureEdge, HatchRegion, MeshAdjacency, SourceBody, ViewGeometry};
use crate::hlr::{self, HlrOptions, HlrScene};
use crate::section::{clip_edges, clip_threads, cut_mesh};
use crate::sheet::Sheet;
use crate::title_block::TitleBlock;
use crate::view::*;
use crate::DrawingError;
use cad_core::{BBox3, DMat4, DVec2, DVec3};
use cad_mesh::Mesh;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Dihedral angle below which a face-id boundary counts as a tangent edge.
const TANGENT_ANGLE: f64 = 0.05;
/// Crease angle inside one face id treated as a sharp edge.
const CREASE_ANGLE: f64 = 0.7;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Drawing {
    pub sheet: Sheet,
    pub title_block: TitleBlock,
    pub projection: ProjectionAngle,
    pub views: Vec<View>,
    pub annotations: Vec<Annotation>,
    pub dim_style: DimStyle,
    /// Next id handed out by the `add_*` helpers.
    pub next_id: u64,
}

impl Drawing {
    pub fn new(sheet: Sheet) -> Self {
        Drawing { sheet, next_id: 1, ..Default::default() }
    }

    fn alloc(&mut self) -> u64 {
        self.next_id = self.next_id.max(1);
        self.next_id += 1;
        self.next_id - 1
    }

    pub fn add_view(&mut self, kind: ViewKind, position: DVec2, scale: f64) -> ViewId {
        let id = ViewId(self.alloc());
        self.views.push(View::new(id, kind, position, scale));
        id
    }

    pub fn add_base_view(&mut self, orientation: ViewOrientation, position: DVec2, scale: f64) -> ViewId {
        self.add_view(ViewKind::Base { orientation }, position, scale)
    }

    /// Projected view; inherits the parent's scale.
    pub fn add_projected_view(&mut self, parent: ViewId, side: Side, position: DVec2) -> Result<ViewId, DrawingError> {
        let scale = self.view(parent)?.scale;
        Ok(self.add_view(ViewKind::Projected { parent, side }, position, scale))
    }

    /// Section view labelled `label` (e.g. "A"); inherits the parent's scale.
    pub fn add_section_view(&mut self, parent: ViewId, line: [DVec2; 2], position: DVec2, label: &str) -> Result<ViewId, DrawingError> {
        let scale = self.view(parent)?.scale;
        let id = self.add_view(ViewKind::Section { parent, line, hatch: HatchPattern::default() }, position, scale);
        self.view_mut(id)?.label = label.to_string();
        Ok(id)
    }

    pub fn add_detail_view(&mut self, parent: ViewId, center: DVec2, radius: f64, position: DVec2, scale: f64, label: &str) -> Result<ViewId, DrawingError> {
        self.view(parent)?;
        let id = self.add_view(ViewKind::Detail { parent, center, radius }, position, scale);
        self.view_mut(id)?.label = label.to_string();
        Ok(id)
    }

    pub fn add_annotation(&mut self, view: Option<ViewId>, kind: AnnotationKind) -> u64 {
        let id = self.alloc();
        self.annotations.push(Annotation { id, view, kind });
        id
    }

    pub fn view(&self, id: ViewId) -> Result<&View, DrawingError> {
        self.views.iter().find(|v| v.id == id).ok_or(DrawingError::UnknownView(id))
    }
    pub fn view_mut(&mut self, id: ViewId) -> Result<&mut View, DrawingError> {
        self.views.iter_mut().find(|v| v.id == id).ok_or(DrawingError::UnknownView(id))
    }

    /// Orthographic frame of a view (resolving the parent chain).
    pub fn view_frame(&self, id: ViewId) -> Result<ViewFrame, DrawingError> {
        self.frame_rec(id, 0)
    }

    fn frame_rec(&self, id: ViewId, depth: usize) -> Result<ViewFrame, DrawingError> {
        if depth > self.views.len() {
            return Err(DrawingError::CyclicParent(id));
        }
        let v = self.view(id)?;
        Ok(match &v.kind {
            ViewKind::Base { orientation } => orientation.frame(),
            ViewKind::Projected { parent, side } => projected_frame(&self.frame_rec(*parent, depth + 1)?, *side, self.projection),
            ViewKind::Detail { parent, .. } => self.frame_rec(*parent, depth + 1)?,
            ViewKind::Section { parent, line, .. } => {
                let pf = self.frame_rec(*parent, depth + 1)?;
                let (_, n) = section_plane(&pf, *line, DVec3::ZERO).ok_or_else(|| DrawingError::InvalidView("degenerate section line".into()))?;
                section_frame(&pf, n)
            }
            ViewKind::Auxiliary { parent, line } => auxiliary_frame(&self.frame_rec(*parent, depth + 1)?, *line)
                .ok_or_else(|| DrawingError::InvalidView("degenerate auxiliary line".into()))?,
        })
    }

    /// Compute the 2D geometry of a view from the given bodies.
    pub fn compute_view(&self, id: ViewId, bodies: &[SourceBody]) -> Result<ViewGeometry, DrawingError> {
        let scene = prepare_scene(bodies);
        self.compute_rec(id, &scene, 0)
    }

    /// Compute every view.
    pub fn compute_all(&self, bodies: &[SourceBody]) -> Result<HashMap<ViewId, ViewGeometry>, DrawingError> {
        let scene = prepare_scene(bodies);
        self.views.iter().map(|v| Ok((v.id, self.compute_rec(v.id, &scene, 0)?))).collect()
    }

    /// Compute all views and render the sheet.
    pub fn render(&self, bodies: &[SourceBody]) -> Result<crate::render::SheetGraphics, DrawingError> {
        Ok(crate::render::render_drawing(self, &self.compute_all(bodies)?))
    }
    pub fn to_svg(&self, bodies: &[SourceBody]) -> Result<String, DrawingError> {
        Ok(crate::export::to_svg(&self.render(bodies)?))
    }
    pub fn to_dxf(&self, bodies: &[SourceBody]) -> Result<String, DrawingError> {
        Ok(crate::export::to_dxf(&self.render(bodies)?))
    }
    pub fn to_pdf(&self, bodies: &[SourceBody]) -> Result<Vec<u8>, DrawingError> {
        Ok(crate::export::to_pdf(&self.render(bodies)?))
    }

    fn compute_rec(&self, id: ViewId, scene: &Prepared, depth: usize) -> Result<ViewGeometry, DrawingError> {
        if depth > self.views.len() {
            return Err(DrawingError::CyclicParent(id));
        }
        let v = self.view(id)?;
        let opts = HlrOptions { show_hidden: v.show_hidden, show_tangent: v.show_tangent, silhouettes: true };
        match &v.kind {
            ViewKind::Detail { parent, center, radius } => {
                Ok(crate::detail::crop(&self.compute_rec(*parent, scene, depth + 1)?, *center, *radius))
            }
            ViewKind::Section { parent, line, hatch } => {
                let pf = self.view_frame(*parent)?;
                let (origin, n) = section_plane(&pf, *line, scene.anchor).ok_or_else(|| DrawingError::InvalidView("degenerate section line".into()))?;
                let frame = section_frame(&pf, n);
                let cut = cut_mesh(&scene.hlr.mesh, origin, n);
                let mut edges = clip_edges(&scene.hlr.edges, origin, n);
                for l in &cut.loops {
                    let mut pts = l.clone();
                    pts.push(l[0]);
                    edges.push(FeatureEdge { points: pts, kind: EdgeKind::Sharp });
                }
                let caps = if cut.loops.is_empty() { Vec::new() } else { vec![cut.loops.clone()] };
                let threads = clip_threads(&scene.hlr.threads, origin, n);
                let cut_scene = HlrScene { mesh: cut.kept, edges, caps, threads };
                let mut g = hlr::compute(&cut_scene, &frame, scene.anchor, &opts);
                if !cut.loops.is_empty() {
                    let loops = cut.loops.iter().map(|l| l.iter().map(|p| frame.project(*p, scene.anchor)).collect()).collect();
                    g.section_hatch_regions.push(HatchRegion { loops, pattern: *hatch });
                }
                Ok(g)
            }
            _ => Ok(hlr::compute(&scene.hlr, &self.view_frame(id)?, scene.anchor, &opts)),
        }
    }
}

/// Bodies merged into world space, plus the common 2D anchor (bbox center).
struct Prepared {
    hlr: HlrScene,
    anchor: DVec3,
}

fn transform_mesh(m: &Mesh, t: &DMat4) -> Mesh {
    let mut out = Mesh { positions: m.positions.iter().map(|p| t.transform_point3(*p)).collect(), triangles: m.triangles.clone(), face_ids: m.face_ids.clone() };
    if t.determinant() < 0.0 {
        out.triangles.iter_mut().for_each(|t| t.swap(1, 2));
    }
    out
}

fn append_mesh(dst: &mut Mesh, src: &Mesh) {
    let off = dst.positions.len() as u32;
    dst.positions.extend_from_slice(&src.positions);
    dst.triangles.extend(src.triangles.iter().map(|t| t.map(|i| i + off)));
    let n = src.triangles.len();
    dst.face_ids.extend((0..n).map(|i| src.face_ids.get(i).copied().unwrap_or(0)));
}

fn prepare_scene(bodies: &[SourceBody]) -> Prepared {
    let mut hlr = HlrScene::default();
    for b in bodies {
        let edges = match &b.edges {
            Some(e) => e.clone(),
            None => feature_edges_from_mesh(&b.mesh, &MeshAdjacency::new(&b.mesh), TANGENT_ANGLE, CREASE_ANGLE),
        };
        hlr.edges.extend(edges.into_iter().map(|e| FeatureEdge { points: e.points.iter().map(|p| b.transform.transform_point3(*p)).collect(), kind: e.kind }));
        append_mesh(&mut hlr.mesh, &transform_mesh(&b.mesh, &b.transform));
        let t = &b.transform;
        hlr.threads.extend(b.threads.iter().map(|m| crate::geometry::ThreadMark { origin: t.transform_point3(m.origin), dir: t.transform_vector3(m.dir).normalize(), ..*m }));
    }
    let bb = BBox3::from_points(hlr.mesh.positions.iter().copied());
    let anchor = if bb.is_empty() { DVec3::ZERO } else { bb.center() };
    Prepared { hlr, anchor }
}
