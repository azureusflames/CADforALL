//! Mirror: pick the mirror line, then the entities (or start with a selection).

use super::{preview_by_clone, Preview, PreviewCx, Tool, ToolCx, ToolKind};
use crate::sketch_mode::cursor::Cursor;
use crate::sketch_mode::infer::InferRequest;
use crate::sketch_mode::selection::Selection;
use cad_sketch::{ops, Sketch};

pub struct MirrorTool {
    items: Vec<u64>,
    axis: Option<u64>,
}

impl MirrorTool {
    pub fn new(sel: &Selection) -> Self {
        MirrorTool { items: sel.entities.clone(), axis: None }
    }
}

impl Tool for MirrorTool {
    fn kind(&self) -> ToolKind {
        ToolKind::Mirror
    }
    fn hint(&self) -> String {
        if self.axis.is_none() { "Click the mirror line".into() } else { "Click entities to mirror (Esc when done)".into() }
    }
    fn inference(&self) -> Option<InferRequest> {
        None
    }
    fn click(&mut self, cx: &mut ToolCx, c: &Cursor) {
        let Some(e) = c.entity() else { return };
        let Some(axis) = self.axis else {
            if !cx.sk.geometry(e).is_some_and(|g| g.is_line()) {
                cx.status = Some("The mirror axis must be a line".into());
                return;
            }
            self.axis = Some(e);
            let items: Vec<u64> = std::mem::take(&mut self.items).into_iter().filter(|i| *i != e).collect();
            if !items.is_empty() {
                match ops::mirror(cx.sk, &items, e) {
                    Ok(_) => cx.mark(),
                    Err(err) => cx.fail("Mirror", err),
                }
                cx.sel.clear();
            }
            return;
        };
        if e == axis {
            return;
        }
        match ops::mirror(cx.sk, &[e], axis) {
            Ok(_) => cx.mark(),
            Err(err) => cx.fail("Mirror", err),
        }
    }
    fn preview(&self, sk: &Sketch, c: &Cursor, p: &PreviewCx, out: &mut Preview) {
        if let (Some(axis), Some(e)) = (self.axis, c.entity())
            && e != axis
        {
            preview_by_clone(sk, false, p.pixel_size, out, |s| ops::mirror(s, &[e], axis));
        }
    }
    fn escape(&mut self, _cx: &mut ToolCx) -> bool {
        self.items.clear();
        self.axis.take().is_some()
    }
    fn picked(&self) -> Vec<u64> {
        self.axis.into_iter().chain(self.items.iter().copied()).collect()
    }
}
