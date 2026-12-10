//! Hole placement: resolve sketch points / face points to an entry point
//! and a direction into the material.

use crate::feature::{HoleFeature, HoleLocation};
use crate::ids::BodyId;
use crate::refs::{FaceRef, SketchEntityRef};
use crate::regen::error::{RResult, RegenError};
use crate::regen::eval::Evaluator;
use crate::regen::resolve::face_info;
use crate::regen::state::RegenState;
use cad_core::{DVec2, DVec3, Plane};
use cad_kernel::FaceKind;
use cad_mesh::{query::ray_pick, Bvh};
use cad_sketch::Geometry;

/// One hole: entry point on the axis and unit direction into the material.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoleSite {
    pub origin: DVec3,
    pub dir: DVec3,
}

/// The 2D frame face points are given in: origin = world origin projected
/// onto the face plane, x axis = world X projected (faces facing up/down)
/// or `Z × n` (side faces), y = n × x. Independent of the face outline, so
/// a hole stays put when the face grows and follows it when it moves along
/// its normal.
pub fn face_frame(plane: &Plane) -> Plane {
    let n = plane.normal.normalize();
    let x = if n.z.abs() >= 0.5 { DVec3::X - n * n.x } else { DVec3::Z.cross(n) }.normalize();
    let origin = plane.project(DVec3::ZERO);
    Plane::new(origin, n, x)
}

/// Outward plane of a planar face.
pub fn planar_face(state: &RegenState, f: &FaceRef) -> RResult<Plane> {
    match face_info(state, f)?.kind {
        FaceKind::Plane { plane } => Ok(plane),
        _ => Err(RegenError::Invalid("hole points must lie on a planar face".into())),
    }
}

/// Face-frame coordinates of a world point (for GUI clicks / automation).
pub fn face_point_coords(state: &RegenState, f: &FaceRef, p: DVec3) -> RResult<DVec2> {
    Ok(face_frame(&planar_face(state, f)?).to_local(p))
}

/// World position and sketch-plane normal of a sketch point (or the centre
/// of a sketch circle / arc / ellipse).
pub fn sketch_point(state: &RegenState, r: &SketchEntityRef) -> RResult<(DVec3, DVec3)> {
    let sk = state.sketches.get(&r.sketch).ok_or_else(|| RegenError::MissingRef(format!("sketch {}", r.sketch)))?;
    let e = sk.sketch.entities.get(&r.entity).ok_or_else(|| RegenError::MissingRef(format!("sketch point {}", r.entity)))?;
    let pos = match &e.geom {
        Geometry::Point { pos } => Some(*pos),
        Geometry::Circle { center, .. } | Geometry::Arc { center, .. } | Geometry::Ellipse { center, .. } => sk.sketch.point_pos(*center),
        _ => None,
    }
    .ok_or_else(|| RegenError::Invalid("hole locations must be sketch points or circle centres".into()))?;
    Ok((sk.plane.to_world(pos), sk.plane.normal.normalize()))
}

/// Bodies a hole may cut (explicit targets or all bodies).
pub fn candidate_bodies(state: &RegenState, targets: &[BodyId]) -> Vec<BodyId> {
    state.bodies.iter().filter(|b| targets.is_empty() || targets.contains(&b.id)).map(|b| b.id).collect()
}

/// Of `n` and `-n`, the direction that goes into the material from `p`
/// (inside just below, else the side a body is hit on); defaults to `-n`.
fn into_material(state: &RegenState, bodies: &[BodyId], p: DVec3, n: DVec3) -> DVec3 {
    let solids: Vec<_> = bodies.iter().filter_map(|b| state.body(*b)).map(|b| b.solid.clone()).collect();
    let size = solids.iter().map(|s| s.bbox().diagonal()).fold(1.0, f64::max);
    let probe = (size * 1e-5).max(1e-4);
    for d in [-n, n] {
        if solids.iter().any(|s| cad_kernel::point_inside(&s.mesh, p + d * probe)) {
            return d;
        }
    }
    let hit = |d: DVec3| solids.iter().filter_map(|s| ray_pick(&s.mesh, &Bvh::from_mesh(&s.mesh), p, d).map(|h| h.distance)).fold(f64::INFINITY, f64::min);
    if hit(n) < hit(-n) { n } else { -n }
}

/// Resolve every location of the feature (in order).
pub fn resolve_sites(state: &RegenState, eval: &Evaluator, p: &HoleFeature) -> RResult<Vec<HoleSite>> {
    if p.locations.is_empty() {
        return Err(RegenError::Invalid("select hole locations: sketch points or points on a planar face".into()));
    }
    let bodies = candidate_bodies(state, &p.targets);
    let flip = if p.flip { -1.0 } else { 1.0 };
    p.locations
        .iter()
        .map(|loc| {
            let (origin, dir) = match loc {
                HoleLocation::SketchPoint(r) => {
                    let (o, n) = sketch_point(state, r)?;
                    (o, into_material(state, &bodies, o, n))
                }
                HoleLocation::FacePoint { face, x, y } => {
                    let plane = planar_face(state, face)?;
                    let o = face_frame(&plane).to_world(DVec2::new(eval.length(x)?, eval.length(y)?));
                    (o, -plane.normal.normalize())
                }
            };
            Ok(HoleSite { origin, dir: dir * flip })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_follow_world_axes() {
        let top = face_frame(&Plane::new(DVec3::new(5.0, 5.0, 20.0), DVec3::Z, DVec3::Y));
        assert!((top.origin - DVec3::new(0.0, 0.0, 20.0)).length() < 1e-12);
        assert!((top.x_dir - DVec3::X).length() < 1e-12 && (top.y_dir - DVec3::Y).length() < 1e-12);
        let front = face_frame(&Plane::new(DVec3::new(1.0, -4.0, 2.0), -DVec3::Y, DVec3::X));
        assert!((front.x_dir - DVec3::X).length() < 1e-12 && (front.y_dir - DVec3::Z).length() < 1e-12);
        assert!((front.origin - DVec3::new(0.0, -4.0, 0.0)).length() < 1e-12);
    }
}
