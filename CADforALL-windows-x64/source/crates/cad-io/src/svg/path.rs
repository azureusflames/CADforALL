//! Curve → SVG element conversion.

use cad_core::DVec2;
use cad_geom::curve2::arc_sweep;
use cad_geom::Curve2;
use std::f64::consts::PI;
use std::fmt::Write;

/// Model (Y up) → SVG (Y down) mapping.
pub struct Mapper {
    pub x0: f64,
    pub y_top: f64,
}

impl Mapper {
    pub fn p(&self, p: DVec2) -> DVec2 {
        DVec2::new(r(p.x - self.x0), r(self.y_top - p.y))
    }
}

fn r(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

fn polyline_path(m: &Mapper, pts: &[DVec2]) -> String {
    let mut d = String::new();
    for (i, p) in pts.iter().enumerate() {
        let q = m.p(*p);
        let _ = write!(d, "{}{} {} ", if i == 0 { "M" } else { "L" }, q.x, q.y);
    }
    d.trim_end().to_string()
}

/// Elliptical arc segments (split so that each spans < 2π).
fn arc_path(m: &Mapper, c: &Curve2, rx: f64, ry: f64, rot_deg: f64, sweep: f64) -> String {
    let n = if sweep.abs() > PI * 1.5 { 2 } else { 1 };
    let start = m.p(c.point_at(0.0));
    let mut d = format!("M{} {}", start.x, start.y);
    for k in 1..=n {
        let q = m.p(c.point_at(k as f64 / n as f64));
        let part = sweep.abs() / n as f64;
        let large = if part > PI { 1 } else { 0 };
        let sw = if sweep > 0.0 { 0 } else { 1 };
        let _ = write!(d, " A{} {} {} {} {} {} {}", r(rx), r(ry), r(rot_deg), large, sw, q.x, q.y);
    }
    d
}

pub fn curve_element(m: &Mapper, c: &Curve2, style: &str) -> String {
    match c {
        Curve2::Line { a, b } => {
            let (p, q) = (m.p(*a), m.p(*b));
            format!("<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" {style}/>", p.x, p.y, q.x, q.y)
        }
        Curve2::Circle { center, radius } => {
            let p = m.p(*center);
            format!("<circle cx=\"{}\" cy=\"{}\" r=\"{}\" {style}/>", p.x, p.y, r(*radius))
        }
        Curve2::Arc { radius, start_angle, end_angle, ccw, .. } => {
            let sweep = arc_sweep(*start_angle, *end_angle, *ccw);
            format!("<path d=\"{}\" {style}/>", arc_path(m, c, *radius, *radius, 0.0, sweep))
        }
        Curve2::Ellipse { major, ratio, start_angle, end_angle, .. } => {
            let rot = -major.y.atan2(major.x).to_degrees();
            let sweep = end_angle - start_angle;
            let l = major.length();
            format!("<path d=\"{}\" {style}/>", arc_path(m, c, l, l * ratio, rot, sweep))
        }
        Curve2::BSpline { .. } => format!("<path d=\"{}\" {style}/>", polyline_path(m, &c.tessellate(0.01))),
    }
}
