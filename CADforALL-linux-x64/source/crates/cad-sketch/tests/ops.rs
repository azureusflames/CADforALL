use cad_core::DVec2;
use cad_sketch::ops;
use cad_sketch::{regions, solve, ConstraintKind as K, Geometry, Sketch, SolveStatus};
use std::f64::consts::PI;

fn v(x: f64, y: f64) -> DVec2 {
    DVec2::new(x, y)
}

fn corner_of(sk: &Sketch, l: u64) -> u64 {
    match sk.entities[&l].geom {
        Geometry::Line { p1, .. } => p1,
        _ => panic!(),
    }
}

#[test]
fn rectangle_tool_dof() {
    let mut sk = Sketch::new();
    let l = ops::rectangle(&mut sk, v(0.0, 0.0), v(10.0, 5.0));
    assert_eq!(solve(&mut sk).status, SolveStatus::UnderConstrained { dof: 4 });
    sk.add_dimension(K::Length { line: l[0] }, 12.0);
    sk.add_dimension(K::Length { line: l[1] }, 6.0);
    sk.fix(corner_of(&sk, l[0]));
    assert_eq!(solve(&mut sk).status, SolveStatus::FullyConstrained);
    assert!((regions(&sk)[0].area - 72.0).abs() < 1e-6);
}

#[test]
fn center_rectangle_dof() {
    let mut sk = Sketch::new();
    let (_, c) = ops::center_rectangle(&mut sk, v(1.0, 1.0), v(5.0, 3.0));
    let r = solve(&mut sk);
    assert_eq!(r.status, SolveStatus::UnderConstrained { dof: 4 }, "{r:?}");
    assert!(r.redundant.is_empty());
    assert_eq!(sk.point_pos(c).unwrap(), v(1.0, 1.0));
    assert_eq!(regions(&sk).len(), 1); // diagonals are construction
}

#[test]
fn slot_and_polygon_dof() {
    let mut sk = Sketch::new();
    let s = ops::slot(&mut sk, v(0.0, 0.0), v(10.0, 0.0), 4.0).unwrap();
    let r = solve(&mut sk);
    assert_eq!(r.status, SolveStatus::UnderConstrained { dof: 5 }, "{r:?}");
    let rs = regions(&sk);
    assert_eq!(rs.len(), 1);
    assert!((rs[0].area - (40.0 + PI * 4.0)).abs() < 1e-2);
    assert_eq!(s.arcs.len(), 2);

    for inscribed in [true, false] {
        let mut sk = Sketch::new();
        let p = ops::polygon(&mut sk, v(0.0, 0.0), v(5.0, 0.0), 6, inscribed).unwrap();
        let r = solve(&mut sk);
        assert_eq!(r.status, SolveStatus::UnderConstrained { dof: 4 }, "{r:?}");
        let expected = if inscribed { 1.5 * 3f64.sqrt() * 25.0 } else { 2.0 * 3f64.sqrt() * 25.0 };
        assert!((regions(&sk)[0].area - expected).abs() < 1e-6);
        assert_eq!(p.lines.len(), 6);
    }
}

#[test]
fn fillet_corner() {
    let mut sk = Sketch::new();
    let l = ops::rectangle(&mut sk, v(0.0, 0.0), v(10.0, 10.0));
    let corner = corner_of(&sk, l[1]); // (10, 0)
    let arc = ops::fillet(&mut sk, corner, 2.0).unwrap();
    let r = solve(&mut sk);
    assert!(r.converged, "{r:?}");
    let (c, rad) = sk.circle_of(arc).unwrap();
    assert!((rad - 2.0).abs() < 1e-8);
    assert!((c - v(8.0, 2.0)).length() < 1e-7);
    let rs = regions(&sk);
    assert_eq!(rs.len(), 1);
    assert!((rs[0].area - (100.0 - 4.0 + PI)).abs() < 1e-3);
    assert_eq!(rs[0].region.outer.segments.len(), 5);
}

