//! 2D <-> 3D helpers.

use crate::curve2::Curve2;
use crate::curve3::Curve3;
use crate::profile::{Loop2, Region2};
use cad_core::{DVec2, DVec3, Plane};

/// Map 2D points into 3D on `plane`.
pub fn points_to_3d(plane: &Plane, pts: &[DVec2]) -> Vec<DVec3> {
    pts.iter().map(|p| plane.to_world(*p)).collect()
}

/// Project 3D points into `plane`'s 2D coordinates.
pub fn points_to_2d(plane: &Plane, pts: &[DVec3]) -> Vec<DVec2> {
    pts.iter().map(|p| plane.to_local(*p)).collect()
}

/// Map every segment of a loop to 3D.
pub fn loop_to_3d(plane: &Plane, l: &Loop2) -> Vec<Curve3> {
    l.segments.iter().map(|s| Curve3::from_curve2_on_plane(&s.curve, plane)).collect()
}

/// Map a planar 3D curve into `plane` coordinates (lines and arcs exactly;
/// other curves as a polyline-shaped degree-1 B-spline).
pub fn curve3_to_2d(plane: &Plane, c: &Curve3, tol: f64) -> Curve2 {
    match c {
        Curve3::Line { a, b } => Curve2::Line { a: plane.to_local(*a), b: plane.to_local(*b) },
        Curve3::Arc { center, normal, x_dir, radius, sweep } if normal.cross(plane.normal).length() < 1e-9 => {
            let c2 = plane.to_local(*center);
            let ccw = (*sweep > 0.0) == (normal.dot(plane.normal) > 0.0);
            let s = plane.to_local(*center + *x_dir) - plane.to_local(*center);
            let a0 = s.y.atan2(s.x);
            if sweep.abs() >= std::f64::consts::TAU - 1e-9 {
                return Curve2::Circle { center: c2, radius: *radius };
            }
            let a1 = if ccw { a0 + sweep.abs() } else { a0 - sweep.abs() };
            Curve2::Arc { center: c2, radius: *radius, start_angle: a0, end_angle: a1, ccw }
        }
        _ => {
            let pts = points_to_2d(plane, &c.tessellate(tol, 0.1));
            polyline2_bspline(&pts)
        }
    }
}

/// Degree-1 B-spline through a 2D polyline.
pub fn polyline2_bspline(pts: &[DVec2]) -> Curve2 {
    let n = pts.len();
    let mut knots = vec![0.0, 0.0];
    for i in 1..n - 1 {
        knots.push(i as f64 / (n - 1) as f64);
    }
    knots.extend([1.0, 1.0]);
    Curve2::BSpline { degree: 1, control: pts.to_vec(), weights: vec![], knots }
}

/// Area of a region given as 3D polygon loops on a plane (outer CCW).
pub fn region_area(r: &Region2, tol: f64) -> f64 {
    r.area(tol)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arc_roundtrip_2d_3d() {
        let plane = Plane::new(DVec3::new(1.0, 2.0, 3.0), DVec3::new(0.0, 1.0, 1.0), DVec3::X);
        let c2 = Curve2::Arc { center: DVec2::new(1.0, 1.0), radius: 2.0, start_angle: 0.3, end_angle: 2.0, ccw: true };
        let c3 = Curve3::from_curve2_on_plane(&c2, &plane);
        let back = curve3_to_2d(&plane, &c3, 1e-3);
        for i in 0..=8 {
            let t = i as f64 / 8.0;
            assert!((back.point_at(t) - c2.point_at(t)).length() < 1e-9);
        }
        let cw = c2.reversed();
        let back = curve3_to_2d(&plane, &Curve3::from_curve2_on_plane(&cw, &plane), 1e-3);
        assert!((back.point_at(0.25) - cw.point_at(0.25)).length() < 1e-9);
    }
}
