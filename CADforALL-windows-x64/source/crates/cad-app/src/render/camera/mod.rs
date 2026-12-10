//! Orbit camera with perspective and orthographic projection.
//!
//! Camera space: local -Z looks forward, +Y is up. `rot` maps camera-local axes
//! to world axes; the eye sits at `target + rot * (0, 0, distance)`.

pub mod animation;
pub mod controller;
pub mod matrices;
pub mod nav;
pub mod standard_view;

pub use animation::CameraAnimation;
pub use standard_view::StandardView;

use crate::settings::viewport::Projection;
use cad_core::{BBox3, DMat4, DQuat, DVec2, DVec3, DVec4};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub target: DVec3,
    pub distance: f64,
    pub rot: DQuat,
    pub projection: Projection,
    /// Vertical field of view (radians); also defines the ortho scale.
    pub fov: f64,
    /// Radius of the scene bounds, used for clip planes.
    pub scene_radius: f64,
}

/// World-space ray.
#[derive(Clone, Copy, Debug)]
pub struct Ray {
    pub origin: DVec3,
    pub dir: DVec3,
}

impl Ray {
    pub fn at(&self, t: f64) -> DVec3 {
        self.origin + self.dir * t
    }
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            target: DVec3::ZERO,
            distance: 250.0,
            rot: StandardView::Iso.rotation(),
            projection: Projection::Perspective,
            fov: 35f64.to_radians(),
            scene_radius: 100.0,
        }
    }
}

impl Camera {
    pub fn eye(&self) -> DVec3 {
        self.target + self.rot * DVec3::new(0.0, 0.0, self.distance)
    }
    pub fn forward(&self) -> DVec3 {
        self.rot * DVec3::NEG_Z
    }
    pub fn up(&self) -> DVec3 {
        self.rot * DVec3::Y
    }
    pub fn right(&self) -> DVec3 {
        self.rot * DVec3::X
    }
    pub fn is_ortho(&self) -> bool {
        self.projection == Projection::Orthographic
    }

    /// Half height of the view at the target plane (world units).
    pub fn half_height(&self) -> f64 {
        self.distance * (self.fov * 0.5).tan()
    }

    /// World units per screen point at the target depth.
    pub fn world_per_point(&self, viewport_height: f32) -> f64 {
        2.0 * self.half_height() / viewport_height.max(1.0) as f64
    }

    pub fn view(&self) -> DMat4 {
        matrices::look_at_rh(self.eye(), self.target, self.up())
    }

    /// Near/far planes chosen to tightly enclose the scene (better depth precision).
    pub fn clip_planes(&self) -> (f64, f64) {
        let r = self.scene_radius.max(1.0) * 1.5;
        let to_center = (self.eye() - self.target).length();
        if self.is_ortho() {
            (-(to_center + r) * 2.0, (to_center + r) * 2.0)
        } else {
            let far = to_center + r * 2.0 + 10.0;
            let near = (to_center - r).max(far * 1e-4).max(1e-3);
            (near, far)
        }
    }

    pub fn proj(&self, aspect: f64) -> DMat4 {
        let (near, far) = self.clip_planes();
        if self.is_ortho() {
            let h = self.half_height();
            let w = h * aspect;
            matrices::orthographic_rh(-w, w, -h, h, near, far)
        } else {
            matrices::perspective_rh(self.fov, aspect, near, far)
        }
    }

    pub fn view_proj(&self, aspect: f64) -> DMat4 {
        self.proj(aspect) * self.view()
    }

    /// Ray through a point given in normalised device coords (-1..1, y up).
    pub fn ray_ndc(&self, ndc: DVec2, aspect: f64) -> Ray {
        let h = self.half_height();
        let offset = self.right() * ndc.x * h * aspect + self.up() * ndc.y * h;
        if self.is_ortho() {
            let back = self.forward() * (self.distance + self.scene_radius * 4.0);
            Ray { origin: self.target + offset - back, dir: self.forward() }
        } else {
            let p = self.target + offset;
            let eye = self.eye();
            Ray { origin: eye, dir: (p - eye).normalize() }
        }
    }

    /// Ray through a screen position inside `rect` (points).
    pub fn ray_screen(&self, rect: egui::Rect, pos: egui::Pos2) -> Ray {
        self.ray_ndc(screen_to_ndc(rect, pos), aspect(rect))
    }

    /// Project a world point to screen points. `None` if behind the camera.
    pub fn project(&self, rect: egui::Rect, p: DVec3) -> Option<egui::Pos2> {
        let clip = self.view_proj(aspect(rect)) * DVec4::new(p.x, p.y, p.z, 1.0);
        if clip.w <= 1e-9 {
            return None;
        }
        let ndc = DVec2::new(clip.x / clip.w, clip.y / clip.w);
        Some(ndc_to_screen(rect, ndc))
    }

    /// Fit a bounding box into view (keeps orientation).
    pub fn fit(&mut self, b: &BBox3) {
        if b.is_empty() {
            return;
        }
        let r = (b.diagonal() * 0.5).max(1.0);
        self.target = b.center();
        self.scene_radius = r;
        self.distance = r / (self.fov * 0.5).sin() * 1.05;
    }
}

pub fn aspect(rect: egui::Rect) -> f64 {
    (rect.width().max(1.0) / rect.height().max(1.0)) as f64
}

pub fn screen_to_ndc(rect: egui::Rect, pos: egui::Pos2) -> DVec2 {
    let x = (pos.x - rect.min.x) / rect.width().max(1.0) * 2.0 - 1.0;
    let y = 1.0 - (pos.y - rect.min.y) / rect.height().max(1.0) * 2.0;
    DVec2::new(x as f64, y as f64)
}

pub fn ndc_to_screen(rect: egui::Rect, ndc: DVec2) -> egui::Pos2 {
    egui::pos2(
        rect.min.x + ((ndc.x as f32 + 1.0) * 0.5) * rect.width(),
        rect.min.y + ((1.0 - ndc.y as f32) * 0.5) * rect.height(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect() -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(800.0, 600.0))
    }

    #[test]
    fn target_projects_to_center() {
        for proj in [Projection::Perspective, Projection::Orthographic] {
            let c = Camera { projection: proj, ..Default::default() };
            let p = c.project(rect(), c.target).unwrap();
            assert!((p - rect().center()).length() < 1e-3, "{proj:?}");
        }
    }

    #[test]
    fn ray_hits_projected_point() {
        for proj in [Projection::Perspective, Projection::Orthographic] {
            let c = Camera { projection: proj, ..Default::default() };
            let w = DVec3::new(12.0, -7.0, 30.0);
            let s = c.project(rect(), w).unwrap();
            let ray = c.ray_screen(rect(), s);
            let t = (w - ray.origin).dot(ray.dir);
            assert!((ray.at(t) - w).length() < 1e-3, "{proj:?}"); // screen coords are f32
        }
    }
}
