//! Snapping the cursor to view features (endpoints, midpoints, circle
//! centers) and picking whole edges (lines, circles).

use super::features::{SnapKind, ViewFeatures};
use cad_core::DVec2;
use cad_drawing::View;

/// A snapped point in a view (view-local mm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snap {
    pub local: DVec2,
    pub kind: SnapKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EdgePick {
    Line { a: DVec2, b: DVec2 },
    Circle { center: DVec2, radius: f64 },
}

pub fn to_local(v: &View, sheet: DVec2) -> DVec2 {
    (sheet - v.position) / v.scale.max(1e-12)
}

/// Nearest snap point within `tol` sheet mm of `cursor` (sheet mm).
pub fn snap_point(f: &ViewFeatures, v: &View, cursor: DVec2, tol: f64) -> Option<Snap> {
    f.points
        .iter()
        .map(|p| (p, (v.to_sheet(p.p) - cursor).length()))
        .filter(|(_, d)| *d <= tol)
        // Prefer centers / endpoints over midpoints at (almost) equal distance.
        .min_by(|a, b| {
            let w = |k: SnapKind| if k == SnapKind::Midpoint { tol * 0.25 } else { 0.0 };
            (a.1 + w(a.0.kind)).total_cmp(&(b.1 + w(b.0.kind)))
        })
        .map(|(p, _)| Snap { local: p.p, kind: p.kind })
}

fn seg_dist(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let d = b - a;
    let t = if d.length_squared() > 0.0 { ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
    (a + d * t - p).length()
}

/// Nearest line or circle within `tol` sheet mm.
pub fn pick_edge(f: &ViewFeatures, v: &View, cursor: DVec2, tol: f64) -> Option<EdgePick> {
    let lines = f.lines.iter().map(|l| (EdgePick::Line { a: l[0], b: l[1] }, seg_dist(cursor, v.to_sheet(l[0]), v.to_sheet(l[1]))));
    let circles = f.circles.iter().map(|c| (EdgePick::Circle { center: c.center, radius: c.radius }, ((v.to_sheet(c.center) - cursor).length() - c.radius * v.scale).abs()));
    lines.chain(circles).filter(|(_, d)| *d <= tol).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(e, _)| e)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing_ui::features::{Circle, SnapPoint};
    use cad_drawing::{ViewId, ViewKind, ViewOrientation};

    fn view() -> View {
        View::new(ViewId(1), ViewKind::Base { orientation: ViewOrientation::Front }, DVec2::new(100.0, 100.0), 2.0)
    }

    fn feats() -> ViewFeatures {
        ViewFeatures {
            lines: vec![[DVec2::new(0.0, 0.0), DVec2::new(10.0, 0.0)]],
            circles: vec![Circle { center: DVec2::new(0.0, 10.0), radius: 3.0, sweep: 6.3 }],
            points: vec![
                SnapPoint { p: DVec2::new(0.0, 0.0), kind: SnapKind::Endpoint },
                SnapPoint { p: DVec2::new(10.0, 0.0), kind: SnapKind::Endpoint },
                SnapPoint { p: DVec2::new(5.0, 0.0), kind: SnapKind::Midpoint },
                SnapPoint { p: DVec2::new(0.0, 10.0), kind: SnapKind::Center },
            ],
        }
    }

    #[test]
    fn snaps_to_nearest_feature_in_sheet_space() {
        let (f, v) = (feats(), view());
        // Local (10,0) is sheet (120,100).
        let s = snap_point(&f, &v, DVec2::new(121.0, 100.5), 2.0).unwrap();
        assert_eq!(s.kind, SnapKind::Endpoint);
        assert_eq!(s.local, DVec2::new(10.0, 0.0));
        let m = snap_point(&f, &v, DVec2::new(110.2, 99.9), 2.0).unwrap();
        assert_eq!(m.kind, SnapKind::Midpoint);
        let c = snap_point(&f, &v, DVec2::new(100.5, 120.5), 2.0).unwrap();
        assert_eq!(c.kind, SnapKind::Center);
        assert!(snap_point(&f, &v, DVec2::new(150.0, 150.0), 2.0).is_none());
        assert_eq!(to_local(&v, DVec2::new(120.0, 100.0)), DVec2::new(10.0, 0.0));
    }

    #[test]
    fn picks_lines_and_circles() {
        let (f, v) = (feats(), view());
        assert!(matches!(pick_edge(&f, &v, DVec2::new(107.0, 100.8), 1.0), Some(EdgePick::Line { .. })));
        // Circle radius 3 local = 6 sheet mm around sheet (100,120).
        match pick_edge(&f, &v, DVec2::new(106.3, 120.0), 1.0) {
            Some(EdgePick::Circle { radius, .. }) => assert_eq!(radius, 3.0),
            other => panic!("{other:?}"),
        }
        assert!(pick_edge(&f, &v, DVec2::new(103.0, 110.0), 1.0).is_none());
    }
}
