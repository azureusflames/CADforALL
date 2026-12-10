//! Minimal direct face offset for planar and cylindrical faces (used by the
//! Fit feature).
//!
//! The solid's watertight mesh shares vertices between faces, so moving the
//! vertices of the selected faces (planes along their normal, cylinders
//! radially) and rebuilding the B-rep with the offset surfaces keeps the
//! body closed. Exact for faces bounded by perpendicular planes or by
//! curved neighbours (a hole through a plate, a pin with flat ends, slot
//! walls between a floor and the top face); a planar neighbour that would
//! be tilted by the move is rejected instead of silently distorting it.
//! Small offsets only: triangles that would fold over are reported.

use cad_core::{DVec3, FaceTag};
use cad_geom::Surface;
use cad_kernel::{FaceDef, Solid};
use std::collections::BTreeSet;

/// Offset faces by `removal` (mm along the face normal *into* the material:
/// positive grows holes / shrinks shafts and tabs, negative adds material).
pub fn offset_faces(solid: &Solid, offsets: &[(FaceTag, f64)]) -> Result<Solid, String> {
    let mesh = &solid.mesh;
    let n = mesh.positions.len();
    let mut disp = vec![DVec3::ZERO; n];
    let mut moved = vec![false; n];
    let mut selected = BTreeSet::new();
    let mut defs: Vec<FaceDef> = solid.faces.iter().map(|f| FaceDef::new(f.tag, f.surface.clone())).collect();
    for &(tag, d) in offsets {
        let idx = solid.face_index(tag).ok_or("a fit face no longer exists")?;
        if !d.is_finite() {
            return Err("offset is not a number".into());
        }
        if d == 0.0 || !selected.insert(idx) {
            continue;
        }
        let face = &solid.faces[idx];
        let sign = if face.reversed { -1.0 } else { 1.0 };
        let verts: BTreeSet<usize> = mesh
            .triangles
            .iter()
            .zip(&mesh.face_ids)
            .filter(|(_, f)| **f as usize == idx)
            .flat_map(|(t, _)| t.iter().map(|&v| v as usize))
            .collect();
        match &face.surface {
            Surface::Plane(p) => {
                let n_out = p.normal.normalize() * sign;
                for &v in &verts {
                    disp[v] -= n_out * d;
                    moved[v] = true;
                }
                let mut q = *p;
                q.origin -= n_out * d;
                defs[idx].surface = Surface::Plane(q);
            }
            Surface::Cylinder { axis, ref_dir, radius } => {
                let dir = axis.dir.normalize();
                let new_r = radius - d * sign;
                if new_r < 0.05 * radius || new_r <= 1e-6 {
                    return Err(format!("offset {d:.3} mm would collapse a Ø{:.3} mm cylinder", 2.0 * radius));
                }
                for &v in &verts {
                    let rel = mesh.positions[v] - axis.origin;
                    let radial = rel - dir * rel.dot(dir);
                    if radial.length() < 1e-12 {
                        continue;
                    }
                    disp[v] -= radial.normalize() * (d * sign);
                    moved[v] = true;
                }
                defs[idx].surface = Surface::Cylinder { axis: *axis, ref_dir: *ref_dir, radius: new_r };
            }
            other => {
                return Err(format!("only planar and cylindrical faces can be offset (got a {} face)", surface_name(other)));
            }
        }
    }
    if selected.is_empty() {
        return Ok(solid.clone());
    }
    let tol = (solid.bbox().diagonal() * 1e-7).max(1e-7);
    check_planar_neighbours(solid, &selected, &disp, &moved, tol)?;
    let mut out = mesh.clone();
    for (p, d) in out.positions.iter_mut().zip(&disp) {
        *p += *d;
    }
    check_no_folds(mesh, &out)?;
    let mut s = Solid::from_parts(defs, out).map_err(|e| e.to_string())?;
    s.exact = false;
    Ok(s)
}

fn surface_name(s: &Surface) -> &'static str {
    match s {
        Surface::Plane(_) => "planar",
        Surface::Cylinder { .. } => "cylindrical",
        Surface::Cone { .. } => "conical",
        Surface::Sphere { .. } => "spherical",
        Surface::Torus { .. } => "toroidal",
        _ => "free-form",
    }
}

