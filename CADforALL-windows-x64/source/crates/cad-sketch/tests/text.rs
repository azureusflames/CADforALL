//! Text entities: regions, solver integration, serde.

use cad_core::DVec2;
use cad_sketch::underlay::{with_compact_blobs, ImageUnderlay};
use cad_sketch::{regions, solve, text_regions, ConstraintKind, Geometry, Sketch};

fn png(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut e = png::Encoder::new(&mut out, w, h);
        e.set_color(png::ColorType::Rgba);
        let mut wr = e.write_header().unwrap();
        wr.write_image_data(&vec![128u8; (w * h * 4) as usize]).unwrap();
    }
    out
}

#[test]
fn ab08_regions_letters_and_counters() {
    let mut sk = Sketch::new();
    let t = sk.add_text(DVec2::new(0.0, 0.0), "AB08", 10.0);
    let rs = regions(&sk);
    // 4 letters + counters (A:1, B:2, 0:1, 8:2)
    assert_eq!(rs.len(), 10, "{:?}", rs.iter().map(|r| (r.area, r.region.holes.len())).collect::<Vec<_>>());
    let letters = text_regions(&sk, &rs, None);
    assert_eq!(letters.len(), 4);
    let holes: usize = rs.iter().filter(|r| letters.contains(&r.id)).map(|r| r.region.holes.len()).sum();
    assert_eq!(holes, 6);
    assert_eq!(text_regions(&sk, &rs, Some(&[t + 100])).len(), 0);
    for r in &rs {
        assert!(r.area > 0.1, "{}", r.area);
    }
}

#[test]
fn text_inside_rectangle_becomes_holes() {
    let mut sk = Sketch::new();
    let pts = [DVec2::new(-5.0, -5.0), DVec2::new(60.0, -5.0), DVec2::new(60.0, 20.0), DVec2::new(-5.0, 20.0)];
    let ids: Vec<u64> = pts.iter().map(|p| sk.add_point(*p)).collect();
    for i in 0..4 {
        sk.add_line_between(ids[i], ids[(i + 1) % 4]);
    }
    sk.add_text(DVec2::ZERO, "HI", 10.0);
    let rs = regions(&sk);
    let plate = rs.iter().max_by(|a, b| a.area.total_cmp(&b.area)).unwrap();
    assert_eq!(plate.region.holes.len(), 2, "H and I are holes of the plate");
    assert_eq!(text_regions(&sk, &rs, None).len(), 2);
}

#[test]
fn text_rotation_follows_horizontal_and_angle_constraints() {
    let mut sk = Sketch::new();
    let t = sk.add_text(DVec2::new(1.0, 2.0), "A", 5.0);
    if let Some(Geometry::Text(tx)) = sk.entities.get_mut(&t).map(|e| &mut e.geom) {
        tx.rotation = 0.4;
    }
    sk.add_constraint(ConstraintKind::Horizontal { line: t });
    let r = solve(&mut sk);
    assert!(!r.is_failure(), "{r}");
    let rot = sk.geometry(t).unwrap().as_text().unwrap().rotation;
    assert!(rot.sin().abs() < 1e-8, "{rot}");

    // angle of 30° to a horizontal line
    let mut sk = Sketch::new();
    let l = sk.add_line(DVec2::ZERO, DVec2::new(10.0, 0.0));
    sk.add_constraint(ConstraintKind::Horizontal { line: l });
    let t = sk.add_text(DVec2::new(0.0, 5.0), "A", 5.0);
    if let Some(Geometry::Text(tx)) = sk.entities.get_mut(&t).map(|e| &mut e.geom) {
        tx.rotation = 0.2;
    }
    sk.add_dimension(ConstraintKind::Angle { a: l, b: t, supplementary: false }, 30f64.to_radians());
    let r = solve(&mut sk);
    assert!(!r.is_failure(), "{r}");
    let rot = sk.geometry(t).unwrap().as_text().unwrap().rotation;
    assert!((rot - 30f64.to_radians()).abs() < 1e-6, "{}", rot.to_degrees());
}

