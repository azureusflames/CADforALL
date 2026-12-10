//! Transparent reference planes (Top/Front/Right, user planes).

use cad_core::DVec3;
use egui::Color32;

#[derive(Clone, Debug)]
pub struct RenderPlane {
    pub id: u64,
    pub label: String,
    pub origin: DVec3,
    /// Unit in-plane X direction.
    pub x_dir: DVec3,
    /// Unit in-plane Y direction (perpendicular to `x_dir`).
    pub y_dir: DVec3,
    /// Half extents along x/y in mm.
    pub half_size: [f64; 2],
    /// `None` uses the theme plane colour.
    pub color: Option<Color32>,
    pub visible: bool,
}

impl RenderPlane {
    pub fn normal(&self) -> DVec3 {
        self.x_dir.cross(self.y_dir).normalize_or_zero()
    }

    /// Corners in CCW order (as seen from the normal side).
    pub fn corners(&self) -> [DVec3; 4] {
        let x = self.x_dir * self.half_size[0];
        let y = self.y_dir * self.half_size[1];
        let o = self.origin;
        [o - x - y, o + x - y, o + x + y, o - x + y]
    }

    /// The three default datum planes, sized `half` mm.
    pub fn standard_planes(half: f64) -> Vec<RenderPlane> {
        let mk = |id, label: &str, x: DVec3, y: DVec3| RenderPlane {
            id,
            label: label.to_owned(),
            origin: DVec3::ZERO,
            x_dir: x,
            y_dir: y,
            half_size: [half, half],
            color: None,
            visible: true,
        };
        vec![
            mk(1, "Top", DVec3::X, DVec3::Y),
            mk(2, "Front", DVec3::X, DVec3::Z),
            mk(3, "Right", DVec3::Y, DVec3::Z),
        ]
    }
}