/// Planar faces next to moved vertices must contain the move (else the
/// neighbour would tilt and no longer be a plane).
fn check_planar_neighbours(solid: &Solid, selected: &BTreeSet<usize>, disp: &[DVec3], moved: &[bool], tol: f64) -> Result<(), String> {
    let mesh = &solid.mesh;
    for (t, &f) in mesh.triangles.iter().zip(&mesh.face_ids) {
        let f = f as usize;
        if selected.contains(&f) {
            continue;
        }
        let Surface::Plane(p) = &solid.faces[f].surface else { continue };
        for &v in t {
            let v = v as usize;
            if moved[v] && disp[v].dot(p.normal.normalize()).abs() > tol {
                return Err("a planar face next to the fit face is not perpendicular to it; only faces bounded by perpendicular planes or curved faces can be offset".into());
            }
        }
    }
    Ok(())
}

fn check_no_folds(before: &cad_mesh::Mesh, after: &cad_mesh::Mesh) -> Result<(), String> {
    for i in 0..before.triangles.len() {
        let [a, b, c] = before.triangle(i);
        let [p, q, r] = after.triangle(i);
        let n0 = (b - a).cross(c - a);
        let n1 = (q - p).cross(r - p);
        if n0.length_squared() > 0.0 && n0.dot(n1) <= 0.0 {
            return Err("offset too large for this geometry (faces would fold over)".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_core::{Axis, DVec2, Plane, Role};
    use cad_geom::{Curve2, Loop2, Region2, Segment2};
    use cad_kernel::FaceKind;

    /// 40×40×10 plate with a Ø10 hole at the origin.
    fn plate_with_hole() -> Solid {
        let l = |a: (f64, f64), b: (f64, f64), s| Segment2 { curve: Curve2::Line { a: DVec2::new(a.0, a.1), b: DVec2::new(b.0, b.1) }, source: s };
        let outer = Loop2 { segments: vec![l((-20., -20.), (20., -20.), 1), l((20., -20.), (20., 20.), 2), l((20., 20.), (-20., 20.), 3), l((-20., 20.), (-20., -20.), 4)] };
        let mut hole = Loop2 { segments: vec![Segment2 { curve: Curve2::Circle { center: DVec2::ZERO, radius: 5.0 }, source: 5 }] };
        hole.reverse();
        cad_kernel::extrude(1, &Plane::XY, &[Region2 { outer, holes: vec![hole] }], DVec3::Z, 0.0, 10.0, 0.0).unwrap()
    }

    fn cyl_tag(s: &Solid) -> FaceTag {
        s.faces.iter().find(|f| matches!(f.surface, Surface::Cylinder { .. })).unwrap().tag
    }

    #[test]
    fn hole_grows_by_the_offset() {
        let s = plate_with_hole();
        let v0 = s.volume();
        let tag = cyl_tag(&s);
        let o = offset_faces(&s, &[(tag, 0.15)]).unwrap();
        assert!(cad_kernel::is_watertight(&o.mesh));
        match cad_kernel::face_info(&o, tag).unwrap().kind {
            FaceKind::Cylinder { radius, .. } => assert!((radius - 5.15).abs() < 1e-9, "{radius}"),
            k => panic!("{k:?}"),
        }
        // Removed volume ≈ π (5.15² − 5²) · 10 (polygonal hole: within 1 %).
        let dv = v0 - o.volume();
        let exact = std::f64::consts::PI * (5.15f64.powi(2) - 25.0) * 10.0;
        assert!((dv - exact).abs() / exact < 0.01, "{dv} vs {exact}");
    }

    #[test]
    fn shaft_shrinks_and_planar_side_moves() {
        let c = cad_kernel::primitives::cylinder(2, 4.0, 20.0).unwrap();
        let tag = FaceTag::new(2, Role::Primitive, 0, 0);
        let o = offset_faces(&c, &[(tag, 0.25)]).unwrap();
        match &o.face(tag).unwrap().surface {
            Surface::Cylinder { radius, .. } => assert!((radius - 3.75).abs() < 1e-12),
            _ => panic!(),
        }
        let b = cad_kernel::primitives::box_solid(3, 10.0, 10.0, 10.0).unwrap();
        let right = FaceTag::new(3, Role::Primitive, 1, 0);
        let o = offset_faces(&b, &[(right, 0.4)]).unwrap();
        assert!((o.volume() - 960.0).abs() < 1e-6, "{}", o.volume());
        assert!(o.bbox().max.x < 5.0 - 0.39);
    }

    #[test]
    fn rejects_unsupported_faces() {
        let c = cad_kernel::primitives::cone(4, 5.0, 2.0, 5.0).unwrap();
        let side = FaceTag::new(4, Role::Primitive, 0, 0);
        assert!(offset_faces(&c, &[(side, 0.1)]).is_err());
        let _ = Axis::Z;
    }
}