#[test]
fn chamfer_corner() {
    let mut sk = Sketch::new();
    let l = ops::rectangle(&mut sk, v(0.0, 0.0), v(10.0, 10.0));
    let corner = corner_of(&sk, l[0]);
    ops::chamfer(&mut sk, corner, 2.0, 3.0).unwrap();
    assert!(solve(&mut sk).converged);
    assert!((regions(&sk)[0].area - 97.0).abs() < 1e-6);
}

#[test]
fn trim_line_between_intersections() {
    let mut sk = Sketch::new();
    let h = sk.add_line(v(0.0, 0.0), v(10.0, 0.0));
    sk.add_line(v(3.0, -2.0), v(3.0, 2.0));
    sk.add_line(v(7.0, -2.0), v(7.0, 2.0));
    let rest = ops::trim(&mut sk, h, v(5.0, 0.1)).unwrap();
    assert_eq!(rest.len(), 2);
    let (a0, a1) = sk.line_endpoints(rest[0]).unwrap();
    let (b0, b1) = sk.line_endpoints(rest[1]).unwrap();
    assert!((a0 - v(0.0, 0.0)).length() < 1e-9 && (a1 - v(3.0, 0.0)).length() < 1e-9);
    assert!((b0 - v(7.0, 0.0)).length() < 1e-9 && (b1 - v(10.0, 0.0)).length() < 1e-9);
    assert!(solve(&mut sk).converged);
    // trimming an end piece shortens; trimming a lone piece deletes
    let rest = ops::trim(&mut sk, rest[0], v(1.0, 0.0)).unwrap();
    assert!(rest.is_empty());
}

#[test]
fn trim_circle_to_arc() {
    let mut sk = Sketch::new();
    let c = sk.add_circle(v(0.0, 0.0), 5.0);
    sk.add_line(v(-10.0, 0.0), v(10.0, 0.0));
    let rest = ops::trim(&mut sk, c, v(0.0, -5.0)).unwrap();
    assert_eq!(rest, vec![c]);
    let Geometry::Arc { start, end, ccw, .. } = sk.entities[&c].geom else { panic!() };
    assert!(ccw);
    assert!((sk.point_pos(start).unwrap() - v(5.0, 0.0)).length() < 1e-9);
    assert!((sk.point_pos(end).unwrap() - v(-5.0, 0.0)).length() < 1e-9);
    assert!(solve(&mut sk).converged);
    // the upper half and the line now form one closed region (half disk)
    let rs = regions(&sk);
    assert_eq!(rs.len(), 1);
    assert!((rs[0].area - PI * 12.5).abs() < 0.01);
}

#[test]
fn extend_and_split() {
    let mut sk = Sketch::new();
    let l = sk.add_line(v(0.0, 0.0), v(4.0, 0.0));
    sk.add_line(v(10.0, -5.0), v(10.0, 5.0));
    ops::extend(&mut sk, l, v(3.9, 0.0)).unwrap();
    let (_, b) = sk.line_endpoints(l).unwrap();
    assert!((b - v(10.0, 0.0)).length() < 1e-9);
    let [a, n] = ops::split_at(&mut sk, l, v(5.0, 1.0)).unwrap();
    assert_eq!(sk.line_endpoints(a).unwrap().1, v(5.0, 0.0));
    assert_eq!(sk.line_endpoints(n).unwrap().0, v(5.0, 0.0));
    assert!(solve(&mut sk).converged);
}

#[test]
fn offset_closed_rectangle() {
    let mut sk = Sketch::new();
    let l = ops::rectangle(&mut sk, v(0.0, 0.0), v(10.0, 10.0));
    let new = ops::offset(&mut sk, &l, 1.0).unwrap(); // left of CCW loop = inward
    assert_eq!(new.len(), 4);
    let r = solve(&mut sk);
    assert!(r.converged, "{r:?}");
    let rs = regions(&sk);
    assert_eq!(rs.len(), 2);
    // inner square (8 x 8) and the ring between the squares (100 - 64)
    let mut a: Vec<f64> = rs.iter().map(|r| r.area).collect();
    a.sort_by(|x, y| x.total_cmp(y));
    assert!((a[0] - 36.0).abs() < 1e-6 && (a[1] - 64.0).abs() < 1e-6, "{a:?}");
    assert!(rs.iter().any(|r| r.region.holes.len() == 1));
}

