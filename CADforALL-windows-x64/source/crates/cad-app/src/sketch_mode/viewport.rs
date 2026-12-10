//! Viewport input: hover, inference, clicks, drags.

use super::api::{SketchEvent, SketchHit, ViewportInput};
use super::cursor::Cursor;
use super::editor::SketchEditor;
use super::external::TempRef;
use super::infer::{infer, resolve_cursor, snapped_position};
use cad_core::DVec2;
use std::collections::BTreeMap;

/// Pick / snap radius in pixels.
pub const PICK_PX: f64 = 7.0;

impl SketchEditor {
    pub fn handle_viewport(&mut self, input: &ViewportInput) -> Vec<SketchEvent> {
        let mut ev = std::mem::take(&mut self.pending);
        if input.pixel_size > 0.0 && input.pixel_size.is_finite() {
            self.pixel_size = input.pixel_size;
        }
        if self.edit.is_some() && !input.keys_typed.is_empty() {
            ev.extend(self.type_keys(&input.keys_typed));
        }
        let Some(raw) = input.cursor_plane else {
            self.hover = None;
            self.cursor = None;
            if input.primary_released {
                ev.extend(self.release(false));
            }
            return ev;
        };
        let additive = input.modifiers.shift || input.modifiers.ctrl || input.modifiers.command;
        let (mut cursor, map) = self.make_cursor(raw, input);
        self.hover = cursor.hit;
        if input.primary_pressed {
            self.press(raw, cursor.hit);
        }
        if input.dragging {
            ev.extend(self.drag_to(raw));
        }
        if input.double_clicked {
            ev.extend(self.on_double_click(&mut cursor, &map));
        } else if input.primary_clicked {
            ev.extend(self.on_click(&mut cursor, &map, additive));
        }
        if input.primary_released {
            ev.extend(self.release(additive));
        }
        self.cursor = Some(cursor);
        ev
    }

    /// Hover + inference for the cursor at `raw`.
    pub(super) fn make_cursor(&self, raw: DVec2, input: &ViewportInput) -> (Cursor, BTreeMap<u64, TempRef>) {
        let tol = PICK_PX * self.pixel_size;
        let own = self.pick(raw, tol);
        let host = input.hovered_sketch_item.filter(|h| match h {
            SketchHit::Entity(e) => self.sketch.entities.contains_key(e),
            SketchHit::Dimension(c) | SketchHit::Constraint(c) => self.sketch.constraints.contains_key(c),
        });
        let hit = match own {
            Some(SketchHit::Constraint(_)) => own,
            _ => host.or(own),
        };
        let mut c = Cursor {
            raw,
            pos: raw,
            snaps: vec![],
            hit,
            external: self.ext.nearest(raw, tol),
            tol,
            shift: input.modifiers.shift,
            ctrl: input.modifiers.ctrl || input.modifiers.command,
        };
        let mut map = BTreeMap::new();
        let dragging = !matches!(self.gesture, super::gesture::Gesture::Idle | super::gesture::Gesture::Pressed { .. });
        if let Some(req) = self.tool.as_ref().and_then(|t| t.inference())
            && !c.shift
            && !dragging
        {
            let (snaps, m) = infer(&self.sketch, &self.ext, raw, tol, &req);
            c.pos = snapped_position(raw, &snaps);
            c.snaps = snaps;
            map = m;
        }
        (c, map)
    }

    fn on_click(&mut self, c: &mut Cursor, map: &BTreeMap<u64, TempRef>, additive: bool) -> Vec<SketchEvent> {
        let mut ev = vec![];
        if let Some(e) = &self.edit
            && c.hit != Some(SketchHit::Dimension(e.constraint))
        {
            ev.extend(self.commit_edit());
        }
        if self.tool.is_some() {
            let mut cur = c.clone();
            ev.extend(self.with_tool(|t, cx| {
                let n = cx.sk.next_id;
                resolve_cursor(cx.sk, cx.ext, map, &mut cur);
                if cx.sk.next_id != n {
                    cx.mark();
                }
                t.click(cx, &cur);
            }));
            *c = cur;
            return ev;
        }
        match c.hit {
            // Onshape-like: clicking accumulates / toggles the selection
            Some(h) => self.sel.toggle(h),
            None if !additive => self.sel.clear(),
            None => {}
        }
        ev.extend(self.refresh_status());
        ev
    }

    fn on_double_click(&mut self, c: &mut Cursor, map: &BTreeMap<u64, TempRef>) -> Vec<SketchEvent> {
        if self.tool.is_some() {
            let mut cur = c.clone();
            let ev = self.with_tool(|t, cx| {
                let n = cx.sk.next_id;
                resolve_cursor(cx.sk, cx.ext, map, &mut cur);
                if cx.sk.next_id != n {
                    cx.mark();
                }
                t.double_click(cx, &cur);
            });
            *c = cur;
            return ev;
        }
        match c.hit {
            Some(SketchHit::Dimension(d)) => {
                self.sel.clear();
                self.sel.add(SketchHit::Dimension(d));
                self.start_edit(d)
            }
            _ => vec![],
        }
    }
}
