use cad_core::DVec2;
use cad_sketch::{solve, ConstraintKind as K, Geometry, Sketch, SolveStatus};

fn v(x: f64, y: f64) -> DVec2 {
    DVec2::new(x, y)
}

/// Rectangle from four lines sharing corner points; returns (sketch, lines, corners).
fn rect(sk: &mut Sketch, a: DVec2, b: DVec2) -> ([u64; 4], [u64; 4]) {
    let p = [sk.add_point(a), sk.add_point(v(b.x, a.y)), sk.add_point(b), sk.add_point(v(a.x, b.y))];
    let l = [
        sk.add_line_between(p[0], p[1]),
        sk.add_line_between(p[1], p[2]),
        sk.add_line_between(p[2], p[3]),
        sk.add_line_between(p[3], p[0]),
    ];
    (l, p)
}

#[test]
fn rectangle_fully_constrained() {
    let mut sk = Sketch::new();
    let (l, p) = rect(&mut sk, v(0.3, -0.2), v(48.0, 21.0));
    sk.add_constraint(K::Horizontal { line: l[0] });
    sk.add_constraint(K::Horizontal { line: l[2] });
    sk.add_constraint(K::Vertical { line: l[1] });
    sk.add_constraint(K::Vertical { line: l[3] });
    let r = solve(&mut sk);
    assert_eq!(r.status, SolveStatus::UnderConstrained { dof: 4 });
    sk.add_dimension(K::Length { line: l[0] }, 50.0);
    sk.add_dimension(K::Length { line: l[1] }, 20.0);
    sk.fix(p[0]);
    let r = solve(&mut sk);
    assert_eq!(r.status, SolveStatus::FullyConstrained, "{r:?}");
    assert_eq!(r.dof, 0);
    let (a, b) = sk.line_endpoints(l[0]).unwrap();
    assert!(((b - a).length() - 50.0).abs() < 1e-7);
    assert!((a.y - b.y).abs() < 1e-8);
    let (a, b) = sk.line_endpoints(l[1]).unwrap();
    assert!(((b - a).length() - 20.0).abs() < 1e-7);
    for id in l.iter().chain(p.iter()) {
        assert!(r.is_entity_fully_constrained(*id));
    }
    assert_eq!(r.to_string(), "Fully constrained");
}

#[test]
fn over_constrained_detected() {
    let mut sk = Sketch::new();
    let l = sk.add_line(v(0.0, 0.0), v(10.0, 1.0));
    sk.add_constraint(K::Horizontal { line: l });
    sk.add_dimension(K::Length { line: l }, 10.0);
    let Geometry::Line { p1, p2 } = sk.entities[&l].geom.clone() else { panic!() };
    let c1 = sk.add_dimension(K::HorizontalDistance { a: p1, b: p2 }, 12.0);
    let r = solve(&mut sk);
    match &r.status {
        SolveStatus::OverConstrained { conflicting } => assert!(conflicting.contains(&c1), "{conflicting:?}"),
        s => panic!("{s:?}"),
    }
    assert!(r.is_failure());
}

#[test]
fn redundant_but_consistent() {
    let mut sk = Sketch::new();
    let l = sk.add_line(v(0.0, 0.0), v(10.0, 1.0));
    let a = sk.add_constraint(K::Horizontal { line: l });
    let Geometry::Line { p1, p2 } = sk.entities[&l].geom.clone() else { panic!() };
    let b = sk.add_constraint(K::HorizontalPoints { a: p1, b: p2 });
    let r = solve(&mut sk);
    assert_eq!(r.status, SolveStatus::UnderConstrained { dof: 3 });
    assert!(r.redundant.contains(&a) && r.redundant.contains(&b));
}
