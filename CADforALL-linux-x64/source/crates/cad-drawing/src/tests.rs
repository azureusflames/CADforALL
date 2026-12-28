//! End-to-end view computation and export tests.

use crate::annotation::{AnchorPoint, AnnotationKind, LinearOrientation};
use crate::test_meshes::{block_with_hole, cube, tube};
use crate::*;
use cad_core::DVec2;

fn front_view(mesh: cad_mesh::Mesh, hidden: bool) -> ViewGeometry {
    let mut d = Drawing::new(Sheet::default());
    let v = d.add_base_view(ViewOrientation::Front, DVec2::new(100.0, 150.0), 1.0);
    d.view_mut(v).unwrap().show_hidden = hidden;
    d.compute_view(v, &[SourceBody::new(mesh)]).unwrap()
}

#[test]
fn box_front_view_has_four_visible_lines() {
    let g = front_view(cube(20.0, 10.0, 30.0), true);
    assert_eq!(g.visible.len(), 4, "{:?}", g.visible);
    assert!(g.hidden.is_empty(), "{:?}", g.hidden);
    assert!(g.silhouettes.is_empty());
    let total: f64 = g.visible.iter().map(|l| l.length()).sum();
    assert!((total - 100.0).abs() < 1e-6);
}

#[test]
fn block_with_hole_shows_hidden_lines() {
    let g = front_view(block_with_hole(20.0, 10.0, 4.0, 32), true);
    assert_eq!(g.visible.len(), 4, "{:?}", g.visible);
    assert_eq!(g.hidden.len(), 2, "{:?}", g.hidden);
    for h in &g.hidden {
        assert!(h.points.iter().all(|p| (p.x.abs() - 4.0).abs() < 1e-6), "{h:?}");
        assert!((h.length() - 10.0).abs() < 1e-6);
    }
    let without = front_view(block_with_hole(20.0, 10.0, 4.0, 32), false);
    assert!(without.hidden.is_empty());
}

#[test]
fn top_view_of_block_shows_hole_circle() {
    let mut d = Drawing::new(Sheet::default());
    let front = d.add_base_view(ViewOrientation::Front, DVec2::new(100.0, 100.0), 1.0);
    let top = d.add_projected_view(front, Side::Above, DVec2::new(100.0, 200.0)).unwrap();
    let g = d.compute_view(top, &[SourceBody::new(block_with_hole(20.0, 10.0, 4.0, 32))]).unwrap();
    let circle_len: f64 = g.visible.iter().filter(|l| l.points.iter().all(|p| p.length() < 4.5)).map(|l| l.length()).sum();
    assert!((circle_len - 2.0 * 32.0 * 4.0 * (std::f64::consts::PI / 32.0).sin()).abs() < 1e-6, "{circle_len}");
}

#[test]
fn tube_section_has_hatch_regions() {
    let mut d = Drawing::new(Sheet::default());
    let front = d.add_base_view(ViewOrientation::Front, DVec2::new(100.0, 100.0), 1.0);
    let sec = d.add_section_view(front, [DVec2::new(0.0, -30.0), DVec2::new(0.0, 30.0)], DVec2::new(200.0, 100.0), "A").unwrap();
    let g = d.compute_view(sec, &[SourceBody::new(tube(10.0, 6.0, 20.0, 64))]).unwrap();
    assert_eq!(g.section_hatch_regions.len(), 1);
    let r = &g.section_hatch_regions[0];
    assert_eq!(r.loops.len(), 2);
    assert!((r.area() - 160.0).abs() < 1e-6, "{}", r.area());
    assert!(!r.hatch_lines(1.0).is_empty());
    // Top and bottom (wall tops merge with the far inner circle edges) + 4 verticals.
    assert_eq!(g.visible.len(), 6, "{:?}", g.visible);
}

