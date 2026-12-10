//! Sketch fillet / chamfer: click a corner where two lines meet.

use super::{option_field, preview_by_clone, Preview, PreviewCx, Tool, ToolCx, ToolKind};
use crate::sketch_mode::cursor::Cursor;
use crate::sketch_mode::dim_value::parse_length;
use crate::sketch_mode::infer::InferRequest;
use cad_core::DVec2;
use cad_sketch::{ops, Sketch};

pub struct CornerTool {
    chamfer: bool,
    text: String,
    value: f64,
}

impl CornerTool {
    pub fn new(chamfer: bool) -> Self {
        CornerTool { chamfer, text: "2".into(), value: 2.0 }
    }

    /// Corner point under the cursor: a hit point, else the line end point nearest the cursor.
    fn corner(sk: &Sketch, c: &Cursor) -> Option<u64> {
        if let Some(p) = c.entity().filter(|e| sk.point_pos(*e).is_some()) {
            return ops::find_corner(sk, p).ok().map(|_| p);
        }
        let near = |p: DVec2| (p - c.raw).length();
        sk.entities
            .values()
            .filter_map(|e| sk.point_pos(e.id).map(|p| (e.id, near(p))))
            .filter(|(_, d)| *d <= c.tol * 3.0)
            .filter(|(id, _)| ops::find_corner(sk, *id).is_ok())
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|x| x.0)
    }

    fn apply(&self, sk: &mut Sketch, p: u64) -> cad_sketch::SketchResult<u64> {
        if self.chamfer { ops::chamfer(sk, p, self.value, self.value) } else { ops::fillet(sk, p, self.value) }
    }
}

impl Tool for CornerTool {
    fn kind(&self) -> ToolKind {
        if self.chamfer { ToolKind::Chamfer } else { ToolKind::Fillet }
    }
    fn hint(&self) -> String {
        "Click a corner where two lines meet".into()
    }
    fn inference(&self) -> Option<InferRequest> {
        None
    }
    fn click(&mut self, cx: &mut ToolCx, c: &Cursor) {
        let Some(p) = Self::corner(cx.sk, c) else {
            cx.status = Some("No corner of two lines here".into());
            return;
        };
        match self.apply(cx.sk, p) {
            Ok(id) => {
                cx.flag(id);
                cx.mark();
            }
            Err(e) => cx.fail(self.kind().label(), e),
        }
    }
    fn preview(&self, sk: &Sketch, c: &Cursor, p: &PreviewCx, out: &mut Preview) {
        if let Some(pt) = Self::corner(sk, c) {
            preview_by_clone(sk, false, p.pixel_size, out, |s| self.apply(s, pt));
        }
    }
    fn options_ui(&mut self, ui: &mut egui::Ui, cx: &mut ToolCx) -> bool {
        let parsed = parse_length(&self.text, cx.units, cx.vars).and_then(|v| if v > 0.0 { Ok(v) } else { Err("must be positive".into()) });
        let label = if self.chamfer { "Distance" } else { "Radius" };
        let changed = option_field(ui, label, &mut self.text, parsed.clone().map(|_| ()));
        if let Ok(v) = parse_length(&self.text, cx.units, cx.vars)
            && v > 0.0
        {
            self.value = v;
        }
        changed
    }
}
