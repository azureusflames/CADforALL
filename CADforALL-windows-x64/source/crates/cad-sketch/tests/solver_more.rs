use cad_core::DVec2;
use cad_sketch::{drag_point, solve, ConstraintKind as K, Geometry, Sketch, SolveStatus};
use std::f64::consts::PI;

fn v(x: f64, y: f64) -> DVec2 {
    DVec2::new(x, y)
}

fn ends(sk: &Sketch, l: u64) -> (u64, u64) {
    match sk.entities[&l].geom {
        Geometry::Line { p1, p2 } => (p1, p2),
        _ => panic!(),
    }
}

#[test]
fn triangle_with_three_lengths() {
    let mut sk = Sketch::new();
    let p = [sk.add_point(v(0.0, 0.0)), sk.add_point(v(9.0, 1.0)), sk.add_point(v(3.0, 5.0))];
    let l = [sk.add_line_between(p[0], p[1]), sk.add_line_between(p[1], p[2]), sk.add_line_between(p[2], p[0])];
    sk.add_dimension(K::Length { line: l[0] }, 3.0);
    sk.add_dimension(K::Length { line: l[1] }, 4.0);
    sk.add_dimension(K::Length { line: l[2] }, 5.0);
    let r = solve(&mut sk);
    assert_eq!(r.status, SolveStatus::UnderConstrained { dof: 3 });
    sk.fix(p[0]);
    sk.add_constraint(K::Horizontal { line: l[0] });
    let r = solve(&mut sk);
    assert_eq!(r.status, SolveStatus::FullyConstrained, "{r:?}");
    // 3-4-5: right angle at p[1]
    let (a, b, c) = (sk.point_pos(p[0]).unwrap(), sk.point_pos(p[1]).unwrap(), sk.point_pos(p[2]).unwrap());
    assert!((a - b).dot(c - b).abs() < 1e-7);
    // stays on the side it was drawn
    assert!(c.y > 0.0);
}

#[test]
fn angle_and_supplementary() {
    let mut sk = Sketch::new();
    let a = sk.add_line(v(0.0, 0.0), v(10.0, 0.0));
    let b = sk.add_line(v(0.0, 0.0), v(5.0, 6.0));
    let (a1, _) = ends(&sk, a);
    let (b1, _) = ends(&sk, b);
    sk.add_constraint(K::Coincident { a: a1, b: b1 });
    sk.add_constraint(K::Horizontal { line: a });
    sk.add_dimension(K::Angle { a, b, supplementary: false }, PI / 6.0);
    assert!(solve(&mut sk).converged);
    let (p, q) = sk.line_endpoints(b).unwrap();
    let ang = (q - p).y.atan2((q - p).x);
    assert!((ang - PI / 6.0).abs() < 1e-7, "{ang}");
    let c = sk.add_driven_dimension(K::Angle { a, b, supplementary: true });
    solve(&mut sk);
    let val = sk.constraints[&c].dimension.as_ref().unwrap().value;
    assert!((val - 5.0 * PI / 6.0).abs() < 1e-7);
}

#[test]
fn tangent_arc_chain() {
    // line -> tangent arc -> tangent line
    let mut sk = Sketch::new();
    let l1 = sk.add_line(v(0.0, 0.0), v(10.0, 0.0));
    let (_, e1) = ends(&sk, l1);
    let arc = cad_sketch::ops::tangent_arc(&mut sk, e1, v(15.0, 5.0)).unwrap();
    let Geometry::Arc { end, center, .. } = sk.entities[&arc].geom else { panic!() };
    let endpos = sk.point_pos(end).unwrap();
    let far = sk.add_point(endpos + v(0.0, 8.0));
    let l2 = sk.add_line_between(end, far);
    sk.add_tangent(arc, l2);
    sk.add_constraint(K::Horizontal { line: l1 });
    sk.add_dimension(K::Radius { curve: arc }, 4.0);
    let r = solve(&mut sk);
    assert!(r.converged, "{r:?}");
    let c = sk.point_pos(center).unwrap();
    let (a, b) = sk.line_endpoints(l1).unwrap();
    assert!(((c - b).length() - 4.0).abs() < 1e-7);
    assert!((c - b).dot((b - a).normalize()).abs() < 1e-8); // radius at junction perpendicular to line
    let (p, q) = sk.line_endpoints(l2).unwrap();
    let d = (q - p).normalize();
    assert!((c - p).dot(d).abs() < 1e-6);
}

#[test]
fn symmetric_about_line() {
    let mut sk = Sketch::new();
    let axis = sk.add_line(v(0.0, -10.0), v(0.0, 10.0));
    let a = sk.add_point(v(-3.0, 1.0));
    let b = sk.add_point(v(4.0, 2.0));
    sk.add_constraint(K::Symmetric { a, b, axis });
    assert!(solve(&mut sk).converged);
    let (pa, pb) = (sk.point_pos(a).unwrap(), sk.point_pos(b).unwrap());
    let (l0, l1) = sk.line_endpoints(axis).unwrap();
    let d = (l1 - l0).normalize();
    let m = (pa + pb) * 0.5;
    assert!(cad_core::cross2(d, m - l0).abs() < 1e-8);
    assert!((pb - pa).dot(d).abs() < 1e-8);
}

