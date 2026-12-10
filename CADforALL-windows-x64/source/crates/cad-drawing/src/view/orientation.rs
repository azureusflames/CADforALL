//! Standard view orientations and the orthographic view frame.

use cad_core::{any_perpendicular, DVec2, DVec3};
use serde::{Deserialize, Serialize};

/// Orthographic camera frame: `right × up = dir`, `dir` points toward the viewer.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ViewFrame {
    pub right: DVec3,
    pub up: DVec3,
    pub dir: DVec3,
}

impl ViewFrame {
    /// Build from a toward-viewer direction and an up hint.
    pub fn from_dir_up(dir: DVec3, up_hint: DVec3) -> ViewFrame {
        let dir = dir.normalize();
        let mut up = up_hint - dir * up_hint.dot(dir);
        if up.length_squared() < 1e-18 {
            up = any_perpendicular(dir);
        }
        let up = up.normalize();
        let right = up.cross(dir).normalize();
        ViewFrame { right, up, dir }
    }
    /// 2D view coordinates of a point (relative to `anchor`).
    pub fn project(&self, p: DVec3, anchor: DVec3) -> DVec2 {
        let d = p - anchor;
        DVec2::new(d.dot(self.right), d.dot(self.up))
    }
    /// Depth toward the viewer (larger = closer).
    pub fn depth(&self, p: DVec3, anchor: DVec3) -> f64 {
        (p - anchor).dot(self.dir)
    }
    /// 3D point for view coordinates at depth 0.
    pub fn unproject(&self, p: DVec2, anchor: DVec3) -> DVec3 {
        anchor + self.right * p.x + self.up * p.y
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ViewOrientation {
    Front,
    Back,
    Top,
    Bottom,
    Left,
    Right,
    /// Viewed from front-right-top.
    Isometric,
    /// `dir` points from the model toward the viewer.
    Custom { dir: DVec3, up: DVec3 },
}

impl ViewOrientation {
    pub fn frame(self) -> ViewFrame {
        let f = |right: DVec3, up: DVec3, dir: DVec3| ViewFrame { right, up, dir };
        match self {
            ViewOrientation::Front => f(DVec3::X, DVec3::Z, DVec3::NEG_Y),
            ViewOrientation::Back => f(DVec3::NEG_X, DVec3::Z, DVec3::Y),
            ViewOrientation::Top => f(DVec3::X, DVec3::Y, DVec3::Z),
            ViewOrientation::Bottom => f(DVec3::X, DVec3::NEG_Y, DVec3::NEG_Z),
            ViewOrientation::Right => f(DVec3::Y, DVec3::Z, DVec3::X),
            ViewOrientation::Left => f(DVec3::NEG_Y, DVec3::Z, DVec3::NEG_X),
            ViewOrientation::Isometric => ViewFrame::from_dir_up(DVec3::new(1.0, -1.0, 1.0), DVec3::Z),
            ViewOrientation::Custom { dir, up } => ViewFrame::from_dir_up(dir, up),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn standard_frames_are_right_handed() {
        for o in [
            ViewOrientation::Front,
            ViewOrientation::Back,
            ViewOrientation::Top,
            ViewOrientation::Bottom,
            ViewOrientation::Left,
            ViewOrientation::Right,
            ViewOrientation::Isometric,
        ] {
            let f = o.frame();
            assert!((f.right.cross(f.up) - f.dir).length() < 1e-12, "{o:?}");
        }
    }
}
