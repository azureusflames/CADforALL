//! Press / drag / release handling in the select tool: dragging points,
//! curves, circle radii and dimension texts (solved live), and box selection.

use super::api::{SketchEvent, SketchHit};
use super::editor::SketchEditor;
use cad_core::DVec2;
use cad_sketch::{Geometry, Sketch};

#[derive(Clone, Debug, Default)]
pub enum Gesture {
    #[default]
    Idle,
    Pressed { at: DVec2, hit: Option<SketchHit> },
    DragPoint { id: u64, before: Box<Sketch> },
    DragCurve { id: u64, last: DVec2, before: Box<Sketch> },
    DragRadius { id: u64, before: Box<Sketch> },
    DragLabel { id: u64, before: Box<Sketch> },
    Box { from: DVec2, to: DVec2 },
}

impl SketchEditor {
    pub(super) fn press(&mut self, at: DVec2, hit: Option<SketchHit>) {
        if self.tool.is_none() {
            self.gesture = Gesture::Pressed { at, hit };
        }
    }

    fn begin_drag(&mut self, at: DVec2, hit: Option<SketchHit>) -> Gesture {
        let before = Box::new(self.sketch.clone());
        match hit {
            Some(SketchHit::Entity(id)) if self.sketch.entities.get(&id).is_some_and(|e| !e.external) => match self.sketch.geometry(id) {
                Some(Geometry::Point { .. }) => Gesture::DragPoint { id, before },
                Some(Geometry::Circle { .. }) => Gesture::DragRadius { id, before },
                Some(_) => Gesture::DragCurve { id, last: at, before },
                None => Gesture::Idle,
            },
            Some(SketchHit::Dimension(id)) => Gesture::DragLabel { id, before },
            Some(_) => Gesture::Idle,
            None => Gesture::Box { from: at, to: at },
        }
    }

    /// Continue a drag to `p`.
    pub(super) fn drag_to(&mut self, p: DVec2) -> Vec<SketchEvent> {
        if let Gesture::Pressed { at, hit } = self.gesture.clone() {
            self.gesture = self.begin_drag(at, hit);
        }
        match &mut self.gesture {
            Gesture::DragPoint { id, .. } => {
                self.report = cad_sketch::drag_point(&mut self.sketch, *id, p);
            }
            Gesture::DragCurve { id, last, .. } => {
                self.report = cad_sketch::drag_entity(&mut self.sketch, *id, *last, p);
                *last = p;
            }
            Gesture::DragRadius { id, .. } => {
                let id = *id;
                if let Some((c, _)) = self.sketch.circle_of(id)
                    && let Some(Geometry::Circle { radius, .. }) = self.sketch.entities.get_mut(&id).map(|e| &mut e.geom)
                {
                    *radius = (p - c).length().max(1e-6);
                }
                self.solve();
            }
            Gesture::DragLabel { id, .. } => {
                if let Some(d) = self.sketch.constraints.get_mut(id).and_then(|c| c.dimension.as_mut()) {
                    d.label = Some(p);
                }
            }
            Gesture::Box { to, .. } => {
                *to = p;
                return vec![];
            }
            Gesture::Idle | Gesture::Pressed { .. } => return vec![],
        }
        vec![SketchEvent::Changed]
    }

    /// Finish the gesture on button release.
    pub(super) fn release(&mut self, additive: bool) -> Vec<SketchEvent> {
        match std::mem::take(&mut self.gesture) {
            Gesture::DragPoint { before, .. } | Gesture::DragCurve { before, .. } | Gesture::DragRadius { before, .. } | Gesture::DragLabel { before, .. } => {
                self.history.push(*before);
                self.after_edit()
            }
            Gesture::Box { from, to } => {
                if !additive {
                    self.sel.clear();
                }
                for id in self.box_hits(from, to) {
                    self.sel.add(SketchHit::Entity(id));
                }
                self.refresh_status()
            }
            _ => vec![],
        }
    }

    /// Entities in a box: left-to-right = fully inside (window), right-to-left = touching (crossing).
    pub fn box_hits(&self, from: DVec2, to: DVec2) -> Vec<u64> {
        let (lo, hi) = (from.min(to), from.max(to));
        let inside = |p: DVec2| p.x >= lo.x && p.x <= hi.x && p.y >= lo.y && p.y <= hi.y;
        let window = to.x >= from.x;
        let sk = &self.sketch;
        let mut out = vec![];
        for e in sk.entities.values() {
            let pts: Vec<DVec2> = match &e.geom {
                Geometry::Point { pos } => {
                    if !sk.users_of(e.id).is_empty() {
                        continue;
                    }
                    vec![*pos]
                }
                _ => match sk.entity_curve(e.id) {
                    Some(c) => (0..=32).map(|i| c.point_at(i as f64 / 32.0)).collect(),
                    None => continue,
                },
            };
            let hit = if window { pts.iter().all(|p| inside(*p)) } else { pts.iter().any(|p| inside(*p)) };
            if hit {
                out.push(e.id);
            }
        }
        out
    }
}