#[test]
fn detail_view_is_cropped() {
    let mut d = Drawing::new(Sheet::default());
    let front = d.add_base_view(ViewOrientation::Front, DVec2::new(100.0, 100.0), 1.0);
    let det = d.add_detail_view(front, DVec2::new(10.0, 15.0), 5.0, DVec2::new(250.0, 100.0), 4.0, "B").unwrap();
    let g = d.compute_view(det, &[SourceBody::new(cube(20.0, 10.0, 30.0))]).unwrap();
    assert_eq!(g.visible.len(), 2);
    assert!(g.visible.iter().all(|l| l.points.iter().all(|p| p.length() <= 5.0 + 1e-9)));
}

fn sample_drawing() -> (Drawing, Vec<SourceBody>) {
    let mut d = Drawing::new(Sheet::new(SheetSize::A4, Orientation::Landscape));
    d.title_block.title = "Bracket <test> & co".into();
    let front = d.add_base_view(ViewOrientation::Front, DVec2::new(80.0, 120.0), 2.0);
    d.view_mut(front).unwrap().show_hidden = true;
    d.add_projected_view(front, Side::Right, DVec2::new(170.0, 120.0)).unwrap();
    d.add_section_view(front, [DVec2::new(0.0, -10.0), DVec2::new(0.0, 10.0)], DVec2::new(240.0, 120.0), "A").unwrap();
    d.add_base_view(ViewOrientation::Isometric, DVec2::new(80.0, 50.0), 1.0);
    d.add_annotation(
        Some(front),
        AnnotationKind::Linear { p1: AnchorPoint::new(-10.0, 5.0), p2: AnchorPoint::new(10.0, 5.0), orientation: LinearOrientation::Horizontal, offset: 8.0, text_override: None },
    );
    d.add_annotation(Some(front), AnnotationKind::Diameter { center: AnchorPoint::new(0.0, 0.0), on_circle: AnchorPoint::new(3.0, 3.0), text_override: None });
    d.add_annotation(Some(front), AnnotationKind::Centerline { p1: AnchorPoint::new(0.0, -5.0), p2: AnchorPoint::new(0.0, 5.0) });
    d.add_annotation(None, AnnotationKind::Note { position: AnchorPoint::new(30.0, 30.0), text: "ALL EDGES (0.5)\\x".into(), height: 0.0 });
    (d, vec![SourceBody::new(block_with_hole(20.0, 10.0, 4.0, 32))])
}

#[test]
fn svg_export_is_well_formed() {
    let (d, bodies) = sample_drawing();
    let svg = d.to_svg(&bodies).unwrap();
    let mut reader = quick_xml::Reader::from_str(&svg);
    let (mut elements, mut texts) = (0, 0);
    loop {
        match reader.read_event().expect("valid xml") {
            quick_xml::events::Event::Eof => break,
            quick_xml::events::Event::Start(e) | quick_xml::events::Event::Empty(e) => {
                elements += 1;
                if e.name().as_ref() == "text" {
                    texts += 1;
                }
            }
            _ => {}
        }
    }
    assert!(elements > 50 && texts > 5, "{elements} {texts}");
    assert!(svg.contains("class=\"hidden\"") && svg.contains("&amp;"));
}

#[test]
fn pdf_export_has_valid_structure() {
    let (d, bodies) = sample_drawing();
    let pdf = d.to_pdf(&bodies).unwrap();
    assert!(pdf.starts_with(b"%PDF-1.4"));
    let text = String::from_utf8_lossy(&pdf).to_string();
    assert!(text.trim_end().ends_with("%%EOF"));
    let sx = text.rfind("startxref").unwrap();
    let xref_off: usize = text[sx + 9..].trim().lines().next().unwrap().parse().unwrap();
    assert_eq!(&pdf[xref_off..xref_off + 4], b"xref");
    // Every xref entry points at "N 0 obj".
    let entries: Vec<usize> = std::str::from_utf8(&pdf[xref_off..]).unwrap().lines().skip(3).take(5).map(|l| l[..10].parse().unwrap()).collect();
    for (i, off) in entries.iter().enumerate() {
        assert!(pdf[*off..].starts_with(format!("{} 0 obj", i + 1).as_bytes()));
    }
    // Stream length matches.
    let ls = text.find("/Length ").unwrap();
    let len: usize = text[ls + 8..].split_whitespace().next().unwrap().parse().unwrap();
    let start = text.find("stream\n").unwrap() + 7;
    assert_eq!(&text[start + len..start + len + 9], "endstream");
}

