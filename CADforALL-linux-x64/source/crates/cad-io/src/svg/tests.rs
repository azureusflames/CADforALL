use super::*;
use cad_core::DVec2;
use cad_geom::Curve2;

#[test]
fn writes_elements_with_styles() {
    let items = vec![
        SvgItem::Curve { curve: Curve2::Line { a: DVec2::ZERO, b: DVec2::new(10.0, 0.0) }, style: SvgStyle::default() },
        SvgItem::Curve { curve: Curve2::Circle { center: DVec2::new(5.0, 5.0), radius: 2.0 },
            style: SvgStyle { dash: Dash::Hidden, ..Default::default() } },
        SvgItem::Curve { curve: Curve2::Arc { center: DVec2::ZERO, radius: 3.0, start_angle: 0.0, end_angle: 6.0, ccw: true },
            style: SvgStyle { dash: Dash::Center, stroke: [255, 0, 0], ..Default::default() } },
        SvgItem::Text { pos: DVec2::new(1.0, 1.0), text: "A<B".into(), height: 3.5, rotation: 0.0, color: [0, 0, 0] },
    ];
    let opts = SvgOptions { bounds: Some((DVec2::ZERO, DVec2::splat(10.0))), ..Default::default() };
    let s = write(&items, &opts);
    assert!(write(&items, &SvgOptions::default()).contains("<circle"));
    assert!(s.starts_with("<?xml") && s.trim_end().ends_with("</svg>"));
    assert!(s.contains("<line") && s.contains("<circle") && s.contains(" A3 3 0 "));
    assert!(s.contains("stroke-dasharray=\"3 1.5\""));
    assert!(s.contains("stroke=\"#ff0000\""));
    assert!(s.contains("A&lt;B"));
    // Y flip: line at model y=0 sits at the bottom of the viewport (bounds 0..10, margin 5)
    assert!(s.contains("y1=\"15\""), "{s}");
}