#[test]
fn anchor_is_constrainable_and_text_moves() {
    let mut sk = Sketch::new();
    let t = sk.add_text(DVec2::new(1.0, 2.0), "L", 5.0);
    let anchor = sk.geometry(t).unwrap().as_text().unwrap().anchor;
    let o = sk.add_point(DVec2::ZERO);
    sk.add_constraint(ConstraintKind::Fix { entity: o, values: vec![0.0, 0.0] });
    sk.add_dimension(ConstraintKind::HorizontalDistance { a: o, b: anchor }, 20.0);
    sk.add_dimension(ConstraintKind::VerticalDistance { a: o, b: anchor }, 7.0);
    assert!(!solve(&mut sk).is_failure());
    let l = sk.text_layout(t).unwrap();
    // "L" starts at the anchor (left / baseline), its stem at x ≈ 20 + side bearing
    let xmin = l.curves().flat_map(|c| c.tessellate(1e-3)).map(|p| p.x).fold(f64::MAX, f64::min);
    assert!(xmin > 20.0 && xmin < 21.0, "{xmin}");
}

#[test]
fn serde_backward_compatible_and_roundtrip() {
    // old sketch JSON without underlays and without texts
    let old = r#"{"entities":{},"constraints":{},"next_id":1}"#;
    let sk: Sketch = serde_json::from_str(old).unwrap();
    assert!(sk.underlays.is_empty());
    // minimal text JSON (defaults for style fields)
    let json = r#"{"entities":{"1":{"id":1,"geom":{"Point":{"pos":[0.0,0.0]}}},
        "2":{"id":2,"geom":{"Text":{"anchor":1,"text":"Hi","height":4.0}}}},"constraints":{},"next_id":3}"#;
    let sk: Sketch = serde_json::from_str(json).unwrap();
    let t = sk.geometry(2).unwrap().as_text().unwrap();
    assert_eq!(t.font, "Liberation Sans");
    assert!(!sk.entity_curves(2).is_empty());
    let back: Sketch = serde_json::from_str(&serde_json::to_string(&sk).unwrap()).unwrap();
    assert_eq!(back, sk);
}

#[test]
fn text_height_expression_is_visited() {
    let mut sk = Sketch::new();
    let t = sk.add_text(DVec2::ZERO, "X", 5.0);
    if let Some(Geometry::Text(tx)) = sk.entities.get_mut(&t).map(|e| &mut e.geom) {
        tx.height_expr = "#h".into();
    }
    sk.for_each_dimension_mut(|e, ang, v| {
        assert_eq!(e, "#h");
        assert!(!ang);
        *v = 12.0;
    });
    assert_eq!(sk.geometry(t).unwrap().as_text().unwrap().height, 12.0);
}

#[test]
fn underlay_persists_in_sketch_json() {
    let mut sk = Sketch::new();
    let (u, _) = ImageUnderlay::from_bytes(sk.alloc_id(), "photo.png", png(8, 4), 40.0, DVec2::new(5.0, 5.0)).unwrap();
    sk.underlays.push(u);
    let json = serde_json::to_string(&sk).unwrap();
    assert!(json.contains("base64"));
    let back: Sketch = serde_json::from_str(&json).unwrap();
    assert_eq!(back, sk);
    let img = back.underlays[0].decode().unwrap();
    assert_eq!((img.width, img.height), (8, 4));
    let compact = with_compact_blobs(|| serde_json::to_string(&sk).unwrap());
    assert!(compact.len() < json.len() && !compact.contains("base64"));
    // underlays are not geometry
    assert!(regions(&back).is_empty());
}

#[test]
fn repeated_letters_are_all_selected() {
    let mut sk = Sketch::new();
    let t = sk.add_text(DVec2::ZERO, "CADforA", 8.0);
    if let Some(Geometry::Text(tx)) = sk.entities.get_mut(&t).map(|e| &mut e.geom) {
        tx.bold = true;
        tx.halign = cad_sketch::HAlign::Center;
    }
    let rs = regions(&sk);
    let ids = text_regions(&sk, &rs, None);
    let mut uniq = ids.clone();
    uniq.sort();
    uniq.dedup();
    assert_eq!(uniq.len(), 7, "{:?}", rs.iter().map(|r| (r.id, r.area)).collect::<Vec<_>>());
}