#[test]
fn dxf_export_has_layers_and_entities() {
    let (d, bodies) = sample_drawing();
    let dxf = d.to_dxf(&bodies).unwrap();
    let lines: Vec<&str> = dxf.lines().collect();
    assert_eq!(lines.len() % 2, 0, "group code/value pairs");
    assert!(lines.chunks(2).all(|p| p[0].trim().parse::<i32>().is_ok()));
    assert!(dxf.contains("AC1009") && dxf.contains("HIDDEN") && dxf.contains("DASHED"));
    assert!(lines.chunks(2).filter(|p| p[0].trim() == "0" && p[1] == "LINE").count() > 20);
    assert!(dxf.trim_end().ends_with("EOF"));
}

#[test]
fn drawing_serde_roundtrip() {
    let (d, _) = sample_drawing();
    let s = serde_json::to_string(&d).unwrap();
    let back: Drawing = serde_json::from_str(&s).unwrap();
    assert_eq!(d, back);
}

#[test]
fn multiline_leader_dxf_and_negative_linear_dim_offset() {
    let (mut d, bodies) = sample_drawing();
    d.add_annotation(
        None,
        AnnotationKind::Leader {
            points: vec![AnchorPoint::new(10.0, 10.0), AnchorPoint::new(25.0, 20.0)],
            text: "2X M6x1.0\nTHRU ALL".into(),
        },
    );
    d.add_annotation(
        None,
        AnnotationKind::Linear {
            p1: AnchorPoint::new(10.0, 20.0),
            p2: AnchorPoint::new(40.0, 35.0),
            orientation: LinearOrientation::Horizontal,
            offset: -6.0,
            text_override: None,
        },
    );
    let g = crate::render::render_drawing(&d, &std::collections::HashMap::new());
    // Negative horizontal offset (-6) from points at y=20 and y=35 must place dim line at y = 20 - 6 = 14.
    assert!(g.items.iter().any(|it| matches!(
        it,
        crate::render::Primitive::Polyline { points, style: crate::render::LineStyle::Dimension, .. }
        if points.len() == 2 && (points[0].y - 14.0).abs() < 1e-9 && (points[1].y - 14.0).abs() < 1e-9
    )));
    let dxf = d.to_dxf(&bodies).unwrap();
    let lines: Vec<&str> = dxf.lines().collect();
    assert_eq!(lines.len() % 2, 0);
    assert!(lines.chunks(2).all(|p| p[0].trim().parse::<i32>().is_ok()));
}

#[test]
fn hlr_handles_100k_triangles() {
    let mesh = tube(50.0, 30.0, 40.0, 12_500);
    assert!(mesh.triangles.len() >= 100_000);
    let mut d = Drawing::new(Sheet::default());
    let v = d.add_base_view(ViewOrientation::Isometric, DVec2::new(100.0, 100.0), 1.0);
    d.view_mut(v).unwrap().show_hidden = true;
    let t = std::time::Instant::now();
    let g = d.compute_view(v, &[SourceBody::new(mesh)]).unwrap();
    let dt = t.elapsed();
    assert!(!g.visible.is_empty() && !g.hidden.is_empty());
    assert!(dt.as_secs_f64() < 20.0, "too slow: {dt:?}");
    eprintln!("100k-triangle iso view: {dt:?}");
}
