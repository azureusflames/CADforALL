//! Conversion of DXF entity records into geometry.

use super::bulge::polyline_curves;
use super::codes::Rec;
use super::{DxfColor, DxfGeometry, LineType};
use cad_core::DVec2;
use cad_geom::Curve2;
use std::f64::consts::{PI, TAU};

/// Layer, colour and linetype common to every entity.
pub fn common(r: &Rec) -> (String, DxfColor, LineType) {
    let layer = r.str(8).map(str::trim).filter(|s| !s.is_empty()).unwrap_or("0").to_string();
    let color = match (r.i(420), r.i(62)) {
        (Some(tc), _) => DxfColor::Rgb([(tc >> 16) as u8, (tc >> 8) as u8, tc as u8]),
        (None, Some(i)) if (1..=255).contains(&i) => DxfColor::Aci(i as u8),
        _ => DxfColor::ByLayer,
    };
    (layer, color, LineType::from_dxf(r.str(6).unwrap_or("").trim()))
}

/// True when the entity's OCS is mirrored (extrusion direction −Z).
fn mirrored(r: &Rec) -> bool {
    r.fd(230, 1.0) < 0.0
}

fn pt(r: &Rec, cx: i32, cy: i32, mirror: bool) -> DVec2 {
    let x = r.fd(cx, 0.0);
    DVec2::new(if mirror { -x } else { x }, r.fd(cy, 0.0))
}

fn arc(center: DVec2, radius: f64, a0: f64, a1: f64, mirror: bool) -> Curve2 {
    if mirror {
        Curve2::Arc { center, radius, start_angle: PI - a0, end_angle: PI - a1, ccw: false }
    } else {
        Curve2::Arc { center, radius, start_angle: a0, end_angle: a1, ccw: true }
    }
}

fn spline(r: &Rec, mirror: bool) -> Option<Curve2> {
    let degree = r.i(71).unwrap_or(3).clamp(1, 25) as usize;
    let knots = r.all_f(40);
    let weights = r.all_f(41);
    let xs = r.all_f(10);
    let ys = r.all_f(20);
    let mx = |x: f64| if mirror { -x } else { x };
    let control: Vec<DVec2> = xs.iter().zip(&ys).map(|(&x, &y)| DVec2::new(mx(x), y)).collect();
    if control.len() > degree && knots.len() == control.len() + degree + 1 && knots.windows(2).all(|w| w[1] >= w[0]) {
        let weights = if weights.len() == control.len() && weights.iter().any(|w| (w - 1.0).abs() > 1e-12) { weights } else { vec![] };
        if knots[degree] < knots[knots.len() - 1 - degree] {
            return Some(Curve2::BSpline { degree, control, weights, knots });
        }
    }
    // Fallback: fit points (or control points) as a degree-1 spline.
    let fx = r.all_f(11);
    let fy = r.all_f(21);
    let pts: Vec<DVec2> = if fx.len() >= 2 { fx.iter().zip(&fy).map(|(&x, &y)| DVec2::new(mx(x), y)).collect() } else { control };
    if pts.len() < 2 {
        return None;
    }
    let n = pts.len();
    let mut knots = vec![0.0];
    knots.extend((0..n).map(|i| i as f64 / (n - 1) as f64));
    knots.push(1.0);
    Some(Curve2::BSpline { degree: 1, control: pts, weights: vec![], knots })
}

fn lwpolyline(r: &Rec, mirror: bool) -> Vec<Curve2> {
    // Vertices are 10/20 pairs; a 42 bulge applies to the preceding vertex.
    let mut pts: Vec<(DVec2, f64)> = Vec::new();
    let mut x = None;
    for (c, v) in &r.pairs {
        let val: f64 = v.trim().parse().unwrap_or(0.0);
        match c {
            10 => x = Some(val),
            20 => {
                if let Some(xv) = x.take() {
                    pts.push((DVec2::new(if mirror { -xv } else { xv }, val), 0.0));
                }
            }
            42 => {
                if let Some(p) = pts.last_mut() {
                    p.1 = if mirror { -val } else { val };
                }
            }
            _ => {}
        }
    }
    polyline_curves(&pts, r.i(70).unwrap_or(0) & 1 == 1)
}

