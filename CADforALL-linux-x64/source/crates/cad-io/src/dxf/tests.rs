use super::*;
use cad_core::DVec2;
use cad_geom::Curve2;
use std::f64::consts::PI;

fn close(a: DVec2, b: DVec2) -> bool {
    (a - b).length() < 1e-9
}

#[test]
fn bulge_semicircle() {
    let c = bulge_to_arc(DVec2::new(0.0, 0.0), DVec2::new(2.0, 0.0), 1.0);
    match c {
        Curve2::Arc { center, radius, ccw, .. } => {
            assert!(close(center, DVec2::new(1.0, 0.0)));
            assert!((radius - 1.0).abs() < 1e-12);
            assert!(ccw);
        }
        _ => panic!("expected arc"),
    }
    // CCW semicircle from (0,0) to (2,0) passes below the chord.
    assert!(close(c.point_at(0.5), DVec2::new(1.0, -1.0)));
    // quarter arc, bulge = tan(pi/8), clockwise
    let q = bulge_to_arc(DVec2::new(1.0, 0.0), DVec2::new(0.0, -1.0), -(PI / 8.0).tan());
    match q {
        Curve2::Arc { center, radius, ccw, .. } => {
            assert!(close(center, DVec2::ZERO), "{center:?}");
            assert!((radius - 1.0).abs() < 1e-12);
            assert!(!ccw);
        }
        _ => panic!(),
    }
}

const LW: &str = "  0\nSECTION\n  2\nTABLES\n  0\nTABLE\n  2\nLAYER\n  0\nLAYER\n  2\nOUTLINE\n 62\n1\n  6\nCONTINUOUS\n  0\nENDTAB\n  0\nENDSEC\n  0\nSECTION\n  2\nENTITIES\n  0\nLWPOLYLINE\n  8\nOUTLINE\n 90\n4\n 70\n1\n 10\n0\n 20\n0\n 10\n10\n 20\n0\n 42\n1.0\n 10\n10\n 20\n10\n 10\n0\n 20\n10\n  0\nTEXT\n  8\nNOTES\n 10\n1\n 20\n2\n 40\n3.5\n  1\nHello\n  0\nSPLINE\n 71\n2\n 72\n6\n 73\n3\n 40\n0\n 40\n0\n 40\n0\n 40\n1\n 40\n1\n 40\n1\n 10\n0\n 20\n0\n 30\n0\n 10\n1\n 20\n1\n 30\n0\n 10\n2\n 20\n0\n 30\n0\n  0\nENDSEC\n  0\nEOF\n";

#[test]
fn reads_lwpolyline_with_bulge_text_spline_layers() {
    let d = read(LW).unwrap();
    assert_eq!(d.layers.len(), 1);
    assert_eq!(d.layers[0].color, 1);
    let curves: Vec<_> = d.entities.iter().filter(|e| e.layer == "OUTLINE").collect();
    assert_eq!(curves.len(), 4);
    match &curves[1].geometry {
        DxfGeometry::Curve(Curve2::Arc { center, radius, .. }) => {
            assert!(close(*center, DVec2::new(10.0, 5.0)));
            assert!((radius - 5.0).abs() < 1e-12);
        }
        g => panic!("expected arc, got {g:?}"),
    }
    // bulged edge bulges outward (+x)
    if let DxfGeometry::Curve(c) = &curves[1].geometry {
        assert!(close(c.point_at(0.5), DVec2::new(15.0, 5.0)));
    }
    assert!(d.entities.iter().any(|e| matches!(&e.geometry, DxfGeometry::Text { text, .. } if text == "Hello")));
    assert!(d.entities.iter().any(|e| matches!(&e.geometry, DxfGeometry::Curve(Curve2::BSpline { degree: 2, .. }))));
}

