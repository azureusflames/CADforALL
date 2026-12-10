//! `render_view`: PNG snapshot of the model (flat shaded + edges) from a
//! standard view, rendered on the CPU so multimodal local models can look
//! at results without a GPU or window.

pub mod camera;
pub mod cosmetic;
pub mod png;
pub mod raster;

use crate::engine::Ctx;
use crate::protocol::command::RenderView;
use crate::protocol::{CmdError, CmdResult};
use cad_core::DVec3;
use camera::{parse_view, ViewFrame};
use raster::{Canvas, Rgb, SPt};
use serde_json::{json, Value};

const SS: usize = 2;
const PALETTE: [Rgb; 6] = [[150, 175, 215], [215, 180, 140], [150, 205, 165], [205, 160, 200], [210, 205, 140], [140, 200, 210]];
const HIGHLIGHT: Rgb = [255, 140, 0];
const EDGE: Rgb = [35, 40, 50];
const SKETCH: Rgb = [30, 90, 230];

/// Everything to draw, in world coordinates.
#[derive(Default)]
pub struct Scene {
    pub tris: Vec<([DVec3; 3], Rgb)>,
    /// (polyline, colour, width in output pixels, always on top)
    pub lines: Vec<(Vec<DVec3>, Rgb, f64, bool)>,
}

fn shade(c: Rgb, k: f64) -> Rgb {
    c.map(|v| (v as f64 * k).clamp(0.0, 255.0) as u8)
}

/// Render `scene` to RGB pixels. Returns (pixels, pixels per model unit).
pub fn render(scene: &Scene, view: &ViewFrame, w: usize, h: usize) -> (Vec<u8>, f64) {
    let (cw, ch) = (w * SS, h * SS);
    let mut cv = Canvas::new(cw, ch, [255, 255, 255]);
    cv.gradient([250, 251, 253], [222, 228, 238]);
    let pts = scene.tris.iter().flat_map(|t| t.0).chain(scene.lines.iter().flat_map(|l| l.0.iter().copied()));
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    let mut center3 = DVec3::ZERO;
    let mut n = 0.0;
    for p in pts {
        let (x, y) = (p.dot(view.right), p.dot(view.up));
        lo = [lo[0].min(x), lo[1].min(y)];
        hi = [hi[0].max(x), hi[1].max(y)];
        center3 += p;
        n += 1.0;
    }
    if n == 0.0 {
        return (cv.downsample(SS).2, 0.0);
    }
    let size = [(hi[0] - lo[0]).max(1e-6), (hi[1] - lo[1]).max(1e-6)];
    let scale = (cw as f64 * 0.86 / size[0]).min(ch as f64 * 0.86 / size[1]);
    let mid = [(hi[0] + lo[0]) * 0.5, (hi[1] + lo[1]) * 0.5];
    let diag = (size[0] * size[0] + size[1] * size[1]).sqrt();
    let proj = |p: DVec3| SPt {
        x: cw as f64 * 0.5 + (p.dot(view.right) - mid[0]) * scale,
        y: ch as f64 * 0.5 - (p.dot(view.up) - mid[1]) * scale,
        z: p.dot(view.dir) * scale,
    };
    let light = (view.dir * 1.0 + view.up * 0.6 + view.right * 0.3).normalize();
    for (t, col) in &scene.tris {
        let nrm = (t[1] - t[0]).cross(t[2] - t[0]);
        if nrm.length() < 1e-18 {
            continue;
        }
        let nrm = nrm.normalize();
        let facing = nrm.dot(view.dir);
        let k = if facing >= 0.0 { 0.42 + 0.58 * nrm.dot(light).max(0.0) } else { 0.3 };
        cv.triangle(proj(t[0]), proj(t[1]), proj(t[2]), shade(*col, k));
    }
    let bias = diag * scale * 0.004 + 1.5;
    for (pl, col, width, top) in &scene.lines {
        for s in pl.windows(2) {
            cv.line(proj(s[0]), proj(s[1]), width * SS as f64, *col, bias, *top);
        }
    }
    draw_triad(&mut cv, view);
    (cv.downsample(SS).2, scale / SS as f64)
}

