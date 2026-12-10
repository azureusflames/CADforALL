//! Glyph conversion and layout tests.

use cad_core::DVec2;
use cad_geom::Curve2;
use cad_text::outline::contour_signed_area;
use cad_text::{layout_text, HAlign, TextStyle, VAlign};

fn style(h: f64) -> TextStyle {
    TextStyle { height: h, ..Default::default() }
}

fn closed(c: &[Curve2]) -> bool {
    let n = c.len();
    (0..n).all(|i| (c[i].end() - c[(i + 1) % n].start()).length() < 1e-9)
}

#[test]
fn ab08_contours_and_holes() {
    let l = layout_text("AB08", &style(10.0), DVec2::ZERO, 0.0).unwrap();
    assert_eq!(l.glyphs.len(), 4);
    // A: outer + 1 hole, B: outer + 2, 0: outer + 1, 8: outer + 2
    let counts: Vec<usize> = l.glyphs.iter().map(|g| g.contours.len()).collect();
    assert_eq!(counts, vec![2, 3, 2, 3]);
    for g in &l.glyphs {
        for c in &g.contours {
            assert!(closed(c), "open contour in {}", g.ch);
        }
        // exactly one outer contour (the largest |area|) of opposite orientation to the holes
        let areas: Vec<f64> = g.contours.iter().map(|c| contour_signed_area(c)).collect();
        let outer = areas.iter().cloned().fold(0.0f64, |m, a| if a.abs() > m.abs() { a } else { m });
        assert!(areas.iter().filter(|a| a.signum() == outer.signum()).count() == 1, "{}: {areas:?}", g.ch);
    }
}

#[test]
fn cap_height_is_text_height() {
    let l = layout_text("H", &style(10.0), DVec2::ZERO, 0.0).unwrap();
    let ys: Vec<f64> = l.curves().flat_map(|c| c.tessellate(1e-3)).map(|p| p.y).collect();
    let (lo, hi) = ys.iter().fold((f64::MAX, f64::MIN), |(a, b), y| (a.min(*y), b.max(*y)));
    assert!(lo.abs() < 1e-6, "{lo}");
    assert!((hi - 10.0).abs() < 1e-6, "{hi}");
}

#[test]
fn alignment_and_rotation() {
    let mut st = style(5.0);
    st.halign = HAlign::Center;
    st.valign = VAlign::Middle;
    let l = layout_text("HH", &st, DVec2::new(10.0, 20.0), 0.0).unwrap();
    let pts: Vec<DVec2> = l.curves().flat_map(|c| c.tessellate(1e-3)).collect();
    let c = pts.iter().fold(DVec2::ZERO, |a, p| a + *p) / pts.len() as f64;
    assert!((c - DVec2::new(10.0, 20.0)).length() < 0.3, "{c:?}");
    let r = layout_text("HH", &st, DVec2::new(10.0, 20.0), std::f64::consts::FRAC_PI_2).unwrap();
    // rotated 90°: the frame's lower edge runs along +Y
    let d = r.frame[1] - r.frame[0];
    assert!(d.x.abs() < 1e-9 && d.y > 0.0);
}

#[test]
fn spacing_widens_and_bold_differs() {
    let a = layout_text("ABC", &style(5.0), DVec2::ZERO, 0.0).unwrap();
    let mut st = style(5.0);
    st.spacing = 1.0;
    let b = layout_text("ABC", &st, DVec2::ZERO, 0.0).unwrap();
    assert!((b.width - a.width - 2.0).abs() < 1e-9);
    st.bold = true;
    let c = layout_text("ABC", &st, DVec2::ZERO, 0.0).unwrap();
    assert!(c.width > b.width);
}

#[test]
fn multiline_and_spaces() {
    let l = layout_text("A B\nC", &style(5.0), DVec2::ZERO, 0.0).unwrap();
    assert_eq!(l.glyphs.len(), 3);
    // second line: its capitals span one line advance (> cap height) lower
    let ys: Vec<f64> = l.glyphs[2].contours.iter().flatten().flat_map(|c| c.tessellate(1e-3)).map(|p| p.y).collect();
    let hi = ys.iter().cloned().fold(f64::MIN, f64::max);
    assert!(hi < 0.0 && hi > -5.0, "{hi}");
}

#[test]
fn every_family_and_style_lays_out() {
    for f in cad_text::builtin_families() {
        for (b, i) in [(false, false), (true, false), (false, true), (true, true)] {
            let st = TextStyle { font: f.into(), bold: b, italic: i, ..style(3.0) };
            let l = layout_text("Rg8", &st, DVec2::ZERO, 0.3).unwrap();
            assert_eq!(l.glyphs.len(), 3, "{f} {b} {i}");
        }
    }
}

#[test]
fn bad_height_rejected() {
    assert!(layout_text("A", &style(0.0), DVec2::ZERO, 0.0).is_err());
}
