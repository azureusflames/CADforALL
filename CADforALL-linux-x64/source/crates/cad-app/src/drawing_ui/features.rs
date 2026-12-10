//! Snap features of a computed view: straight lines, circles / arcs and
//! characteristic points (endpoints, midpoints, centers), in view-local mm.

use crate::assembly_ui::infer::fit::fit_circle_2d;
use cad_core::DVec2;
use cad_drawing::{Polyline2, ViewGeometry};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapKind {
    Endpoint,
    Midpoint,
    Center,
}

impl SnapKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Endpoint => "endpoint",
            Self::Midpoint => "midpoint",
            Self::Center => "center",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapPoint {
    pub p: DVec2,
    pub kind: SnapKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circle {
    pub center: DVec2,
    pub radius: f64,
    /// Accumulated arc sweep (radians) of all pieces found on this circle.
    pub sweep: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewFeatures {
    pub lines: Vec<[DVec2; 2]>,
    pub circles: Vec<Circle>,
    pub points: Vec<SnapPoint>,
}

/// Endpoints of a straight polyline, if it is one.
pub fn straight(pl: &Polyline2) -> Option<[DVec2; 2]> {
    let (a, b) = (*pl.points.first()?, *pl.points.last()?);
    let len = (b - a).length();
    if len < 1e-9 {
        return None;
    }
    let d = (b - a) / len;
    pl.points.iter().all(|p| (*p - a).perp_dot(d).abs() <= 1e-4 * len + 1e-9).then_some([a, b])
}

/// Circle through a curved polyline: (center, radius, sweep).
pub fn arc_fit(pl: &Polyline2) -> Option<(DVec2, f64, f64)> {
    if pl.points.len() < 3 || straight(pl).is_some() {
        return None;
    }
    let (c, r) = fit_circle_2d(&pl.points)?;
    if pl.points.iter().any(|p| ((*p - c).length() - r).abs() > 0.01 * r) {
        return None;
    }
    let sweep = pl.points.windows(2).map(|w| (w[0] - c).angle_to(w[1] - c)).sum::<f64>().abs();
    Some((c, r, sweep))
}

impl ViewFeatures {
    pub fn extract(g: &ViewGeometry) -> Self {
        let mut f = ViewFeatures::default();
        for pl in g.visible.iter().chain(&g.silhouettes).chain(&g.hidden) {
            if let Some(l) = straight(pl) {
                f.lines.push(l);
                f.add_point(l[0], SnapKind::Endpoint);
                f.add_point(l[1], SnapKind::Endpoint);
                f.add_point((l[0] + l[1]) * 0.5, SnapKind::Midpoint);
            } else if let Some((c, r, sweep)) = arc_fit(pl) {
                f.add_circle(c, r, sweep);
                if sweep < std::f64::consts::TAU - 0.05 {
                    f.add_point(pl.points[0], SnapKind::Endpoint);
                    f.add_point(*pl.points.last().unwrap_or(&pl.points[0]), SnapKind::Endpoint);
                }
            } else if pl.points.len() >= 2 {
                f.add_point(pl.points[0], SnapKind::Endpoint);
                f.add_point(*pl.points.last().unwrap_or(&pl.points[0]), SnapKind::Endpoint);
            }
        }
        for c in f.circles.clone() {
            f.add_point(c.center, SnapKind::Center);
        }
        f
    }

    fn add_point(&mut self, p: DVec2, kind: SnapKind) {
        if !self.points.iter().any(|q| q.kind == kind && (q.p - p).length() < 1e-6) {
            self.points.push(SnapPoint { p, kind });
        }
    }

    fn add_circle(&mut self, center: DVec2, radius: f64, sweep: f64) {
        let tol = 1e-3 * radius.max(1e-3);
        if let Some(c) = self.circles.iter_mut().find(|c| (c.center - center).length() < tol && (c.radius - radius).abs() < tol) {
            c.sweep += sweep;
        } else {
            self.circles.push(Circle { center, radius, sweep });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn circle_pl(c: DVec2, r: f64, a0: f64, a1: f64, n: usize) -> Polyline2 {
        Polyline2::new((0..=n).map(|k| c + DVec2::from_angle(a0 + (a1 - a0) * k as f64 / n as f64) * r).collect())
    }

    #[test]
    fn extracts_lines_circles_and_points() {
        let g = ViewGeometry {
            visible: vec![
                Polyline2::new(vec![DVec2::ZERO, DVec2::new(5.0, 0.0), DVec2::new(10.0, 0.0)]),
                circle_pl(DVec2::new(3.0, 4.0), 2.0, 0.0, std::f64::consts::PI, 24),
                circle_pl(DVec2::new(3.0, 4.0), 2.0, std::f64::consts::PI, std::f64::consts::TAU, 24),
            ],
            ..Default::default()
        };
        let f = ViewFeatures::extract(&g);
        assert_eq!(f.lines.len(), 1);
        assert_eq!(f.circles.len(), 1, "{:?}", f.circles);
        assert!((f.circles[0].radius - 2.0).abs() < 1e-9);
        assert!((f.circles[0].sweep - std::f64::consts::TAU).abs() < 1e-6);
        assert!(f.points.iter().any(|p| p.kind == SnapKind::Midpoint && (p.p - DVec2::new(5.0, 0.0)).length() < 1e-12));
        assert!(f.points.iter().any(|p| p.kind == SnapKind::Center && (p.p - DVec2::new(3.0, 4.0)).length() < 1e-9));
        // Line ends + the two shared seam points of the half circles (deduplicated).
        assert_eq!(f.points.iter().filter(|p| p.kind == SnapKind::Endpoint).count(), 4);
    }
}