#[test]
fn mirror_and_patterns() {
    let mut sk = Sketch::new();
    let axis = sk.add_line(v(0.0, -10.0), v(0.0, 10.0));
    let arc = sk.add_arc(v(3.0, 0.0), v(5.0, 0.0), v(3.0, 2.0), true);
    let c = sk.add_circle(v(4.0, 4.0), 1.0);
    sk.fix(axis);
    let m = ops::mirror(&mut sk, &[arc, c], axis).unwrap();
    assert_eq!(m.len(), 2);
    let ca = sk.entity_curve(arc).unwrap();
    let cm = sk.entity_curve(m[0]).unwrap();
    let mid = ca.point_at(0.5);
    let mm = cm.point_at(0.5);
    assert!((mm - v(-mid.x, mid.y)).length() < 1e-9);
    // mirrored copy stays mirrored after the original moves
    let (cpt, _) = sk.circle_of(c).unwrap();
    let _ = cpt;
    let r = cad_sketch::drag_entity(&mut sk, c, v(4.0, 4.0), v(6.0, 5.0));
    assert!(r.converged);
    let (o1, r1) = sk.circle_of(c).unwrap();
    let (o2, r2) = sk.circle_of(m[1]).unwrap();
    assert!((o2 - v(-o1.x, o1.y)).length() < 1e-7 && (r1 - r2).abs() < 1e-9);

    let lp = ops::linear_pattern(&mut sk, &[c], v(0.0, 10.0), 3);
    assert_eq!(lp.len(), 2);
    let (o3, _) = sk.circle_of(lp[1][0]).unwrap();
    assert!((o3 - (o1 + v(0.0, 20.0))).length() < 1e-9);
    let cp = ops::circular_pattern(&mut sk, &[c], DVec2::ZERO, 4, 2.0 * PI);
    let (o4, _) = sk.circle_of(cp[0][0]).unwrap();
    assert!((o4 - v(-o1.y, o1.x)).length() < 1e-9);
}

#[test]
fn delete_cascades() {
    let mut sk = Sketch::new();
    let l = ops::rectangle(&mut sk, v(0.0, 0.0), v(10.0, 10.0));
    let n0 = sk.entities.len();
    let p = corner_of(&sk, l[0]);
    let deleted = ops::delete_entity(&mut sk, p);
    // the corner point, the two lines using it; constraints on those lines are gone
    assert!(deleted.contains(&l[0]) && deleted.contains(&l[3]));
    assert_eq!(sk.entities.len(), n0 - 3);
    assert!(sk.constraints.values().all(|c| c.kind.refs().iter().all(|r| sk.entities.contains_key(r))));
    // deleting a line removes its unshared end point only
    let lone = sk.add_line(v(20.0, 0.0), v(30.0, 0.0));
    let before = sk.entities.len();
    ops::delete_entity(&mut sk, lone);
    assert_eq!(sk.entities.len(), before - 3);
}

#[test]
fn arc_tools() {
    let mut sk = Sketch::new();
    let a = ops::arc_3pt(&mut sk, v(5.0, 0.0), v(0.0, 5.0), v(-5.0, 0.0)).unwrap();
    let (c, r) = sk.circle_of(a).unwrap();
    assert!(c.length() < 1e-9 && (r - 5.0).abs() < 1e-9);
    assert!(matches!(sk.entities[&a].geom, Geometry::Arc { ccw: true, .. }));
    let ci = ops::circle_3pt(&mut sk, v(1.0, 0.0), v(0.0, 1.0), v(-1.0, 0.0)).unwrap();
    assert!((sk.circle_of(ci).unwrap().1 - 1.0).abs() < 1e-9);
    let ca = ops::center_point_arc(&mut sk, v(0.0, 0.0), v(2.0, 0.0), v(0.0, 7.0), true).unwrap();
    let cv = sk.entity_curve(ca).unwrap();
    assert!((cv.end() - v(0.0, 2.0)).length() < 1e-9);
    let cl = ops::construction_line(&mut sk, v(0.0, 0.0), v(1.0, 1.0));
    assert!(sk.entities[&cl].construction);
}