#[test]
fn r12_roundtrip() {
    let ents = vec![
        DxfEntity::curve(Curve2::Line { a: DVec2::new(0.0, 0.0), b: DVec2::new(10.0, 0.0) }).on_layer("A"),
        DxfEntity::curve(Curve2::Circle { center: DVec2::new(5.0, 5.0), radius: 2.0 }),
        DxfEntity { linetype: LineType::Hidden, color: DxfColor::Aci(3), ..DxfEntity::curve(Curve2::Arc {
            center: DVec2::ZERO, radius: 3.0, start_angle: 0.0, end_angle: PI / 2.0, ccw: false }) },
        DxfEntity::curve(Curve2::Ellipse { center: DVec2::ZERO, major: DVec2::new(4.0, 0.0), ratio: 0.5, start_angle: 0.0, end_angle: 2.0 * PI }),
        DxfEntity { geometry: DxfGeometry::Point(DVec2::new(1.0, 1.0)), ..DxfEntity::curve(Curve2::Line { a: DVec2::ZERO, b: DVec2::X }) },
    ];
    let text = write(&ents);
    assert!(text.contains("AC1009") && text.contains("HIDDEN") && text.contains("CENTER"));
    let d = read(&text).unwrap();
    // the ellipse comes back as a closed polyline (many line segments)
    assert!(d.entities.len() > 20);
    assert_eq!(d.entities.iter().filter(|e| matches!(e.geometry, DxfGeometry::Curve(Curve2::Circle { .. }))).count(), 1);
    assert_eq!(d.entities.iter().filter(|e| matches!(e.geometry, DxfGeometry::Point(_))).count(), 1);
    assert!(d.layers.iter().any(|l| l.name == "A"));
    let arc = d.entities.iter().find(|e| e.linetype == LineType::Hidden).unwrap();
    assert_eq!(arc.color, DxfColor::Aci(3));
    if let DxfGeometry::Curve(c) = &arc.geometry {
        // clockwise 0→90° is written as CCW 90°→360°: 3/4 circle, midpoint at 225°
        let mid = c.point_at(0.5);
        assert!(close(mid, DVec2::new(-3.0 / 2f64.sqrt(), -3.0 / 2f64.sqrt())), "{mid:?}");
    }
}

#[test]
fn polylines_for_drawings() {
    let p = DrawingPolyline { points: vec![DVec2::ZERO, DVec2::X, DVec2::ONE], closed: true, layer: "HID".into(),
        linetype: LineType::Hidden, color: DxfColor::ByLayer };
    let c = DrawingPolyline { points: vec![DVec2::ZERO, DVec2::Y], closed: false, layer: "CL".into(),
        linetype: LineType::Center, color: DxfColor::Aci(1) };
    let d = read(&write_polylines(&[p, c])).unwrap();
    assert_eq!(d.entities.iter().filter(|e| e.linetype == LineType::Hidden).count(), 3);
    assert_eq!(d.entities.iter().filter(|e| e.linetype == LineType::Center).count(), 1);
}

#[test]
fn truncated_never_panics() {
    for cut in 0..LW.len() {
        let _ = read(&LW[..cut]);
    }
    assert!(read("abc\ndef\n").is_err());
}

#[test]
fn bom_trailing_blanks_and_mirrored_ocs_spline_and_text() {
    let dxf = "\u{feff}  0\r\nSECTION\r\n  2\r\nENTITIES\r\n  0\r\nSPLINE\r\n 71\r\n1\r\n 40\r\n0\r\n 40\r\n0\r\n 40\r\n1\r\n 40\r\n1\r\n 10\r\n5.0\r\n 20\r\n2.0\r\n 10\r\n8.0\r\n 20\r\n4.0\r\n230\r\n-1.0\r\n  0\r\nTEXT\r\n 10\r\n3.0\r\n 20\r\n1.0\r\n 40\r\n2.5\r\n 50\r\n30.0\r\n  1\r\nMirrored\r\n230\r\n-1.0\r\n  0\r\nENDSEC\r\n  0\r\nEOF\r\n\r\n   \n";
    let d = read(dxf).unwrap();
    assert_eq!(d.entities.len(), 2);
    match &d.entities[0].geometry {
        DxfGeometry::Curve(c) => {
            assert!(close(c.start(), DVec2::new(-5.0, 2.0)));
            assert!(close(c.end(), DVec2::new(-8.0, 4.0)));
        }
        other => panic!("expected spline, got {other:?}"),
    }
    match &d.entities[1].geometry {
        DxfGeometry::Text { pos, rotation, text, .. } => {
            assert!(close(*pos, DVec2::new(-3.0, 1.0)));
            assert!((*rotation - (std::f64::consts::PI - 30.0_f64.to_radians())).abs() < 1e-12);
            assert_eq!(text, "Mirrored");
        }
        other => panic!("expected text, got {other:?}"),
    }
}
