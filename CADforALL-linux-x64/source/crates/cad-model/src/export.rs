//! Mesh exports at a chosen quality (ADR-025): regenerate a part studio at
//! the export resolution on the side (nothing in the document or its undo
//! history changes) and estimate the result size beforehand.

use crate::document::Document;
use crate::ids::ItemId;
use crate::regen::RegenState;
use crate::resolution::{ExportQuality, ModelResolution};
use cad_geom::Surface;
use cad_kernel::{Resolution, Solid};
use std::sync::atomic::AtomicBool;

/// Regenerate `studio` at export quality `q`. Returns None when the
/// quality is "same as model" (use the session's results), the studio does
/// not exist, or `cancel` was set.
pub fn regenerate_for_export(doc: &Document, studio: ItemId, q: &ExportQuality, cancel: Option<&AtomicBool>) -> Option<RegenState> {
    let res = q.to_kernel()?;
    let st = doc.studio(studio)?;
    crate::regen::regenerate_at(doc, st, res, cancel)
}

/// Estimated mesh size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MeshEstimate {
    pub triangles: usize,
    pub vertices: usize,
}

fn segs(r: f64, size: f64, res: &Resolution) -> f64 {
    cad_geom::sampling::segments_for_arc(r.max(1e-6), std::f64::consts::TAU, res.chord_for(size), res.angle_tol) as f64
}

/// Characteristic radii of a face (for the segment-count ratio) and the
/// number of curved directions.
fn face_radii(s: &Surface, size: f64) -> (f64, f64, u8) {
    match s {
        Surface::Plane(_) | Surface::Faceted => (0.0, 0.0, 0),
        Surface::Cylinder { radius, .. } | Surface::Cone { radius, .. } => (radius.abs().max(size * 0.01), 0.0, 1),
        Surface::Extrusion { .. } => (size * 0.25, 0.0, 1),
        Surface::Sphere { radius, .. } => (*radius, *radius, 2),
        Surface::Torus { major, minor, .. } => (*minor, major + minor, 2),
        Surface::Revolution { .. } | Surface::Nurbs(_) => (size * 0.25, size * 0.25, 2),
    }
}

/// Estimate the triangle count of `s` rebuilt at `to` (it was built at
/// `from`): curved faces scale with the segment-count ratio per curved
/// direction, planar faces with the refinement of their curved neighbours.
pub fn estimate_triangles(s: &Solid, from: Resolution, to: Resolution) -> usize {
    if from == to {
        return s.mesh.triangles.len();
    }
    let size = s.bbox().diagonal().max(1e-6);
    let mut count = vec![0usize; s.faces.len()];
    for &f in &s.mesh.face_ids {
        count[f as usize] += 1;
    }
    let ratio = |r: f64| (segs(r, size, &to) / segs(r, size, &from)).max(1e-3);
    let mut curved_ratios = Vec::new();
    let mut total = 0.0;
    for (i, f) in s.faces.iter().enumerate() {
        let (r1, r2, dirs) = face_radii(&f.surface, size);
        let k = match dirs {
            0 => continue,
            1 => ratio(r1),
            _ => ratio(r1) * ratio(r2),
        };
        curved_ratios.push(ratio(r1));
        total += count[i] as f64 * k;
    }
    let planar_k = if curved_ratios.is_empty() { 1.0 } else { curved_ratios.iter().sum::<f64>() / curved_ratios.len() as f64 };
    for (i, f) in s.faces.iter().enumerate() {
        if face_radii(&f.surface, size).2 == 0 {
            total += count[i] as f64 * planar_k;
        }
    }
    total.round().max(0.0) as usize
}

/// Estimate the mesh of `solids` exported at `q` from a model built at `model`.
pub fn estimate(solids: &[&Solid], model: &ModelResolution, q: &ExportQuality) -> MeshEstimate {
    let from = model.to_kernel();
    let to = q.to_kernel().unwrap_or(from);
    let triangles: usize = solids.iter().map(|s| estimate_triangles(s, from, to)).sum();
    MeshEstimate { triangles, vertices: triangles / 2 + 2 * solids.len() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resolution::ExportPreset;

    #[test]
    fn sphere_estimate_tracks_actual() {
        let s = cad_kernel::primitives::sphere(1, 25.0).unwrap();
        let q = ExportQuality::preset(ExportPreset::PrintFine);
        let to = q.to_kernel().unwrap();
        let fine = cad_kernel::with_resolution(to, || cad_kernel::primitives::sphere(1, 25.0).unwrap());
        let est = estimate_triangles(&s, Resolution::NORMAL, to) as f64;
        let actual = fine.mesh.triangles.len() as f64;
        assert!(est / actual > 0.5 && est / actual < 2.0, "estimate {est} vs actual {actual}");
        let b = cad_kernel::primitives::box_solid(1, 10.0, 10.0, 10.0).unwrap();
        assert_eq!(estimate_triangles(&b, Resolution::NORMAL, to), 12);
    }
}
