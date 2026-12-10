//! STEP AP214 export of B-rep solids (ADR-025).
//!
//! Every face whose exact surface is writable — plane, cylinder, cone,
//! sphere, torus, surface of revolution / linear extrusion, (rational)
//! B-spline — is written as an ADVANCED_FACE on that surface, also after
//! booleans: edge curves are re-fitted to the exact intersection (line,
//! circle, ellipse, else a C¹ cubic B-spline through points projected onto
//! both adjacent surfaces; degree-1 polylines on bilinear grids). Faces
//! that cannot be written exactly, or whose boundary fails the self-check
//! ([`plan::check`]), are written as planar triangles inside the same
//! ADVANCED_BREP (edges shared, so the shell stays closed). Solids without
//! any exact face are written as a FACETED_BREP. Each solid becomes its
//! own product.

mod emit;
mod faceted;
pub mod plan;
mod product;
mod writer;

use crate::solid::Solid;
use writer::StepWriter;

/// What the exact writer would do with a solid.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StepReport {
    pub faces: usize,
    /// Faces written on their exact surface.
    pub exact_faces: usize,
    /// Edges that could not be fitted exactly (written as polylines).
    pub polyline_edges: usize,
    /// One line per face written as facets (index, surface, reason).
    pub fallback: Vec<String>,
}

/// Plan the export of `s` and report exact / faceted faces.
pub fn step_report(s: &Solid) -> StepReport {
    if s.is_empty() {
        return StepReport::default();
    }
    let prepared = plan::absorb_slivers(s);
    let s = prepared.as_ref().unwrap_or(s);
    let p = plan::plan(s);
    StepReport { faces: s.faces.len(), exact_faces: p.exact_faces(), polyline_edges: p.polyline_edges, fallback: p.log }
}

/// True if every face of `s` would be written on its exact surface.
pub fn step_is_exact(s: &Solid) -> bool {
    let r = step_report(s);
    r.faces > 0 && r.exact_faces == r.faces
}

/// True if at least one face of `s` would be written exactly.
pub fn step_has_exact_faces(s: &Solid) -> bool {
    step_report(s).exact_faces > 0
}

/// Write named solids as one STEP AP214 file (returned as text).
pub fn step_export(solids: &[(&str, &Solid)]) -> String {
    step_export_logged(solids).0
}

/// Like [`step_export`], also returning one log line per face that fell
/// back to facets (prefixed with the solid name).
pub fn step_export_logged(solids: &[(&str, &Solid)]) -> (String, Vec<String>) {
    let mut w = StepWriter::new();
    let mut log = Vec::new();
    let (app, ctx) = product::contexts(&mut w);
    for (name, s) in solids {
        if s.is_empty() {
            continue;
        }
        let prepared = plan::absorb_slivers(s);
        let s = prepared.as_ref().unwrap_or(s);
        let p = plan::plan(s);
        log.extend(p.log.iter().map(|l| format!("{name}: {l}")));
        let rep = if p.exact_faces() == 0 { faceted::write_faceted(&mut w, s, ctx) } else { emit::write_advanced(&mut w, s, &p, ctx) };
        product::product(&mut w, app, name, rep);
    }
    let first = solids.first().map(|s| s.0).unwrap_or("model");
    (w.finish(&format!("{first}.step")), log)
}

/// Convenience: a single solid.
pub fn step_export_solid(name: &str, s: &Solid) -> String {
    step_export(&[(name, s)])
}

#[cfg(test)]
mod tests;
