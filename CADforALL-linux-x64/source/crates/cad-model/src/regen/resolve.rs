//! Resolve references (planes, axes, regions, faces, edges) against the
//! current regeneration state.

use super::error::{RResult, RegenError};
use super::state::RegenState;
use crate::refs::{AxisRef, FaceRef, PlaneRef, RegionRef};
use cad_core::{Axis, Plane};
use cad_geom::Region2;
use cad_kernel::FaceKind;

pub fn resolve_plane(state: &RegenState, r: &PlaneRef) -> RResult<Plane> {
    match r {
        PlaneRef::Top => Ok(Plane::XY),
        PlaneRef::Front => Ok(Plane::XZ),
        PlaneRef::Right => Ok(Plane::YZ),
        PlaneRef::Feature(id) => state
            .planes
            .get(id)
            .copied()
            .ok_or_else(|| RegenError::MissingRef(format!("plane feature {id}"))),
        PlaneRef::Face(f) => face_plane(state, f),
    }
}

/// Plane of a planar face, oriented with the outward normal.
pub fn face_plane(state: &RegenState, f: &FaceRef) -> RResult<Plane> {
    let info = face_info(state, f)?;
    match info.kind {
        FaceKind::Plane { plane } => {
            // Put origin at the face centroid projection for nicer sketching.
            Ok(Plane { origin: plane.project(info.centroid), ..plane })
        }
        _ => Err(RegenError::Invalid("selected face is not planar".into())),
    }
}

pub fn face_info(state: &RegenState, f: &FaceRef) -> RResult<cad_kernel::FaceInfo> {
    let body = state
        .body(f.body)
        .ok_or_else(|| RegenError::MissingRef(format!("body {}", f.body)))?;
    cad_kernel::face_info(&body.solid, f.tag).ok_or_else(|| RegenError::MissingRef("face no longer exists".into()))
}

pub fn resolve_axis(state: &RegenState, r: &AxisRef) -> RResult<Axis> {
    match r {
        AxisRef::X => Ok(Axis::X),
        AxisRef::Y => Ok(Axis::Y),
        AxisRef::Z => Ok(Axis::Z),
        AxisRef::Feature(id) => state
            .axes
            .get(id)
            .copied()
            .ok_or_else(|| RegenError::MissingRef(format!("axis feature {id}"))),
        AxisRef::Edge(e) => {
            let body = state
                .body(e.body)
                .ok_or_else(|| RegenError::MissingRef(format!("body {}", e.body)))?;
            let info = cad_kernel::edge_info(&body.solid, e.tag)
                .ok_or_else(|| RegenError::MissingRef("edge no longer exists".into()))?;
            match info.kind {
                cad_kernel::EdgeKind::Line { a, b } => Ok(Axis::new(a, b - a)),
                cad_kernel::EdgeKind::Circle { center, axis, .. } => Ok(Axis::new(center, axis)),
                _ => {
                    let (a, b) = (info.start, info.end);
                    if (b - a).length() < 1e-9 {
                        Err(RegenError::Invalid("edge does not define an axis".into()))
                    } else {
                        Ok(Axis::new(a, b - a))
                    }
                }
            }
        }
        AxisRef::Face(f) => {
            let info = face_info(state, f)?;
            match info.kind {
                FaceKind::Plane { plane } => Ok(Axis::new(info.centroid, plane.normal)),
                FaceKind::Cylinder { axis, .. } | FaceKind::Cone { axis, .. } | FaceKind::Torus { axis, .. } => Ok(axis),
                _ => Err(RegenError::Invalid("face does not define an axis".into())),
            }
        }
        AxisRef::SketchLine(s) => {
            let sk = state
                .sketches
                .get(&s.sketch)
                .ok_or_else(|| RegenError::MissingRef(format!("sketch {}", s.sketch)))?;
            let (a, b) = super::features::sketch_line_points(&sk.sketch, s.entity)
                .ok_or_else(|| RegenError::MissingRef("sketch line".into()))?;
            let (a, b) = (sk.plane.to_world(a), sk.plane.to_world(b));
            Ok(Axis::new(a, b - a))
        }
    }
}

/// Group region references by sketch, returning (plane, regions) per sketch.
pub fn resolve_regions(state: &RegenState, refs: &[RegionRef]) -> RResult<Vec<(Plane, Vec<Region2>)>> {
    let mut out: Vec<(crate::ids::FeatureId, Plane, Vec<Region2>)> = Vec::new();
    for r in refs {
        let sk = state
            .sketches
            .get(&r.sketch)
            .ok_or_else(|| RegenError::MissingRef(format!("sketch {}", r.sketch)))?;
        let reg = sk
            .regions
            .iter()
            .find(|x| x.id == r.region)
            .ok_or_else(|| RegenError::MissingRef("sketch region no longer exists".into()))?;
        match out.iter_mut().find(|(id, _, _)| *id == r.sketch) {
            Some(e) => e.2.push(reg.region.clone()),
            None => out.push((r.sketch, sk.plane, vec![reg.region.clone()])),
        }
    }
    if out.is_empty() {
        return Err(RegenError::Invalid("no profile selected".into()));
    }
    Ok(out.into_iter().map(|(_, p, r)| (p, r)).collect())
}
