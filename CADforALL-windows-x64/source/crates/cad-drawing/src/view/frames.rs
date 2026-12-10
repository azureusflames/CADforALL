//! Frames of derived views (projected, section, auxiliary).

use super::orientation::ViewFrame;
use super::{ProjectionAngle, Side};
use cad_core::{DVec2, DVec3};

/// Frame of a projected view placed on `side` of a parent with frame `p`.
/// Third angle: the view on the right shows the right side of the object;
/// first angle: it shows the left side.
pub fn projected_frame(p: &ViewFrame, side: Side, angle: ProjectionAngle) -> ViewFrame {
    let s = match angle {
        ProjectionAngle::Third => 1.0,
        ProjectionAngle::First => -1.0,
    };
    match side {
        Side::Right | Side::Left => {
            let k = if side == Side::Right { s } else { -s };
            let dir = p.right * k;
            ViewFrame { right: p.up.cross(dir), up: p.up, dir }
        }
        Side::Above | Side::Below => {
            let k = if side == Side::Above { s } else { -s };
            let dir = p.up * k;
            let up = -p.dir * k;
            ViewFrame { right: up.cross(dir), up, dir }
        }
    }
}

/// Cutting plane (point, unit normal pointing at the removed material) of a
/// section line drawn in a parent view.
pub fn section_plane(p: &ViewFrame, line: [DVec2; 2], anchor: DVec3) -> Option<(DVec3, DVec3)> {
    let a = p.unproject(line[0], anchor);
    let b = p.unproject(line[1], anchor);
    let n = (b - a).cross(p.dir);
    (n.length_squared() > 1e-18).then(|| (a, n.normalize()))
}

/// Frame of a section view: looking against the plane normal.
pub fn section_frame(p: &ViewFrame, normal: DVec3) -> ViewFrame {
    let up = if (p.up - normal * p.up.dot(normal)).length_squared() > 1e-6 { p.up } else { -p.dir };
    ViewFrame::from_dir_up(normal, up)
}

/// Auxiliary view looking perpendicular to the parent edge `line`, unfolded
/// toward the side the line's left normal points to.
pub fn auxiliary_frame(p: &ViewFrame, line: [DVec2; 2]) -> Option<ViewFrame> {
    let d = line[1] - line[0];
    if d.length_squared() < 1e-18 {
        return None;
    }
    let n2 = DVec2::new(-d.y, d.x).normalize();
    let dir = p.right * n2.x + p.up * n2.y;
    Some(ViewFrame::from_dir_up(dir, -p.dir))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::ViewOrientation;
    fn same(a: &ViewFrame, b: &ViewFrame) -> bool {
        (a.right - b.right).length() < 1e-12 && (a.up - b.up).length() < 1e-12 && (a.dir - b.dir).length() < 1e-12
    }
    #[test]
    fn third_angle_projections() {
        let f = ViewOrientation::Front.frame();
        assert!(same(&projected_frame(&f, Side::Right, ProjectionAngle::Third), &ViewOrientation::Right.frame()));
        assert!(same(&projected_frame(&f, Side::Above, ProjectionAngle::Third), &ViewOrientation::Top.frame()));
        assert!(same(&projected_frame(&f, Side::Left, ProjectionAngle::Third), &ViewOrientation::Left.frame()));
        assert!(same(&projected_frame(&f, Side::Below, ProjectionAngle::Third), &ViewOrientation::Bottom.frame()));
        assert!(same(&projected_frame(&f, Side::Right, ProjectionAngle::First), &ViewOrientation::Left.frame()));
        assert!(same(&projected_frame(&f, Side::Below, ProjectionAngle::First), &ViewOrientation::Top.frame()));
    }
    #[test]
    fn section_through_vertical_line() {
        let f = ViewOrientation::Front.frame();
        let (_, n) = section_plane(&f, [DVec2::new(0.0, -1.0), DVec2::new(0.0, 1.0)], DVec3::ZERO).unwrap();
        assert!((n - DVec3::X).length() < 1e-12);
        let s = section_frame(&f, n);
        assert!((s.dir - DVec3::X).length() < 1e-12 && (s.up - DVec3::Z).length() < 1e-12);
    }
}
