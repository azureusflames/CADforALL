//! STEP B-rep import → tessellated bodies.
//!
//! Supported: MANIFOLD_SOLID_BREP, BREP_WITH_VOIDS, FACETED_BREP,
//! SHELL_BASED_SURFACE_MODEL; faces on PLANE, CYLINDRICAL/CONICAL/
//! SPHERICAL/TOROIDAL_SURFACE, (rational) B-spline surfaces,
//! SURFACE_OF_REVOLUTION, SURFACE_OF_LINEAR_EXTRUSION; edges on LINE,
//! CIRCLE, ELLIPSE, (rational) B-spline curves, POLYLINE (also via
//! SURFACE_CURVE / SEAM_CURVE / TRIMMED_CURVE); units (mm/m/inch/…,
//! degrees); assemblies via NEXT_ASSEMBLY_USAGE_OCCURRENCE +
//! CONTEXT_DEPENDENT_SHAPE_REPRESENTATION / ITEM_DEFINED_TRANSFORMATION and
//! MAPPED_ITEM; colours from STYLED_ITEM.

mod assembly;
mod build;
pub mod geom;
mod style;
mod tess;
mod topology;
mod units;
#[cfg(test)]
mod tests;

use super::parser::parse;
use crate::{IoError, MeshBody, Result};
use build::Builder;
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct ImportOptions {
    /// Chordal tolerance relative to each solid's size (used when `chord_tol` is None).
    pub relative_chord: f64,
    /// Absolute chordal tolerance in mm.
    pub chord_tol: Option<f64>,
    /// Maximum angle (radians) between adjacent facets along curved surfaces.
    pub angle_tol: f64,
}

impl Default for ImportOptions {
    fn default() -> Self {
        ImportOptions { relative_chord: 5e-4, chord_tol: None, angle_tol: 0.2 }
    }
}

pub fn read(text: &str) -> Result<Vec<MeshBody>> {
    read_with(text, &ImportOptions::default())
}

/// Size of a solid from its vertex points.
fn extent(b: &Builder, faces: &[(u64, bool)]) -> f64 {
    let mut bb = cad_core::BBox3::EMPTY;
    for (fid, _) in faces.iter().take(5000) {
        if let Some(fd) = topology::face_def(b, *fid, false) {
            for l in &fd.loops {
                match l {
                    topology::LoopDef::Edges(es) => {
                        for (e, _) in es {
                            if let Some(ec) = b.f.get(*e) {
                                for k in [1, 2] {
                                    if let Some(p) = b.point(ec.arg(k)) {
                                        bb.extend(p);
                                    }
                                }
                            }
                        }
                    }
                    topology::LoopDef::Poly(ps) => ps.iter().for_each(|p| bb.extend(*p)),
                }
            }
        }
    }
    if bb.is_empty() { 1.0 } else { bb.diagonal().max(1e-6) }
}

/// Parse and tessellate every solid occurrence in a STEP file.
pub fn read_with(text: &str, opts: &ImportOptions) -> Result<Vec<MeshBody>> {
    let f = parse(text)?;
    let b = Builder { f: &f, u: units::file_units(&f) };
    let insts = assembly::instances(&b);
    if insts.is_empty() {
        return Err(IoError::parse("STEP", "no solid or surface model found"));
    }
    let cols = style::colours(&f);
    type SolidKey = (u64, u64, u64);
    type CachedBody = (cad_mesh::Mesh, Option<[f32; 4]>);
    let mut cache: HashMap<SolidKey, CachedBody> = HashMap::new();
    let mut out = Vec::new();
    for inst in insts {
        let key = (inst.solid, inst.units.len.to_bits(), inst.units.ang.to_bits());
        cache.entry(key).or_insert_with(|| {
            let sb = b.with_units(inst.units);
            let faces = topology::solid_faces(&sb, inst.solid);
            let size = extent(&sb, &faces);
            let chord = opts.chord_tol.unwrap_or(size * opts.relative_chord).max(1e-5);
            let tol = tess::Tol { chord, angle: opts.angle_tol.clamp(0.01, 1.0) };
            let (mesh, _failed) = tess::tessellate(&sb, &faces, tol);
            let colour = style::body_colour(&f, &cols, inst.solid, &faces);
            (mesh, colour)
        });
        let (mesh, color) = &cache[&key];
        if mesh.triangles.is_empty() {
            continue;
        }
        out.push(MeshBody { name: inst.name, mesh: mesh.clone(), transform: inst.transform, color: *color });
    }
    if out.is_empty() {
        return Err(IoError::parse("STEP", "no face could be tessellated"));
    }
    Ok(out)
}
