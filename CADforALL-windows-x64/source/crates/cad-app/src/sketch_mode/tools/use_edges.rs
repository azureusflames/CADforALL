//! Use (project): click projected model edges to add them as fixed sketch geometry.

use super::{Preview, PreviewCx, Tool, ToolCx, ToolKind};
use crate::sketch_mode::cursor::Cursor;
use crate::sketch_mode::infer::InferRequest;
use cad_sketch::Sketch;

pub struct UseTool;

impl Tool for UseTool {
    fn kind(&self) -> ToolKind {
        ToolKind::UseEdges
    }
    fn hint(&self) -> String {
        "Click model edges to use them in the sketch".into()
    }
    fn inference(&self) -> Option<InferRequest> {
        None
    }
    fn click(&mut self, cx: &mut ToolCx, c: &Cursor) {
        let Some(src) = c.external else {
            cx.status = Some("No model edge here".into());
            return;
        };
        if cx.ext.materialize(cx.sk, src).is_some() {
            cx.mark();
        }
    }
    fn preview(&self, _sk: &Sketch, c: &Cursor, _p: &PreviewCx, out: &mut Preview) {
        out.external = c.external;
    }
}
