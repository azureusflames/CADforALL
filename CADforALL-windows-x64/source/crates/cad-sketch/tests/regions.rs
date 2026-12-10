use cad_core::DVec2;
use cad_geom::Curve2;
use cad_sketch::{analyze_regions, regions, Sketch, SketchRegion};
use std::f64::consts::PI;

fn v(x: f64, y: f64) -> DVec2 {
    DVec2::new(x, y)
}

fn rect(sk: &mut Sketch, a: DVec2, b: DVec2) -> [u64; 4] {
    let p = [sk.add_point(a), sk.add_point(v(b.x, a.y)), sk.add_point(b), sk.add_point(v(a.x, b.y))];
    [
        sk.add_line_between(p[0], p[1]),
        sk.add_line_between(p[1], p[2]),
        sk.add_line_between(p[2], p[3]),
        sk.add_line_between(p[3], p[0]),
    ]
}

fn check_orientation(r: &SketchRegion) {
    assert!(r.region.outer.signed_area(0.001) > 0.0, "outer must be CCW");
    for h in &r.region.holes {
        assert!(h.signed_area(0.001) < 0.0, "holes must be CW");
    }
    // loops are head-to-tail
    for l in std::iter::once(&r.region.outer).chain(r.region.holes.iter()) {
        let n = l.segments.len();
        for i in 0..n {
            let (a, b) = (&l.segments[i].curve, &l.segments[(i + 1) % n].curve);
            assert!((a.end() - b.start()).length() < 1e-6, "gap in loop");
        }
    }
}

#[test]
fn single_rectangle() {
    let mut sk = Sketch::new();
    let l = rect(&mut sk, v(0.0, 0.0), v(10.0, 5.0));
    let rs = regions(&sk);
    assert_eq!(rs.len(), 1);
    assert!((rs[0].area - 50.0).abs() < 1e-9);
    assert_eq!(rs[0].region.outer.segments.len(), 4);
    let mut src: Vec<u64> = rs[0].region.outer.segments.iter().map(|s| s.source).collect();
    src.sort();
    assert_eq!(src, l.to_vec());
    check_orientation(&rs[0]);
}

#[test]
fn single_circle_and_annulus() {
    let mut sk = Sketch::new();
    let c = sk.add_circle(v(1.0, 2.0), 5.0);
    let rs = regions(&sk);
    assert_eq!(rs.len(), 1);
    assert!(matches!(rs[0].region.outer.segments[0].curve, Curve2::Circle { .. }));
    assert_eq!(rs[0].region.outer.segments[0].source, c);
    assert!((rs[0].area - PI * 25.0).abs() < 0.01);
    let c2 = sk.add_circle(v(1.0, 2.0), 2.0);
    let rs = regions(&sk);
    assert_eq!(rs.len(), 2);
    let annulus = rs.iter().find(|r| !r.region.holes.is_empty()).unwrap();
    assert!((annulus.area - PI * 21.0).abs() < 0.02);
    assert_eq!(annulus.region.holes[0].segments[0].source, c2);
    for r in &rs {
        check_orientation(r);
    }
}

#[test]
fn overlapping_rectangles_three_regions() {
    let mut sk = Sketch::new();
    rect(&mut sk, v(0.0, 0.0), v(10.0, 10.0));
    rect(&mut sk, v(5.0, 5.0), v(15.0, 15.0));
    let rs = regions(&sk);
    assert_eq!(rs.len(), 3);
    let mut areas: Vec<f64> = rs.iter().map(|r| r.area).collect();
    areas.sort_by(|a, b| a.total_cmp(b));
    assert!((areas[0] - 25.0).abs() < 1e-9 && (areas[1] - 75.0).abs() < 1e-9 && (areas[2] - 75.0).abs() < 1e-9);
    for r in &rs {
        check_orientation(r);
    }
}

#[test]
fn rectangles_touching_at_corner() {
    let mut sk = Sketch::new();
    rect(&mut sk, v(0.0, 0.0), v(10.0, 10.0));
    rect(&mut sk, v(10.0, 10.0), v(20.0, 20.0));
    let rs = regions(&sk);
    assert_eq!(rs.len(), 2);
    assert!(rs.iter().all(|r| (r.area - 100.0).abs() < 1e-9));
}

#[test]
fn circles_tangent_externally() {
    let mut sk = Sketch::new();
    sk.add_circle(v(0.0, 0.0), 5.0);
    sk.add_circle(v(8.0, 0.0), 3.0);
    let rs = regions(&sk);
    assert_eq!(rs.len(), 2);
}

