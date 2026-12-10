use super::*;
use crate::nurbs::NurbsSurface;

fn check_roundtrip(s: &Surface, u: f64, v: f64) {
    let p = s.eval(u, v);
    let (pu, pv) = s.project(p + s.normal(u, v) * 0.01).unwrap();
    let q = s.eval(pu, pv);
    assert!((q - p).length() < 1e-6, "{} roundtrip {p} vs {q}", s.kind_name());
    // Partial derivatives vs finite differences.
    let h = 1e-6;
    let (du, dv) = s.partials(u, v);
    let fu = (s.eval(u + h, v) - s.eval(u - h, v)) / (2.0 * h);
    let fv = (s.eval(u, v + h) - s.eval(u, v - h)) / (2.0 * h);
    assert!((du - fu).length() < 1e-5 && (dv - fv).length() < 1e-5, "{} partials", s.kind_name());
}

#[test]
fn analytic_roundtrips() {
    let ax = Axis::new(DVec3::new(1.0, 2.0, 3.0), DVec3::new(0.0, 1.0, 1.0));
    let surfaces = vec![
        Surface::Plane(Plane::new(DVec3::ONE, DVec3::new(1.0, 1.0, 0.0), DVec3::Z)),
        Surface::cylinder(ax, 2.0),
        Surface::Cone { axis: ax, ref_dir: DVec3::X, radius: 2.0, half_angle: 0.3 },
        Surface::Sphere { center: DVec3::ONE, dir: DVec3::Z, ref_dir: DVec3::X, radius: 3.0 },
        Surface::torus(ax, 5.0, 1.0),
        Surface::Extrusion { curve: Curve3::circle(DVec3::ZERO, DVec3::Z, 2.0), dir: DVec3::new(0.0, 0.3, 1.0) },
        Surface::Revolution { curve: Curve3::Line { a: DVec3::new(1.0, 0.0, 0.0), b: DVec3::new(2.0, 0.0, 1.0) }, axis: Axis::Z },
    ];
    for s in &surfaces {
        check_roundtrip(s, 0.4, 0.3);
    }
}

#[test]
fn natural_normals_point_outward() {
    let c = Surface::cylinder(Axis::Z, 2.0);
    let p = c.eval(0.7, 1.0);
    assert!(c.normal(0.7, 1.0).dot(DVec3::new(p.x, p.y, 0.0)) > 0.0);
    let s = Surface::sphere(DVec3::ZERO, 1.0);
    assert!(s.normal(0.2, 0.3).dot(s.eval(0.2, 0.3)) > 0.99);
    let t = Surface::torus(Axis::Z, 3.0, 1.0);
    let tp = t.eval(0.0, 0.0);
    assert!(t.normal(0.0, 0.0).abs_diff_eq(tp.normalize(), 1e-9));
    let k = Surface::Cone { axis: Axis::Z, ref_dir: DVec3::X, radius: 1.0, half_angle: 0.5 };
    let n = k.normal(0.0, 0.0);
    assert!(n.x > 0.0 && n.z < 0.0);
}

#[test]
fn offsets() {
    let k = Surface::Cone { axis: Axis::Z, ref_dir: DVec3::X, radius: 1.0, half_angle: 0.5 };
    let o = k.offset(0.2).unwrap();
    let p = k.eval(0.3, 0.7) + k.normal(0.3, 0.7) * 0.2;
    assert!(o.distance(p).unwrap() < 1e-9);
    let s = Surface::torus(Axis::Z, 3.0, 1.0).offset(-0.5).unwrap();
    assert!(s.distance(DVec3::new(3.5, 0.0, 0.0)).unwrap() < 1e-12);
}

#[test]
fn nurbs_projection() {
    let g = vec![
        vec![DVec3::new(0.0, 0.0, 0.0), DVec3::new(0.0, 1.0, 0.2), DVec3::new(0.0, 2.0, 0.0)],
        vec![DVec3::new(1.0, 0.0, 0.3), DVec3::new(1.0, 1.0, 1.0), DVec3::new(1.0, 2.0, 0.3)],
        vec![DVec3::new(2.0, 0.0, 0.0), DVec3::new(2.0, 1.0, 0.2), DVec3::new(2.0, 2.0, 0.0)],
    ];
    let s = Surface::Nurbs(NurbsSurface::from_grid(&g, 2, 2));
    check_roundtrip(&s, 0.3, 0.6);
}

#[test]
fn transformed_plane_and_cylinder() {
    let m = DMat4::from_translation(DVec3::X) * DMat4::from_rotation_z(0.5);
    let c = Surface::cylinder(Axis::Z, 2.0).transformed(&m);
    assert!(c.distance(m.transform_point3(DVec3::new(2.0, 0.0, 5.0))).unwrap() < 1e-12);
}
