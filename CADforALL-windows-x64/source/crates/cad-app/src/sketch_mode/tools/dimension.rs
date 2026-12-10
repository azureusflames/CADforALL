//! Dimension tool: click one entity (length / radius / diameter) or two
//! (distance / angle), move the mouse to place the text, click to place, then
//! type a value or expression in the inline field.

use super::{Preview, PreviewCx, Tool, ToolCx, ToolKind};
use crate::scene::DecorRole;
use crate::sketch_mode::cursor::Cursor;
use crate::sketch_mode::dim_kind::{candidate, valid_pair};
use crate::sketch_mode::dim_value::{format_dim, initial_expr};
use crate::sketch_mode::infer::InferRequest;
use crate::sketch_mode::measure::measure;
use crate::sketch_mode::overlay::dims::layout;
use cad_core::DVec2;
use cad_sketch::{ConstraintKind, Sketch, SolveStatus};

#[derive(Default)]
pub struct DimensionTool {
    first: Option<u64>,
    second: Option<u64>,
}

/// Create a dimension of `kind` at its current value with text at `label`.
/// Returns (constraint id, driven) — dimensions that would over-constrain the
/// sketch are added as driven (reference) dimensions.
pub fn place_dimension(sk: &mut Sketch, kind: ConstraintKind, label: DVec2, units: &crate::settings::units::UnitSettings) -> Option<(u64, bool)> {
    let value = measure(sk, &kind)?;
    let expr = initial_expr(&kind, value, units);
    let id = sk.add_dimension_expr(kind, &expr, value);
    let report = cad_sketch::analyze(sk);
    let conflict = match &report.status {
        SolveStatus::OverConstrained { conflicting } => conflicting.contains(&id),
        _ => false,
    };
    let driven = conflict || report.redundant.contains(&id);
    if let Some(d) = sk.constraints.get_mut(&id).and_then(|c| c.dimension.as_mut()) {
        d.label = Some(label);
        if driven {
            d.driven = true;
            d.expr.clear();
        }
    }
    Some((id, driven))
}

impl DimensionTool {
    fn reset(&mut self) -> bool {
        let had = self.first.is_some();
        self.first = None;
        self.second = None;
        had
    }

    fn pickable(sk: &Sketch, e: u64) -> bool {
        sk.geometry(e).is_some()
    }
}

impl Tool for DimensionTool {
    fn kind(&self) -> ToolKind {
        ToolKind::Dimension
    }
    fn hint(&self) -> String {
        match (self.first, self.second) {
            (None, _) => "Click an entity to dimension".into(),
            (Some(_), None) => "Click a second entity, or click empty space to place".into(),
            _ => "Click to place the dimension".into(),
        }
    }
    fn inference(&self) -> Option<InferRequest> {
        None
    }
    fn click(&mut self, cx: &mut ToolCx, c: &Cursor) {
        if let Some(e) = c.entity().filter(|e| Self::pickable(cx.sk, *e)) {
            match (self.first, self.second) {
                (None, _) => {
                    self.first = Some(e);
                    return;
                }
                (Some(a), None) if valid_pair(cx.sk, a, e) => {
                    self.second = Some(e);
                    return;
                }
                _ => {}
            }
        }
        let Some(a) = self.first else { return };
        let Some(kind) = candidate(cx.sk, a, self.second, c.raw) else {
            cx.status = Some("Pick a second entity for this dimension".into());
            return;
        };
        match place_dimension(cx.sk, kind, c.raw, cx.units) {
            Some((id, driven)) => {
                cx.mark();
                if driven {
                    cx.status = Some("Dimension would over-constrain the sketch: added as driven (reference)".into());
                } else {
                    cx.edit_dim = Some(id);
                }
            }
            None => cx.status = Some("Cannot dimension these entities".into()),
        }
        self.reset();
    }
    fn preview(&self, sk: &Sketch, c: &Cursor, p: &PreviewCx, out: &mut Preview) {
        let Some(a) = self.first else { return };
        let Some(kind) = candidate(sk, a, self.second, c.raw) else { return };
        if let Some(l) = layout(sk, &kind, c.raw, p.pixel_size) {
            for [s, e] in l.lines {
                out.line(vec![s, e], DecorRole::Preview, false);
            }
        }
        if let Some(v) = measure(sk, &kind) {
            out.label(c.raw, format_dim(&kind, v, p.units));
        }
    }
    fn escape(&mut self, _cx: &mut ToolCx) -> bool {
        self.reset()
    }
    fn picked(&self) -> Vec<u64> {
        self.first.into_iter().chain(self.second).collect()
    }
}
