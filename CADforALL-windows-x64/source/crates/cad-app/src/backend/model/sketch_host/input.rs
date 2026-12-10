//! Converts raw viewport pointer state into the sketch editor's plane-space input.

use crate::backend::ViewportPointer;
use crate::scene::SceneRef;
use crate::sketch_mode::{SketchHit, ViewportInput};
use cad_core::{DVec2, DVec3, Plane};

/// Tracks press position / drag state between frames.
#[derive(Default)]
pub struct PointerTracker {
    press: Option<DVec2>,
    last: Option<DVec2>,
    dragging: bool,
}

/// Ray ∩ plane in plane coordinates (None when parallel or behind the eye).
pub fn ray_plane(o: DVec3, d: DVec3, plane: &Plane) -> Option<DVec2> {
    let denom = d.dot(plane.normal);
    if denom.abs() < 1e-9 {
        return None;
    }
    let t = (plane.origin - o).dot(plane.normal) / denom;
    (t > 0.0).then(|| plane.to_local(o + d * t))
}

impl PointerTracker {
    pub fn input(&mut self, p: &ViewportPointer, plane: &Plane, sketch_id: u64, keyboard: bool) -> ViewportInput {
        let cursor = p.ray.and_then(|(o, d)| ray_plane(o, d, plane));
        let px = if p.world_per_point > 0.0 { p.world_per_point } else { 0.1 };
        if p.primary_pressed {
            self.press = cursor;
            self.dragging = false;
        }
        if p.primary_down
            && let (Some(a), Some(c)) = (self.press, cursor)
            && (c - a).length() > 4.0 * px
        {
            self.dragging = true;
        }
        let delta = match (self.last, cursor) {
            (Some(a), Some(b)) if self.dragging => b - a,
            _ => DVec2::ZERO,
        };
        let dragging = self.dragging && p.primary_down;
        if p.primary_released || !p.primary_down {
            if !p.primary_released {
                self.press = None;
            }
            self.dragging = false;
        }
        self.last = cursor;
        let hovered = p.hovered.and_then(|h| match h.target {
            r @ (SceneRef::SketchEntity { .. } | SceneRef::SketchDimension { .. }) => SketchHit::from_scene_ref(&r, sketch_id),
            _ => None,
        });
        ViewportInput {
            cursor_plane: cursor,
            pixel_size: px,
            primary_pressed: p.primary_pressed,
            primary_released: p.primary_released,
            primary_clicked: p.clicked && !dragging,
            double_clicked: p.double_clicked,
            dragging,
            drag_delta_plane: delta,
            modifiers: p.modifiers,
            hovered_sketch_item: hovered,
            keys_typed: if keyboard { p.keys_typed.clone() } else { String::new() },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ray_hits_top_plane() {
        let p = ray_plane(DVec3::new(3.0, 4.0, 10.0), DVec3::NEG_Z, &Plane::XY).unwrap();
        assert!((p - DVec2::new(3.0, 4.0)).length() < 1e-12);
        assert!(ray_plane(DVec3::new(0.0, 0.0, 10.0), DVec3::X, &Plane::XY).is_none());
        assert!(ray_plane(DVec3::new(0.0, 0.0, 10.0), DVec3::Z, &Plane::XY).is_none());
    }

    #[test]
    fn drag_detection() {
        let mut t = PointerTracker::default();
        let ray = |x: f64| Some((DVec3::new(x, 0.0, 10.0), DVec3::NEG_Z));
        let mut p = ViewportPointer { ray: ray(0.0), world_per_point: 0.1, primary_pressed: true, primary_down: true, ..Default::default() };
        assert!(!t.input(&p, &Plane::XY, 1, false).dragging);
        p.primary_pressed = false;
        p.ray = ray(5.0);
        let i = t.input(&p, &Plane::XY, 1, false);
        assert!(i.dragging);
        assert!((i.drag_delta_plane.x - 5.0).abs() < 1e-9);
        p.primary_down = false;
        p.primary_released = true;
        assert!(!t.input(&p, &Plane::XY, 1, false).dragging);
    }
}
