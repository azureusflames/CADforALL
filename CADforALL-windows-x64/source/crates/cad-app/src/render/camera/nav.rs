//! Pure camera navigation operations (orbit, pan, zoom) — unit testable.

use super::Camera;
use crate::input::mouse::OrbitStyle;
use cad_core::{DQuat, DVec3};

impl Camera {
    /// Orbit by screen deltas (radians) around `pivot`.
    pub fn orbit(&mut self, yaw: f64, pitch: f64, pivot: DVec3, style: OrbitStyle) {
        let yaw_axis = match style {
            OrbitStyle::Turntable => DVec3::Z,
            OrbitStyle::Trackball => self.up(),
        };
        let q_yaw = DQuat::from_axis_angle(yaw_axis, yaw);
        let right = q_yaw * self.right();
        let mut q_pitch = DQuat::from_axis_angle(right, pitch);
        if style == OrbitStyle::Turntable {
            // keep the view from flipping over the poles
            let new_fwd = (q_pitch * q_yaw * self.forward()).normalize();
            if new_fwd.z.abs() > 0.999 && (q_pitch * q_yaw * self.up()).z < 0.0 {
                q_pitch = DQuat::IDENTITY;
            }
        }
        let q = (q_pitch * q_yaw).normalize();
        let eye = self.eye();
        let new_eye = pivot + q * (eye - pivot);
        self.rot = (q * self.rot).normalize();
        // keep the target on the view axis at the same distance
        self.target = new_eye + self.forward() * self.distance;
    }

    /// Pan by a screen delta in points (positive x = drag right).
    pub fn pan(&mut self, dx: f32, dy: f32, viewport_height: f32) {
        let s = self.world_per_point(viewport_height);
        self.target += (-self.right() * dx as f64 + self.up() * dy as f64) * s;
    }

    /// Zoom by `factor` (< 1 zooms in) keeping `anchor` (a point at target depth) fixed on screen.
    pub fn zoom_at(&mut self, factor: f64, anchor: Option<DVec3>) {
        let factor = factor.clamp(0.05, 20.0);
        let new_dist = (self.distance * factor).clamp(1e-3, 1e7);
        let f = new_dist / self.distance;
        if let Some(a) = anchor {
            // project anchor onto the focal plane so the zoom does not drift in depth
            let fwd = self.forward();
            let a_plane = a - fwd * (a - self.target).dot(fwd);
            self.target = a_plane + (self.target - a_plane) * f;
        }
        self.distance = new_dist;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::camera::StandardView;

    #[test]
    fn orbit_about_target_keeps_distance() {
        let mut c = Camera::default();
        let d = (c.eye() - c.target).length();
        c.orbit(0.3, 0.2, c.target, OrbitStyle::Turntable);
        assert!(((c.eye() - c.target).length() - d).abs() < 1e-9);
    }

    #[test]
    fn orbit_keeps_pivot_on_screen_spot() {
        let mut c = Camera { rot: StandardView::Front.rotation(), ..Default::default() };
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 400.0));
        let pivot = DVec3::new(10.0, 0.0, 5.0);
        let before = c.project(rect, pivot).unwrap();
        c.orbit(0.0, 0.0, pivot, OrbitStyle::Turntable);
        assert!((c.project(rect, pivot).unwrap() - before).length() < 1e-3);
    }

    #[test]
    fn zoom_at_anchor_is_fixed_point() {
        let mut c = Camera { rot: StandardView::Front.rotation(), ..Default::default() };
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0));
        let anchor = c.target + c.right() * 20.0 + c.up() * 10.0;
        let before = c.project(rect, anchor).unwrap();
        c.zoom_at(0.5, Some(anchor));
        let after = c.project(rect, anchor).unwrap();
        assert!((after - before).length() < 1e-2, "{before:?} {after:?}");
    }
}