/// Small XYZ axis indicator in the lower-left corner.
fn draw_triad(cv: &mut Canvas, view: &ViewFrame) {
    let o = SPt { x: 34.0 * SS as f64, y: cv.h as f64 - 34.0 * SS as f64, z: 0.0 };
    let len = 22.0 * SS as f64;
    for (d, c) in [(DVec3::X, [220, 40, 40]), (DVec3::Y, [40, 170, 60]), (DVec3::Z, [40, 80, 230])] {
        let e = SPt { x: o.x + d.dot(view.right) * len, y: o.y - d.dot(view.up) * len, z: 0.0 };
        cv.line(o, e, 2.0 * SS as f64, c, 0.0, true);
    }
}

impl Ctx<'_> {
    fn build_scene(&self, a: &RenderView) -> CmdResult<Scene> {
        let mut sc = Scene::default();
        let (mut hf, mut he) = (Vec::new(), Vec::new());
        if let Some(h) = &a.highlight {
            if let Some(f) = h.get("faces") {
                hf = self.select_faces(f)?;
            }
            if let Some(e) = h.get("edges") {
                he = self.select_edges(e)?;
            }
        }
        for (bi, b) in self.state().bodies.iter().enumerate() {
            let base = PALETTE[bi % PALETTE.len()];
            let m = &b.solid.mesh;
            for i in 0..m.triangles.len() {
                let fid = m.face_ids.get(i).copied().unwrap_or(0) as usize;
                let tag = b.solid.faces.get(fid).map(|f| f.tag);
                let col = if tag.is_some_and(|t| hf.iter().any(|f| f.body == b.id && f.tag == t)) { HIGHLIGHT } else { base };
                sc.tris.push((m.triangle(i), col));
            }
            for e in &b.solid.edges {
                let hl = he.iter().any(|x| x.body == b.id && x.tag == e.tag);
                if hl {
                    sc.lines.push((e.points.clone(), HIGHLIGHT, 3.0, false));
                } else if a.edges {
                    sc.lines.push((e.points.clone(), EDGE, 1.2, false));
                }
            }
        }
        if a.sketches {
            for s in self.state().sketches.values() {
                for e in s.sketch.entities.values().filter(|e| !e.external) {
                    for c in s.sketch.entity_curves(e.id) {
                        let pts = c.tessellate(0.05).into_iter().map(|p| s.plane.to_world(p)).collect();
                        sc.lines.push((pts, SKETCH, if e.construction { 0.8 } else { 1.5 }, true));
                    }
                }
            }
        }
        Ok(sc)
    }

    pub fn render_view(&mut self, a: RenderView) -> CmdResult<Value> {
        let view = parse_view(a.view.as_ref())?;
        let (w, h) = (a.width.unwrap_or(800) as usize, a.height.unwrap_or(600) as usize);
        if !(16..=2048).contains(&w) || !(16..=2048).contains(&h) {
            return Err(CmdError::invalid("width and height must be between 16 and 2048 pixels"));
        }
        let mut scene = self.build_scene(&a)?;
        scene.lines.extend(cosmetic::thread_lines(self.state(), view.dir));
        let legend = match &a.overlay {
            Some(o) => Some(self.apply_overlay(&mut scene, o)?),
            None => None,
        };
        let cut_area = match &a.section {
            Some(s) => {
                let spec = self.section_spec(s)?;
                Some(self.apply_section(&mut scene, &spec))
            }
            None => None,
        };
        let (rgb, px_per_mm) = render(&scene, &view, w, h);
        let png = png::encode_rgb(w, h, &rgb).map_err(|e| CmdError::io(format!("PNG encoding failed: {e}")))?;
        let mut v = json!({
            "view": view.name,
            "width": w,
            "height": h,
            "bytes": png.len(),
            "bodies": self.state().bodies.len(),
            "pixels_per_unit": crate::engine::r6(px_per_mm * self.lu().to_mm()),
            "view_dir": self.dir(view.dir),
            "screen_right": self.dir(view.right),
            "screen_up": self.dir(view.up),
        });
        if let Some(l) = legend {
            v["legend"] = l;
        }
        if let Some(c) = cut_area {
            v["section_area"] = json!(self.area(c));
        }
        if self.state().bodies.is_empty() && !a.sketches {
            v["note"] = json!("there are no bodies to draw (pass \"sketches\": true to draw sketches)");
        }
        match &a.path {
            Some(p) => {
                let path = self.engine.path(p);
                std::fs::write(&path, &png).map_err(|e| CmdError::io(format!("cannot write {}: {e}", path.display())))?;
                v["path"] = json!(path.display().to_string());
                if a.return_base64 {
                    v["png_base64"] = json!(png::base64(&png));
                }
            }
            None => v["png_base64"] = json!(png::base64(&png)),
        }
        Ok(v)
    }
}
