use cad_core::DVec2;
use cad_sketch::infer::{best_snap, infer_snaps, InferOptions, SnapKind};
use cad_sketch::{ops, solve, ConstraintKind as K, Geometry, Sketch};

fn v(x: f64, y: f64) -> DVec2 {
    DVec2::new(x, y)
}

#[test]
fn snaps_endpoint_midpoint_center_curve() {
    let mut sk = Sketch::new();
    let l = sk.add_line(v(0.0, 0.0), v(10.0, 0.0));
    let c = sk.add_circle(v(20.0, 0.0), 3.0);
    let o = InferOptions::new(0.5);
    let s = best_snap(&sk, v(0.2, 0.1), &o).unwrap();
    assert_eq!(s.kind, SnapKind::Endpoint);
    let s = best_snap(&sk, v(5.1, 0.2), &o).unwrap();
    assert_eq!(s.kind, SnapKind::Midpoint);
    assert_eq!(s.targets, vec![l]);
    assert_eq!(s.constraints(99, None), vec![K::Midpoint { point: 99, line: l }]);
    let s = best_snap(&sk, v(20.1, 0.1), &o).unwrap();
    assert_eq!(s.kind, SnapKind::Center);
    let s = best_snap(&sk, v(20.0, 3.2), &o).unwrap();
    assert_eq!(s.kind, SnapKind::OnCurve);
    assert_eq!(s.targets, vec![c]);
    assert!((s.position - v(20.0, 3.0)).length() < 1e-9);
    // alignment with an existing point
    let all = infer_snaps(&sk, v(10.2, 25.0), &InferOptions::new(0.5));
    assert!(all.iter().any(|s| s.kind == SnapKind::VerticalAlign && s.position.x == 10.0));
}

#[test]
fn snaps_relative_to_anchor() {
    let mut sk = Sketch::new();
    let l = sk.add_line(v(0.0, 0.0), v(10.0, 0.0));
    let Geometry::Line { p2, .. } = sk.entities[&l].geom else { panic!() };
    let mut o = InferOptions::new(0.5);
    o.anchor = Some(p2);
    let all = infer_snaps(&sk, v(10.2, 6.0), &o);
    let perp = all.iter().find(|s| s.kind == SnapKind::Perpendicular).unwrap();
    assert!((perp.position - v(10.0, 6.0)).length() < 1e-9);
    assert!(all.iter().any(|s| s.kind == SnapKind::Vertical));
    assert_eq!(perp.constraints(50, Some(51)), vec![K::Perpendicular { a: 51, b: l }]);
    let s = best_snap(&sk, v(16.0, 0.3), &o).unwrap();
    assert_eq!(s.kind, SnapKind::Horizontal);
}

#[test]
fn serde_round_trip() {
    let mut sk = Sketch::new();
    let l = ops::rectangle(&mut sk, v(0.0, 0.0), v(10.0, 5.0));
    sk.add_dimension_expr(K::Length { line: l[0] }, "#width", 10.0);
    let corner = match sk.entities[&l[1]].geom {
        Geometry::Line { p1, .. } => p1,
        _ => 0,
    };
    ops::fillet(&mut sk, corner, 1.0).unwrap();
    sk.add_ellipse(v(30.0, 0.0), v(35.0, 0.0), 2.0);
    sk.add_spline(&[v(0.0, 20.0), v(5.0, 25.0), v(10.0, 20.0)], cad_sketch::SplineKind::Interpolating, 3);
    let fixed = sk.add_point(v(-5.0, -5.0));
    sk.fix(fixed);
    solve(&mut sk);
    let json = serde_json::to_string(&sk).unwrap();
    let back: Sketch = serde_json::from_str(&json).unwrap();
    // structure is identical; floats round-trip to within serde_json's (non-exact) float parsing
    assert_eq!(back.constraints, sk.constraints);
    assert_eq!(back.entities.len(), sk.entities.len());
    for (id, e) in &sk.entities {
        let b = &back.entities[id];
        assert_eq!((b.construction, b.external), (e.construction, e.external));
        match (&e.geom, &b.geom) {
            (Geometry::Point { pos: p }, Geometry::Point { pos: q }) => assert!((*p - *q).length() <= 1e-12 * p.length().max(1.0)),
            (x, y) => assert_eq!(x, y),
        }
    }
    assert_eq!(back.next_id, sk.next_id);
    // model hook: dimensions are visited with their expressions
    let mut seen = Vec::new();
    let mut b2 = back.clone();
    b2.for_each_dimension_mut(|e, ang, val| {
        seen.push((e.to_string(), ang));
        if e == "#width" {
            *val = 20.0;
        }
    });
    assert!(seen.iter().any(|(e, a)| e == "#width" && !a));
    assert!(solve(&mut b2).converged);
    let (a, b) = b2.line_endpoints(l[0]).unwrap();
    assert!(((b - a).length() - 20.0).abs() < 1e-6);
}