#[test]
fn drag_keeps_constraints() {
    let mut sk = Sketch::new();
    let l = sk.add_line(v(0.0, 0.0), v(10.0, 0.0));
    let (p1, p2) = ends(&sk, l);
    sk.fix(p1);
    sk.add_dimension(K::Length { line: l }, 10.0);
    let r = drag_point(&mut sk, p2, v(0.0, 20.0));
    assert!(r.converged);
    let q = sk.point_pos(p2).unwrap();
    assert!((q.length() - 10.0).abs() < 1e-7);
    assert!(q.y > 9.0 && q.x.abs() < 1.0, "{q:?}"); // swung toward the cursor
    assert!(sk.point_pos(p1).unwrap().length() < 1e-9);
    // drag of an unconstrained point follows exactly
    let free = sk.add_point(v(50.0, 50.0));
    drag_point(&mut sk, free, v(60.0, 40.0));
    assert!((sk.point_pos(free).unwrap() - v(60.0, 40.0)).length() < 1e-9);
}

#[test]
fn circles_tangency_concentric_equal() {
    let mut sk = Sketch::new();
    let c1 = sk.add_circle(v(0.0, 0.0), 5.0);
    let c2 = sk.add_circle(v(9.0, 1.0), 3.0);
    let c3 = sk.add_circle(v(0.5, 0.2), 2.0);
    sk.add_tangent(c1, c2);
    sk.add_constraint(K::Concentric { a: c1, b: c3 });
    sk.add_constraint(K::Equal { a: c2, b: c3 });
    let l = sk.add_line(v(-10.0, -6.0), v(10.0, -5.5));
    sk.add_tangent(l, c1);
    let r = solve(&mut sk);
    assert!(r.converged, "{r:?}");
    let (o1, r1) = sk.circle_of(c1).unwrap();
    let (o2, r2) = sk.circle_of(c2).unwrap();
    let (o3, r3) = sk.circle_of(c3).unwrap();
    assert!(((o1 - o2).length() - (r1 + r2)).abs() < 1e-7);
    assert!((o1 - o3).length() < 1e-8 && (r2 - r3).abs() < 1e-8);
    let (a, b) = sk.line_endpoints(l).unwrap();
    let d = cad_core::cross2((b - a).normalize(), o1 - a).abs();
    assert!((d - r1).abs() < 1e-7);
}

#[test]
fn point_on_curves_and_midpoint_collinear() {
    let mut sk = Sketch::new();
    let e = sk.add_ellipse(v(0.0, 0.0), v(6.0, 0.0), 3.0);
    let p = sk.add_point(v(1.0, 4.0));
    sk.add_constraint(K::PointOnCurve { point: p, curve: e });
    let sp = sk.add_spline(&[v(0.0, 10.0), v(5.0, 14.0), v(10.0, 10.0)], cad_sketch::SplineKind::ControlPoints, 2);
    let q = sk.add_point(v(5.0, 13.0));
    sk.add_constraint(K::PointOnCurve { point: q, curve: sp });
    let a = sk.add_line(v(20.0, 0.0), v(30.0, 1.0));
    let b = sk.add_line(v(31.0, 3.0), v(40.0, 2.0));
    sk.add_constraint(K::Collinear { a, b });
    let m = sk.add_point(v(24.0, 3.0));
    sk.add_constraint(K::Midpoint { point: m, line: a });
    let r = solve(&mut sk);
    assert!(r.converged, "{r:?}");
    assert!(r.clusters >= 3);
    let pp = sk.point_pos(p).unwrap();
    let ec = sk.entity_curve(e).unwrap();
    assert!(cad_sketch::geom::closest_point(&ec, pp).distance < 1e-6);
    let cv = sk.entity_curve(sp).unwrap();
    let cp = cad_sketch::geom::closest_point(&cv, sk.point_pos(q).unwrap());
    assert!(cp.distance < 1e-6);
    let (a0, a1) = sk.line_endpoints(a).unwrap();
    assert!((sk.point_pos(m).unwrap() - (a0 + a1) * 0.5).length() < 1e-8);
}

#[test]
fn external_geometry_is_fixed() {
    let mut sk = Sketch::new();
    let ext = sk.add_line(v(0.0, 0.0), v(10.0, 3.0));
    sk.set_external(ext, true);
    let l = sk.add_line(v(1.0, 5.0), v(8.0, 7.0));
    sk.add_constraint(K::Parallel { a: ext, b: l });
    sk.add_dimension(K::Distance { a: l, b: ext }, 4.0);
    let r = solve(&mut sk);
    assert!(r.converged);
    assert_eq!(sk.line_endpoints(ext).unwrap(), (v(0.0, 0.0), v(10.0, 3.0)));
    assert!(r.is_entity_fully_constrained(ext));
    assert!(!r.is_entity_fully_constrained(l));
    assert_eq!(r.status, SolveStatus::UnderConstrained { dof: 2 });
}

#[test]
fn invalid_constraint_reported() {
    let mut sk = Sketch::new();
    let a = sk.add_line(v(0.0, 0.0), v(1.0, 0.0));
    let c = sk.add_circle(v(0.0, 0.0), 1.0);
    let bad = sk.add_constraint(K::Parallel { a, b: c });
    let r = solve(&mut sk);
    assert_eq!(r.invalid, vec![bad]);
}

#[test]
fn large_scale_sketch_converges() {
    let mut sk = Sketch::new();
    let l = sk.add_line(v(0.0, 0.0), v(9000.0, 100.0));
    sk.add_constraint(K::Horizontal { line: l });
    sk.add_dimension(K::Length { line: l }, 12000.0);
    let r = solve(&mut sk);
    assert!(r.converged);
    let (a, b) = sk.line_endpoints(l).unwrap();
    assert!(((b - a).length() - 12000.0).abs() < 1e-5);
    let mut sk = Sketch::new();
    let l = sk.add_line(v(0.0, 0.0), v(0.009, 0.001));
    sk.add_dimension(K::Length { line: l }, 0.005);
    assert!(solve(&mut sk).converged);
    let (a, b) = sk.line_endpoints(l).unwrap();
    assert!(((b - a).length() - 0.005).abs() < 1e-10);
}
