//! Offset: pick curves (a click picks the whole connected chain, or start
//! with a selection), then click on the side to offset to. The distance
//! follows the cursor unless a fixed distance is typed in the options.

use super::{option_field, preview_by_clone, Preview, PreviewCx, Tool, ToolCx, ToolKind};
use crate::sketch_mode::cursor::Cursor;
use crate::sketch_mode::dim_value::parse_length;
use crate::sketch_mode::infer::InferRequest;
use crate::sketch_mode::selection::Selection;
use cad_core::DVec2;
use cad_sketch::geom::{closest_point, tangent_at};
use cad_sketch::{ops, Sketch};

pub struct OffsetTool {
    items: Vec<u64>,
    text: String,
    fixed: Option<f64>,
}

fn offsettable(sk: &Sketch, id: u64) -> bool {
    sk.entities.get(&id).is_some_and(|e| (e.geom.is_line() || e.geom.is_circular()) && !e.external)
}

/// All offsettable curves connected to `start` through shared/coincident end points.
pub fn chain(sk: &Sketch, start: u64) -> Vec<u64> {
    let mut out = vec![start];
    let mut i = 0;
    while i < out.len() {
        if let Some((a, b)) = sk.geometry(out[i]).and_then(|g| g.endpoints()) {
            for p in [a, b] {
                for (c, _) in sk.curves_at_point(p) {
                    if !out.contains(&c) && offsettable(sk, c) {
                        out.push(c);
                    }
                }
            }
        }
        i += 1;
    }
    out
}

impl OffsetTool {
    pub fn new(sel: &Selection) -> Self {
        OffsetTool { items: sel.entities.clone(), text: String::new(), fixed: None }
    }

    /// Signed offset distance for the cursor (positive = left of the first curve).
    fn distance(&self, sk: &Sketch, c: &Cursor) -> Option<f64> {
        let first = *self.items.first()?;
        let cv = sk.entity_curve(first)?;
        let cp = closest_point(&cv, c.raw);
        let t = tangent_at(&cv, cp.t);
        let n = DVec2::new(-t.y, t.x);
        let side = (c.raw - cp.point).dot(n);
        let mag = self.fixed.unwrap_or_else(|| side.abs());
        Some(if side >= 0.0 { mag } else { -mag })
    }
}

impl Tool for OffsetTool {
    fn kind(&self) -> ToolKind {
        ToolKind::Offset
    }
    fn hint(&self) -> String {
        if self.items.is_empty() { "Click a curve (its connected chain is offset)".into() } else { "Click on the side to offset to".into() }
    }
    fn inference(&self) -> Option<InferRequest> {
        None
    }
    fn click(&mut self, cx: &mut ToolCx, c: &Cursor) {
        self.items.retain(|i| offsettable(cx.sk, *i));
        if self.items.is_empty() {
            if let Some(e) = c.entity().filter(|e| offsettable(cx.sk, *e)) {
                self.items = chain(cx.sk, e);
            }
            return;
        }
        let Some(d) = self.distance(cx.sk, c).filter(|d| d.abs() > 1e-9) else { return };
        match ops::offset(cx.sk, &self.items, d) {
            Ok(ids) => {
                cx.flag_all(&ids);
                cx.mark();
                self.items.clear();
                cx.sel.clear();
            }
            Err(e) => cx.fail("Offset", e),
        }
    }
    fn preview(&self, sk: &Sketch, c: &Cursor, p: &PreviewCx, out: &mut Preview) {
        if let Some(d) = self.distance(sk, c).filter(|d| d.abs() > 1e-9) {
            preview_by_clone(sk, p.construction, p.pixel_size, out, |s| ops::offset(s, &self.items, d));
            out.label(c.raw, crate::sketch_mode::dim_value::format_dim(&cad_sketch::ConstraintKind::Length { line: 0 }, d.abs(), p.units));
        }
    }
    fn escape(&mut self, _cx: &mut ToolCx) -> bool {
        !std::mem::take(&mut self.items).is_empty()
    }
    fn picked(&self) -> Vec<u64> {
        self.items.clone()
    }
    fn options_ui(&mut self, ui: &mut egui::Ui, cx: &mut ToolCx) -> bool {
        let res = if self.text.trim().is_empty() { Ok(()) } else { parse_length(&self.text, cx.units, cx.vars).map(|_| ()) };
        let changed = option_field(ui, "Distance (empty = follow cursor)", &mut self.text, res);
        self.fixed = if self.text.trim().is_empty() { None } else { parse_length(&self.text, cx.units, cx.vars).ok().map(f64::abs) };
        changed
    }
}
