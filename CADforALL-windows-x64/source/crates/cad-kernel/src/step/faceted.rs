//! Faceted B-rep (one planar triangle face per mesh triangle).

use super::writer::{ref_list, StepWriter};
use crate::solid::Solid;

/// Write a FACETED_BREP_SHAPE_REPRESENTATION; returns its id.
pub fn write_faceted(w: &mut StepWriter, s: &Solid, ctx: usize) -> usize {
    let m = &s.mesh;
    let pts: Vec<usize> = m.positions.iter().map(|p| w.point(*p)).collect();
    let mut faces = Vec::with_capacity(m.triangles.len());
    for (i, t) in m.triangles.iter().enumerate() {
        let [a, b, c] = m.triangle(i);
        let n = (b - a).cross(c - a);
        if n.length_squared() < 1e-300 {
            continue;
        }
        let loop_id = w.add(format!("POLY_LOOP('',({}))", ref_list(&[pts[t[0] as usize], pts[t[1] as usize], pts[t[2] as usize]])));
        let bound = w.add(format!("FACE_OUTER_BOUND('',#{loop_id},.T.)"));
        let ax = w.axis2(a, n, b - a);
        let plane = w.add(format!("PLANE('',#{ax})"));
        faces.push(w.add(format!("FACE_SURFACE('',(#{bound}),#{plane},.T.)")));
    }
    let shell = w.add(format!("CLOSED_SHELL('',({}))", ref_list(&faces)));
    let brep = w.add(format!("FACETED_BREP('',#{shell})"));
    let origin = w.axis2(cad_core::DVec3::ZERO, cad_core::DVec3::Z, cad_core::DVec3::X);
    w.add(format!("FACETED_BREP_SHAPE_REPRESENTATION('',(#{origin},#{brep}),#{ctx})"))
}
