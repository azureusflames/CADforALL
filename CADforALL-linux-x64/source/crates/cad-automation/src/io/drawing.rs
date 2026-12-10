//! Drawing export (.pdf / .dxf / .svg): an existing drawing tab, or an
//! automatic A3 sheet with front, top, right and isometric views.

use crate::engine::Ctx;
use crate::protocol::args::BodyRef;
use crate::protocol::{CmdError, CmdResult};
use cad_core::{BBox3, DVec2};
use cad_drawing::{Drawing, Side, SourceBody, ViewOrientation};
use serde_json::{json, Value};
use std::path::Path;

const SCALES: [f64; 13] = [20.0, 10.0, 5.0, 4.0, 2.0, 1.0, 0.5, 0.25, 0.2, 0.1, 0.05, 0.02, 0.01];

/// A front/top/right/iso sheet sized to fit `bb`.
pub fn auto_drawing(bb: &BBox3, title: &str) -> Drawing {
    let mut d = Drawing::new(Default::default());
    d.title_block.title = title.to_string();
    let (w, h) = d.sheet.dimensions();
    let s = bb.size();
    // Two columns / two rows of views; leave room for the title block.
    let cell = DVec2::new(w * 0.4, (h - 60.0) * 0.45);
    let need = DVec2::new(s.x + s.y, s.z + s.y).max(DVec2::splat(1e-6));
    let fit = (cell.x * 2.0 / need.x / 1.3).min(cell.y * 2.0 / need.y / 1.3);
    let scale = SCALES.iter().copied().find(|k| *k <= fit).unwrap_or(0.01);
    let front_pos = DVec2::new(w * 0.27, h * 0.38);
    let front = d.add_base_view(ViewOrientation::Front, front_pos, scale);
    let gap = 15.0;
    let _ = d.add_projected_view(front, Side::Above, front_pos + DVec2::new(0.0, (s.z + s.y) * 0.5 * scale + gap));
    let _ = d.add_projected_view(front, Side::Right, front_pos + DVec2::new((s.x + s.y) * 0.5 * scale + gap, 0.0));
    d.add_base_view(ViewOrientation::Isometric, DVec2::new(w * 0.75, h * 0.68), scale * 0.8);
    d
}

fn write_title(d: &mut Drawing, name: &str) {
    if d.title_block.title.is_empty() {
        d.title_block.title = name.to_string();
    }
}

impl Ctx<'_> {
    pub fn export_drawing(&self, p: &Path, name: Option<&str>, bodies: Option<&Vec<BodyRef>>) -> CmdResult<Value> {
        let ids = self.bodies_or_all(bodies)?;
        let st = self.state();
        let sources: Vec<SourceBody> = ids.iter().map(|id| st.drawing_source(*id).expect("resolved")).collect();
        let docname = self.session.doc.name.clone();
        let (mut drawing, which) = match name {
            Some(n) => {
                let item = self.session.doc.drawings.iter().find(|d| d.name.eq_ignore_ascii_case(n)).ok_or_else(|| {
                    let names: Vec<&str> = self.session.doc.drawings.iter().map(|d| d.name.as_str()).collect();
                    CmdError::not_found(format!("no drawing named \"{n}\"")).with_hint(if names.is_empty() { "the document has no drawings; omit \"drawing\" for an automatic sheet".into() } else { format!("drawings: {}", names.join(", ")) })
                })?;
                (item.drawing.clone(), item.name.clone())
            }
            None => {
                let mut bb = BBox3::EMPTY;
                for id in &ids {
                    bb = bb.union(&st.body(*id).expect("resolved").solid.bbox());
                }
                (auto_drawing(&bb, &docname), "automatic 4-view sheet".to_string())
            }
        };
        write_title(&mut drawing, &docname);
        let e = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        let err = |e: cad_drawing::DrawingError| CmdError::invalid(format!("drawing failed: {e}"));
        let io = |e: std::io::Error| CmdError::io(e.to_string());
        match e.as_str() {
            "pdf" => std::fs::write(p, drawing.to_pdf(&sources).map_err(err)?).map_err(io)?,
            "svg" => std::fs::write(p, drawing.to_svg(&sources).map_err(err)?).map_err(io)?,
            _ => std::fs::write(p, drawing.to_dxf(&sources).map_err(err)?).map_err(io)?,
        }
        let bytes = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        Ok(json!({"path": p.display().to_string(), "format": e, "content": which, "views": drawing.views.len(), "bytes": bytes}))
    }
}
