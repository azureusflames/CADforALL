//! Measurements between selections (distance, angle, length, area, radius,
//! volume / mass properties).

use crate::refs::Selection;
use crate::regen::{resolve_axis, resolve_plane, RegenState};
use cad_core::DVec3;

#[derive(Clone, Debug, Default)]
pub struct Measurement {
    /// Minimum distance between the selections (mm).
    pub distance: Option<f64>,
    /// Closest points realising `distance`.
    pub points: Option<(DVec3, DVec3)>,
    /// Angle between directions/normals (radians).
    pub angle: Option<f64>,
    /// Total edge length (mm).
    pub length: Option<f64>,
    /// Total face area (mm²).
    pub area: Option<f64>,
    /// Radius of a circular edge / cylindrical face (mm).
    pub radius: Option<f64>,
    /// Volume of selected bodies (mm³).
    pub volume: Option<f64>,
    pub center_of_mass: Option<DVec3>,
}

/// Sample geometry of a selection as a point cloud + optional direction.
fn sample(state: &RegenState, s: &Selection) -> (Vec<DVec3>, Option<DVec3>) {
    match s {
        Selection::Vertex { point, .. } => (vec![DVec3::from_array(*point)], None),
        Selection::Face(f) => match state.body(f.body) {
            Some(b) => {
                let pts = cad_kernel::face_sample_points(&b.solid, f.tag);
                let dir = cad_kernel::face_info(&b.solid, f.tag).and_then(|i| match i.kind {
                    cad_kernel::FaceKind::Plane { plane } => Some(plane.normal),
                    cad_kernel::FaceKind::Cylinder { axis, .. } => Some(axis.dir),
                    _ => None,
                });
                (pts, dir)
            }
            None => (vec![], None),
        },
        Selection::Edge(e) => match state.body(e.body) {
            Some(b) => {
                let pts = cad_kernel::edge_sample_points(&b.solid, e.tag);
                let dir = cad_kernel::edge_info(&b.solid, e.tag).and_then(|i| match i.kind {
                    cad_kernel::EdgeKind::Line { a, b } => Some((b - a).normalize()),
                    cad_kernel::EdgeKind::Circle { axis, .. } => Some(axis),
                    _ => None,
                });
                (pts, dir)
            }
            None => (vec![], None),
        },
        Selection::Body(id) => match state.body(*id) {
            Some(b) => (cad_kernel::tessellate(&b.solid).mesh.positions, None),
            None => (vec![], None),
        },
        Selection::Plane(p) => match resolve_plane(state, p) {
            Ok(pl) => (vec![pl.origin], Some(pl.normal)),
            Err(_) => (vec![], None),
        },
        Selection::Axis(a) => match resolve_axis(state, a) {
            Ok(ax) => (vec![ax.origin, ax.origin + ax.dir], Some(ax.dir)),
            Err(_) => (vec![], None),
        },
        Selection::Region(_) | Selection::SketchEntity(_) => (vec![], None),
    }
}

pub fn measure(state: &RegenState, sel: &[Selection]) -> Measurement {
    let mut m = Measurement::default();
    let mut length = 0.0;
    let mut area = 0.0;
    let mut volume = 0.0;
    let mut com = DVec3::ZERO;
    for s in sel {
        match s {
            Selection::Edge(e) => {
                if let Some(i) = state.body(e.body).and_then(|b| cad_kernel::edge_info(&b.solid, e.tag)) {
                    length += i.length;
                    if let cad_kernel::EdgeKind::Circle { radius, .. } = i.kind {
                        m.radius = Some(radius);
                    }
                }
            }
            Selection::Face(f) => {
                if let Some(i) = state.body(f.body).and_then(|b| cad_kernel::face_info(&b.solid, f.tag)) {
                    area += i.area;
                    if let cad_kernel::FaceKind::Cylinder { radius, .. } = i.kind {
                        m.radius = Some(radius);
                    }
                }
            }
            Selection::Body(id) => {
                if let Some(b) = state.body(*id) {
                    let mp = cad_kernel::mass_properties(&b.solid, 1.0);
                    volume += mp.volume;
                    com += mp.centroid * mp.volume;
                    area += mp.area;
                }
            }
            _ => {}
        }
    }
    if length > 0.0 {
        m.length = Some(length);
    }
    if area > 0.0 {
        m.area = Some(area);
    }
    if volume > 0.0 {
        m.volume = Some(volume);
        m.center_of_mass = Some(com / volume);
    }
    if sel.len() == 2 {
        let (pa, da) = sample(state, &sel[0]);
        let (pb, db) = sample(state, &sel[1]);
        let mut best = (f64::INFINITY, DVec3::ZERO, DVec3::ZERO);
        for a in &pa {
            for b in &pb {
                let d = a.distance(*b);
                if d < best.0 {
                    best = (d, *a, *b);
                }
            }
        }
        if best.0.is_finite() {
            m.distance = Some(best.0);
            m.points = Some((best.1, best.2));
        }
        if let (Some(a), Some(b)) = (da, db) {
            m.angle = Some(a.angle_between(b).min(std::f64::consts::PI - a.angle_between(b)));
        }
    }
    m
}