#[test]
fn t_junction_splits_rectangle() {
    let mut sk = Sketch::new();
    rect(&mut sk, v(0.0, 0.0), v(10.0, 10.0));
    sk.add_line(v(4.0, 0.0), v(4.0, 10.0)); // ends exactly on the rectangle
    sk.add_line(v(7.0, 10.0), v(7.0, 14.0)); // dangling stub
    let ra = analyze_regions(&sk);
    assert_eq!(ra.regions.len(), 2);
    let mut a: Vec<f64> = ra.regions.iter().map(|r| r.area).collect();
    a.sort_by(|x, y| x.total_cmp(y));
    assert!((a[0] - 40.0).abs() < 1e-9 && (a[1] - 60.0).abs() < 1e-9);
    assert_eq!(ra.dangling.len(), 1);
}

#[test]
fn collinear_overlap_is_merged() {
    let mut sk = Sketch::new();
    rect(&mut sk, v(0.0, 0.0), v(10.0, 10.0));
    sk.add_line(v(2.0, 0.0), v(8.0, 0.0)); // lies on the bottom edge
    let rs = regions(&sk);
    assert_eq!(rs.len(), 1);
    assert!((rs[0].area - 100.0).abs() < 1e-9);
}

#[test]
fn circle_cut_by_line_and_stable_ids() {
    let mut sk = Sketch::new();
    sk.add_circle(v(0.0, 0.0), 5.0);
    sk.add_line(v(-8.0, 1.0), v(8.0, 1.0));
    let rs = regions(&sk);
    assert_eq!(rs.len(), 2);
    assert_ne!(rs[0].id, rs[1].id);
    let total: f64 = rs.iter().map(|r| r.area).sum();
    assert!((total - PI * 25.0).abs() < 0.02);
    // ids survive a re-run and a small move
    let ids: Vec<u64> = rs.iter().map(|r| r.id).collect();
    let pts: Vec<u64> = sk.entities.values().filter(|e| e.geom.is_point()).map(|e| e.id).collect();
    for p in pts {
        let q = sk.point_pos(p).unwrap();
        sk.set_point_pos(p, q + v(0.1, 0.05));
    }
    let ids2: Vec<u64> = regions(&sk).iter().map(|r| r.id).collect();
    assert_eq!(ids, ids2);
    for r in &rs {
        check_orientation(r);
        // sample point inside the region outer loop
        assert!(r.sample_point.length() < 5.0);
    }
}

#[test]
fn construction_ignored_and_chains() {
    let mut sk = Sketch::new();
    let l = rect(&mut sk, v(0.0, 0.0), v(10.0, 10.0));
    let d = sk.add_line(v(0.0, 0.0), v(10.0, 10.0));
    sk.set_construction(d, true);
    let open = sk.add_line(v(20.0, 0.0), v(30.0, 0.0));
    let ra = analyze_regions(&sk);
    assert_eq!(ra.regions.len(), 1);
    assert_eq!(ra.chains.len(), 2);
    let closed = ra.chains.iter().find(|c| c.closed).unwrap();
    let mut ls = l.to_vec();
    ls.sort();
    assert_eq!(closed.entities, ls);
    assert!(ra.chains.iter().any(|c| !c.closed && c.entities == vec![open]));
}

#[test]
fn arc_and_line_profile_slot_like() {
    let mut sk = Sketch::new();
    // D shape: arc from (0,-5) ccw to (0,5) around origin, closed by a line
    let c = sk.add_point(v(0.0, 0.0));
    let s = sk.add_point(v(0.0, -5.0));
    let e = sk.add_point(v(0.0, 5.0));
    sk.add_arc_between(c, s, e, true);
    sk.add_line_between(e, s);
    let rs = regions(&sk);
    assert_eq!(rs.len(), 1);
    assert!((rs[0].area - PI * 12.5).abs() < 0.01);
    check_orientation(&rs[0]);
}

#[test]
fn ellipse_and_spline_regions() {
    let mut sk = Sketch::new();
    sk.add_ellipse(v(0.0, 0.0), v(6.0, 0.0), 3.0);
    let rs = regions(&sk);
    assert_eq!(rs.len(), 1);
    assert!((rs[0].area - PI * 18.0).abs() < 0.05);
    // spline closed by a line
    let mut sk = Sketch::new();
    let pts = [v(0.0, 0.0), v(3.0, 4.0), v(7.0, 3.0), v(10.0, 0.0)];
    let sp = sk.add_spline(&pts, cad_sketch::SplineKind::Interpolating, 3);
    let ids = match &sk.entities[&sp].geom {
        cad_sketch::Geometry::Spline { points, .. } => points.clone(),
        _ => unreachable!(),
    };
    sk.add_line_between(ids[3], ids[0]);
    let rs = regions(&sk);
    assert_eq!(rs.len(), 1);
    assert!(rs[0].area > 10.0);
    check_orientation(&rs[0]);
    // a line crossing the ellipse splits it
    let mut sk = Sketch::new();
    sk.add_ellipse(v(0.0, 0.0), v(6.0, 0.0), 3.0);
    sk.add_line(v(0.0, -5.0), v(0.0, 5.0));
    let rs = regions(&sk);
    assert_eq!(rs.len(), 2);
    assert!((rs[0].area - PI * 9.0).abs() < 0.05);
}
