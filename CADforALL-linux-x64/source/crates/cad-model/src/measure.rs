//! Measurements between selections (distance, angle, length, area, radius,
//! volume / mass properties).

use crate::refs::Selection;
use crate::regen::{resolve_axis, resolve_plane, RegenState};
use cad_core::{Axis, DVec3, Plane};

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

enum SampleGeom {
    Points(Vec<DVec3>),
    Plane(Plane),
    Axis(Axis),
}

/// Sample geometry of a selection + optional direction.
fn sample(state: &RegenState, s: &Selection) -> (SampleGeom, Option<DVec3>) {
    match s {
        Selection::Vertex { point, .. } => (SampleGeom::Points(vec![DVec3::from_array(*point)]), None),
        Selection::Face(f) => match state.body(f.body) {
            Some(b) => {
                let pts = cad_kernel::face_sample_points(&b.solid, f.tag);
                let dir = cad_kernel::face_info(&b.solid, f.tag).and_then(|i| match i.kind {
                    cad_kernel::FaceKind::Plane { plane } => Some(plane.normal),
                    cad_kernel::FaceKind::Cylinder { axis, .. } => Some(axis.dir),
                    _ => None,
                });
                (SampleGeom::Points(pts), dir)
            }
            None => (SampleGeom::Points(vec![]), None),
        },
        Selection::Edge(e) => match state.body(e.body) {
            Some(b) => {
                let pts = cad_kernel::edge_sample_points(&b.solid, e.tag);
                let dir = cad_kernel::edge_info(&b.solid, e.tag).and_then(|i| match i.kind {
                    cad_kernel::EdgeKind::Line { a, b } => {
                        let d = b - a;
                        (d.length_squared() > 1e-24).then(|| d.normalize())
                    }
                    cad_kernel::EdgeKind::Circle { axis, .. } => Some(axis),
                    _ => None,
                });
                (SampleGeom::Points(pts), dir)
            }
            None => (SampleGeom::Points(vec![]), None),
        },
        Selection::Body(id) => match state.body(*id) {
            Some(b) => (SampleGeom::Points(cad_kernel::tessellate(&b.solid).mesh.positions), None),
            None => (SampleGeom::Points(vec![]), None),
        },
        Selection::Plane(p) => match resolve_plane(state, p) {
            Ok(pl) => (SampleGeom::Plane(pl), Some(pl.normal)),
            Err(_) => (SampleGeom::Points(vec![]), None),
        },
        Selection::Axis(a) => match resolve_axis(state, a) {
            Ok(ax) => (SampleGeom::Axis(ax), Some(ax.dir)),
            Err(_) => (SampleGeom::Points(vec![]), None),
        },
        Selection::Region(_) | Selection::SketchEntity(_) => (SampleGeom::Points(vec![]), None),
    }
}

