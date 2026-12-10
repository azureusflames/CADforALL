//! Point tool.

use super::{Tool, ToolCx, ToolKind};
use crate::sketch_mode::cursor::Cursor;

pub struct PointTool;

impl Tool for PointTool {
    fn kind(&self) -> ToolKind {
        ToolKind::Point
    }
    fn hint(&self) -> String {
        "Click to place points".into()
    }
    fn click(&mut self, cx: &mut ToolCx, c: &Cursor) {
        cx.point_at(c);
    }
}
