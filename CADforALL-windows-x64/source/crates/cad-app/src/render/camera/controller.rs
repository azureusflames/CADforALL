//! Maps egui pointer input to camera navigation according to [`MouseSettings`].

use super::{Camera, Ray};
use crate::input::mouse::{MouseBinding, MouseSettings};
use cad_core::DVec3;
use egui::{Pos2, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DragMode {
    Orbit,
    Pan,
    Zoom,
}

#[derive(Default, Debug)]
pub struct NavState {
    drag: Option<(DragMode, egui::PointerButton)>,
    pivot: DVec3,
}

impl NavState {
    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }
}

/// Intersection of a ray with the plane through the camera target facing the camera.
pub fn target_plane_point(cam: &Camera, ray: &Ray) -> DVec3 {
    let n = cam.forward();
    let denom = ray.dir.dot(n);
    if denom.abs() < 1e-12 {
        return cam.target;
    }
    ray.at((cam.target - ray.origin).dot(n) / denom)
}

fn binding_pressed(b: &MouseBinding, i: &egui::InputState) -> bool {
    i.pointer.button_pressed(b.button.to_egui()) && b.modifier.satisfied(i.modifiers)
}

/// Returns true if the camera changed. `pick` returns the surface point under a screen position.
pub fn handle_input(
    cam: &mut Camera,
    nav: &mut NavState,
    resp: &egui::Response,
    rect: Rect,
    s: &MouseSettings,
    pick: &mut dyn FnMut(Pos2) -> Option<DVec3>,
) -> bool {
    let ctx = &resp.ctx;
    let hover_pos = resp.hover_pos();
    let (pressed, delta, scroll, released) = ctx.input(|i| {
        // Bindings with modifiers take precedence over plain ones.
        let mut cands = [(s.pan_alt, DragMode::Pan), (s.zoom_drag, DragMode::Zoom), (s.orbit, DragMode::Orbit), (s.pan, DragMode::Pan)];
        cands.sort_by_key(|(b, _)| b.modifier == crate::input::mouse::ModifierReq::None);
        let pressed = cands.iter().find(|(b, _)| binding_pressed(b, i)).map(|(b, m)| (*m, b.button.to_egui()));
        let released = nav.drag.is_some_and(|(_, btn)| !i.pointer.button_down(btn));
        (pressed, i.pointer.delta(), i.smooth_scroll_delta.y, released)
    });
    let mut changed = false;
    if let (Some((mode, btn)), Some(pos)) = (pressed, hover_pos) {
        nav.drag = Some((mode, btn));
        nav.pivot = if s.orbit_around_cursor { pick(pos).unwrap_or(cam.target) } else { cam.target };
    }
    if released {
        nav.drag = None;
    }
    if let Some((mode, _)) = nav.drag
        && delta != egui::Vec2::ZERO {
            changed = true;
            match mode {
                DragMode::Orbit => {
                    let k = 0.008 * s.orbit_speed as f64;
                    let sx = if s.invert_orbit_x { 1.0 } else { -1.0 };
                    let sy = if s.invert_orbit_y { 1.0 } else { -1.0 };
                    cam.orbit(delta.x as f64 * k * sx, delta.y as f64 * k * sy, nav.pivot, s.orbit_style);
                }
                DragMode::Pan => cam.pan(delta.x * s.pan_speed, delta.y * s.pan_speed, rect.height()),
                DragMode::Zoom => cam.zoom_at((delta.y as f64 * 0.01 * s.zoom_speed as f64).exp(), None),
            }
        }
    if scroll != 0.0 && resp.hovered() {
        let sign = if s.invert_zoom { 1.0 } else { -1.0 };
        let factor = (sign * scroll as f64 * 0.0015 * s.zoom_speed as f64).exp();
        let anchor = hover_pos.filter(|_| s.zoom_to_cursor).map(|p| {
            let ray = cam.ray_screen(rect, p);
            target_plane_point(cam, &ray)
        });
        cam.zoom_at(factor, anchor);
        changed = true;
    }
    changed
}
