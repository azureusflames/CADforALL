//! Face offset wrapper for the Fit feature, delegating directly to
//! `cad_kernel::direct::offset_faces_multi` so non-orthogonal planar
//! neighbours, split coplanar faces, and curved neighbours are re-intersected
//! against exact surfaces without double-displacing shared seam vertices.

use cad_core::FaceTag;
use cad_kernel::Solid;

/// Offset faces by `removal` (mm along the face normal *into* the material:
/// positive grows holes / shrinks shafts and tabs, negative adds material).
pub fn offset_faces(solid: &Solid, offsets: &[(FaceTag, f64)]) -> Result<Solid, String> {
    if offsets.is_empty() {
        return Ok(solid.clone());
    }
    let mut outward = Vec::with_capacity(offsets.len());
    for &(tag, d) in offsets {
        if solid.face_index(tag).is_none() {
            return Err("a fit face no longer exists".into());
        }
        if !d.is_finite() {
            return Err("offset is not a number".into());
        }
        outward.push((tag, -d));
    }
    cad_kernel::direct::offset_faces_multi(solid, 0, &outward).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_core::{DVec2, DVec3, Plane, Role};
    use cad_geom::{Curve2, Loop2, Region2, Segment2, Surface};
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
    fn rejects_collapsing_offsets_and_handles_non_orthogonal_corners() {
        let c = cad_kernel::primitives::cylinder(4, 2.0, 10.0).unwrap();
        let side = FaceTag::new(4, Role::Primitive, 0, 0);
        assert!(offset_faces(&c, &[(side, 2.5)]).is_err());

        // Hexagonal prism: offsetting two adjacent 120° faces simultaneously keeps exact planes.
        let hex: Vec<Segment2> = (0..6)
            .map(|i| {
                let a0 = i as f64 * std::f64::consts::PI / 3.0;
                let a1 = (i + 1) as f64 * std::f64::consts::PI / 3.0;
                Segment2 {
                    curve: Curve2::Line {
                        a: DVec2::new(10.0 * a0.cos(), 10.0 * a0.sin()),
                        b: DVec2::new(10.0 * a1.cos(), 10.0 * a1.sin()),
                    },
                    source: (i + 1) as u64,
                }
            })
            .collect();
        let prism = cad_kernel::extrude(5, &Plane::XY, &[Region2 { outer: Loop2 { segments: hex }, holes: vec![] }], DVec3::Z, 0.0, 10.0, 0.0).unwrap();
        let f1 = FaceTag::new(5, Role::Side, 1, 0);
        let f2 = FaceTag::new(5, Role::Side, 2, 0);
        let shrunk = offset_faces(&prism, &[(f1, 0.5), (f2, 0.5)]).unwrap();
        assert!(cad_kernel::is_watertight(&shrunk.mesh));
        assert!(shrunk.volume() < prism.volume());
    }
}
