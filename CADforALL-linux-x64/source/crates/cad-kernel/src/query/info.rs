//! Face / edge information for references, measuring and UI.

use crate::solid::Solid;
use cad_core::{Axis, DVec3, EdgeTag, FaceTag, Plane};
use cad_geom::{Curve3, Surface};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum FaceKind {
    /// `plane.normal` is the outward face normal.
    Plane { plane: Plane },
    Cylinder { axis: Axis, radius: f64 },
    Cone { axis: Axis, half_angle: f64 },
    Sphere { center: DVec3, radius: f64 },
    Torus { axis: Axis, major: f64, minor: f64 },
    Other,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FaceInfo {
    pub kind: FaceKind,
    pub area: f64,
    /// Area-weighted centroid of the face's tessellation.
    pub centroid: DVec3,
    /// Area-weighted average outward normal (unit).
    pub normal: DVec3,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum EdgeKind {
    Line { a: DVec3, b: DVec3 },
    /// Full circle or circular arc.
    Circle { center: DVec3, axis: DVec3, radius: f64 },
    Other,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EdgeInfo {
    pub kind: EdgeKind,
    pub length: f64,
    pub start: DVec3,
    pub end: DVec3,
}

pub fn face_info(s: &Solid, tag: FaceTag) -> Option<FaceInfo> {
    let fi = s.face_index(tag)?;
    let face = &s.faces[fi];
    let (mut area, mut c, mut n) = (0.0, DVec3::ZERO, DVec3::ZERO);
    for (i, &f) in s.mesh.face_ids.iter().enumerate() {
        if f as usize != fi {
            continue;
        }
        let [a, b, cc] = s.mesh.triangle(i);
        let cr = (b - a).cross(cc - a);
        let ar = cr.length() * 0.5;
        area += ar;
        c += (a + b + cc) / 3.0 * ar;
        n += cr;
    }
    let centroid = if area > 0.0 { c / area } else { c };
    let kind = match &face.surface {
        Surface::Plane(p) => FaceKind::Plane { plane: if face.reversed { p.flipped() } else { *p } },
        Surface::Cylinder { axis, radius, .. } => FaceKind::Cylinder { axis: *axis, radius: *radius },
        Surface::Cone { axis, half_angle, .. } => FaceKind::Cone { axis: *axis, half_angle: *half_angle },
        Surface::Sphere { center, radius, .. } => FaceKind::Sphere { center: *center, radius: *radius },
        Surface::Torus { center, dir, major, minor, .. } => {
            FaceKind::Torus { axis: Axis::new(*center, *dir), major: *major, minor: *minor }
        }
        _ => FaceKind::Other,
    };
    Some(FaceInfo { kind, area, centroid, normal: n.normalize_or_zero() })
}

pub fn edge_info(s: &Solid, tag: EdgeTag) -> Option<EdgeInfo> {
    let e = s.edge(tag)?;
    let kind = match &e.curve {
        Curve3::Line { a, b } => EdgeKind::Line { a: *a, b: *b },
        Curve3::Arc { center, normal, radius, .. } => EdgeKind::Circle { center: *center, axis: *normal, radius: *radius },
        _ => EdgeKind::Other,
    };
    let length = match &e.curve {
        Curve3::Line { .. } | Curve3::Arc { .. } => e.curve.length(),
        _ => cad_geom::curve3::polyline_length(&e.points),
    };
    Some(EdgeInfo { kind, length, start: e.points[0], end: *e.points.last().unwrap() })
}

/// Exact (fitted) curve of an edge, oriented like `Edge::points`.
pub fn edge_curve(s: &Solid, tag: EdgeTag) -> Option<Curve3> {
    s.edge(tag).map(|e| e.curve.clone())
}
