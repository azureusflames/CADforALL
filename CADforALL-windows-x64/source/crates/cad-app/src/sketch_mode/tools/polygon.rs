//! Regular polygon (inscribed / circumscribed) around a centre.

use super::{option_field, preview_by_clone, Preview, PreviewCx, Tool, ToolCx, ToolKind};
use crate::sketch_mode::cursor::Cursor;
use crate::sketch_mode::infer::apply_snaps;
use cad_core::DVec2;
use cad_sketch::infer::Snap;
use cad_sketch::{ops, Geometry, Sketch};

pub struct PolygonTool {
    pub sides: usize,
    pub inscribed: bool,
    center: Option<(DVec2, Vec<Snap>)>,
    sides_text: String,
}

impl Default for PolygonTool {
    fn default() -> Self {
        PolygonTool { sides: 6, inscribed: true, center: None, sides_text: "6".into() }
    }
}

impl Tool for PolygonTool {
    fn kind(&self) -> ToolKind {
        ToolKind::Polygon
    }
    fn hint(&self) -> String {
        if self.center.is_some() { "Click to set the size and rotation".into() } else { "Click the polygon center".into() }
    }
    fn click(&mut self, cx: &mut ToolCx, c: &Cursor) {
        let Some((ctr, snaps)) = self.center.take() else {
            self.center = Some((c.pos, c.snaps.clone()));
            return;
        };
        if (c.pos - ctr).length() <= c.tol * 0.5 {
            self.center = Some((ctr, snaps));
            return;
        }
        match ops::polygon(cx.sk, ctr, c.pos, self.sides, self.inscribed) {
            Ok(ids) => {
                cx.flag_all(&ids.lines);
                if let Some(Geometry::Circle { center, .. }) = cx.sk.geometry(ids.circumcircle).cloned() {
                    apply_snaps(cx.sk, &snaps, center, None);
                }
                cx.mark();
            }
            Err(e) => cx.fail("Polygon", e),
        }
    }
    fn preview(&self, sk: &Sketch, c: &Cursor, p: &PreviewCx, out: &mut Preview) {
        if let Some((ctr, _)) = &self.center {
            preview_by_clone(sk, p.construction, p.pixel_size, out, |s| ops::polygon(s, *ctr, c.pos, self.sides, self.inscribed));
        }
    }
    fn escape(&mut self, _cx: &mut ToolCx) -> bool {
        self.center.take().is_some()
    }
    fn options_ui(&mut self, ui: &mut egui::Ui, _cx: &mut ToolCx) -> bool {
        let parsed = self.sides_text.trim().parse::<usize>().ok().filter(|n| (3..=64).contains(n));
        let valid = parsed.map(|_| ()).ok_or_else(|| "3 to 64 sides".to_string());
        let mut changed = option_field(ui, "Sides", &mut self.sides_text, valid);
        if let Some(n) = self.sides_text.trim().parse::<usize>().ok().filter(|n| (3..=64).contains(n)) {
            self.sides = n;
        }
        changed |= ui.radio_value(&mut self.inscribed, true, "Inscribed (click a vertex)").changed();
        changed |= ui.radio_value(&mut self.inscribed, false, "Circumscribed (click an edge midpoint)").changed();
        changed
    }
}