fn closest_between(ga: &SampleGeom, gb: &SampleGeom) -> Option<(f64, DVec3, DVec3)> {
    let mut best = (f64::INFINITY, DVec3::ZERO, DVec3::ZERO);
    match (ga, gb) {
        (SampleGeom::Points(pa), SampleGeom::Points(pb)) => {
            for a in pa {
                for b in pb {
                    let d = a.distance(*b);
                    if d < best.0 {
                        best = (d, *a, *b);
                    }
                }
            }
        }
        (SampleGeom::Points(pts), SampleGeom::Plane(pl)) => {
            for a in pts {
                let q = pl.project(*a);
                let d = a.distance(q);
                if d < best.0 {
                    best = (d, *a, q);
                }
            }
        }
        (SampleGeom::Plane(pl), SampleGeom::Points(pts)) => {
            return closest_between(&SampleGeom::Points(pts.clone()), &SampleGeom::Plane(*pl)).map(|(d, p, q)| (d, q, p));
        }
        (SampleGeom::Points(pts), SampleGeom::Axis(ax)) => {
            for a in pts {
                let q = ax.closest_point(*a);
                let d = a.distance(q);
                if d < best.0 {
                    best = (d, *a, q);
                }
            }
        }
        (SampleGeom::Axis(ax), SampleGeom::Points(pts)) => {
            return closest_between(&SampleGeom::Points(pts.clone()), &SampleGeom::Axis(*ax)).map(|(d, p, q)| (d, q, p));
        }
        (SampleGeom::Plane(pa), SampleGeom::Plane(pb)) => {
            if pa.normal.cross(pb.normal).length() < 1e-9 {
                let q = pb.project(pa.origin);
                best = (pa.origin.distance(q), pa.origin, q);
            } else {
                // Intersecting planes: find a point on the intersection line.
                let dir = pa.normal.cross(pb.normal).normalize();
                let n2 = dir.cross(pa.normal);
                let t = (pb.origin - pa.origin).dot(pb.normal) / n2.dot(pb.normal);
                let p = pa.origin + n2 * t;
                best = (0.0, p, p);
            }
        }
        (SampleGeom::Axis(aa), SampleGeom::Axis(ab)) => {
            let w0 = aa.origin - ab.origin;
            let b_dot = aa.dir.dot(ab.dir);
            let denom = 1.0 - b_dot * b_dot;
            let (s, t) = if denom.abs() < 1e-12 {
                (0.0, w0.dot(ab.dir))
            } else {
                let d_a = aa.dir.dot(w0);
                let d_b = ab.dir.dot(w0);
                ((b_dot * d_b - d_a) / denom, (d_b - b_dot * d_a) / denom)
            };
            let pa = aa.origin + aa.dir * s;
            let pb = ab.origin + ab.dir * t;
            best = (pa.distance(pb), pa, pb);
        }
        (SampleGeom::Plane(pl), SampleGeom::Axis(ax)) => {
            let dn = pl.normal.dot(ax.dir);
            if dn.abs() < 1e-9 {
                let q = pl.project(ax.origin);
                best = (ax.origin.distance(q), q, ax.origin);
            } else {
                let t = (pl.origin - ax.origin).dot(pl.normal) / dn;
                let p = ax.origin + ax.dir * t;
                best = (0.0, p, p);
            }
        }
        (SampleGeom::Axis(ax), SampleGeom::Plane(pl)) => {
            return closest_between(&SampleGeom::Plane(*pl), &SampleGeom::Axis(*ax)).map(|(d, p, q)| (d, q, p));
        }
    }
    best.0.is_finite().then_some(best)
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
        let (ga, da) = sample(state, &sel[0]);
        let (gb, db) = sample(state, &sel[1]);
        if let Some((d, p, q)) = closest_between(&ga, &gb) {
            m.distance = Some(d);
            m.points = Some((p, q));
        }
        if let (Some(a), Some(b)) = (da, db) {
            m.angle = Some(a.angle_between(b).min(std::f64::consts::PI - a.angle_between(b)));
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feature::{BooleanFeature, FeatureKind, OpKind};
    use crate::{AxisRef, BodyId, FeatureId, PlaneRef};

    #[test]
    fn exact_distance_to_plane_and_axis_and_secondary_body_refs() {
        let state = RegenState::default();
        let pt = Selection::Vertex { body: BodyId(0), point: [120.0, -45.0, 17.5] };
        let m_plane = measure(&state, &[pt, Selection::Plane(PlaneRef::Top)]);
        assert!((m_plane.distance.unwrap() - 17.5).abs() < 1e-9);

        let m_axis = measure(&state, &[pt, Selection::Axis(AxisRef::Z)]);
        assert!((m_axis.distance.unwrap() - (120.0_f64.hypot(45.0))).abs() < 1e-9);

        // Secondary body id (`sub << 48 | feature_id`) resolves back to `FeatureId`.
        let sec_body = BodyId((2u64 << 48) | 7);
        let fk = FeatureKind::Boolean(BooleanFeature {
            op: OpKind::Add,
            targets: vec![sec_body],
            tools: vec![],
            keep_tools: false,
        });
        assert_eq!(fk.referenced_features(), vec![FeatureId(7)]);
    }
}