/// Old-style POLYLINE with its VERTEX records.
pub fn polyline(r: &Rec, verts: &[Rec]) -> Vec<Curve2> {
    let flags = r.i(70).unwrap_or(0);
    if flags & (16 | 64) != 0 {
        return Vec::new(); // polygon meshes / polyface meshes are 3D
    }
    let m = mirrored(r);
    let pts: Vec<(DVec2, f64)> = verts
        .iter()
        .filter(|v| v.i(70).unwrap_or(0) & 16 == 0) // skip spline frame points
        .map(|v| (pt(v, 10, 20, m), if m { -v.fd(42, 0.0) } else { v.fd(42, 0.0) }))
        .collect();
    polyline_curves(&pts, flags & 1 == 1)
}

fn mtext(r: &Rec) -> String {
    let mut s: String = r.pairs.iter().filter(|p| p.0 == 3).map(|p| p.1.as_str()).collect();
    s.push_str(r.str(1).unwrap_or(""));
    s.replace("\\P", "\n").replace("\\~", " ")
}

/// Geometry of a single (non-POLYLINE) entity record.
pub fn geometry(r: &Rec) -> Vec<DxfGeometry> {
    let m = mirrored(r);
    let curve = |c: Curve2| vec![DxfGeometry::Curve(c)];
    match r.kind.as_str() {
        "LINE" => {
            let (a, b) = (pt(r, 10, 20, m), pt(r, 11, 21, m));
            if (a - b).length() > 1e-12 { curve(Curve2::Line { a, b }) } else { vec![] }
        }
        "CIRCLE" => match r.f(40) {
            Some(rad) if rad > 0.0 => curve(Curve2::Circle { center: pt(r, 10, 20, m), radius: rad }),
            _ => vec![],
        },
        "ARC" => match r.f(40) {
            Some(rad) if rad > 0.0 => {
                let (a0, a1) = (r.fd(50, 0.0).to_radians(), r.fd(51, 360.0).to_radians());
                curve(arc(pt(r, 10, 20, m), rad, a0, a1, m))
            }
            _ => vec![],
        },
        "ELLIPSE" => {
            let major = DVec2::new(r.fd(11, 1.0), r.fd(21, 0.0));
            let ratio = r.fd(40, 1.0);
            if major.length() < 1e-12 || ratio <= 0.0 {
                return vec![];
            }
            let (s, mut e) = (r.fd(41, 0.0), r.fd(42, TAU));
            if e <= s {
                e += TAU;
            }
            let center = DVec2::new(r.fd(10, 0.0), r.fd(20, 0.0));
            let c = Curve2::Ellipse { center, major, ratio, start_angle: s, end_angle: e };
            if m {
                // Mirror x: reflect centre/major; the minor axis flips, reverse params.
                let c2 = Curve2::Ellipse {
                    center: DVec2::new(-center.x, center.y),
                    major: DVec2::new(-major.x, major.y),
                    ratio,
                    start_angle: -e,
                    end_angle: -s,
                };
                return curve(c2.reversed());
            }
            curve(c)
        }
        "LWPOLYLINE" => lwpolyline(r, m).into_iter().map(DxfGeometry::Curve).collect(),
        "SPLINE" => spline(r, m).map(DxfGeometry::Curve).into_iter().collect(),
        "POINT" => vec![DxfGeometry::Point(pt(r, 10, 20, m))],
        "TEXT" | "MTEXT" => {
            let text = if r.kind == "MTEXT" { mtext(r) } else { r.str(1).unwrap_or("").to_string() };
            let raw_rot = match (r.kind.as_str(), r.f(11), r.f(21)) {
                ("MTEXT", Some(dx), Some(dy)) if r.f(50).is_none() => dy.atan2(if m { -dx } else { dx }),
                _ => {
                    let a = r.fd(50, 0.0).to_radians();
                    if m { std::f64::consts::PI - a } else { a }
                }
            };
            vec![DxfGeometry::Text { pos: pt(r, 10, 20, m), height: r.fd(40, 2.5), rotation: raw_rot, text }]
        }
        _ => vec![],
    }
}
