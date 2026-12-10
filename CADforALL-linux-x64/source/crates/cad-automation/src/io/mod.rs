//! export / import commands.
//!
//! * 3D: .stl .obj .3mf .step/.stp .gltf .glb (exact STEP when possible).
//! * 2D: .dxf/.svg of a sketch (`"sketch"`), or of a drawing; .pdf drawing.
//!   Without an existing drawing tab an automatic 4-view sheet is made.

mod drawing;
mod sketch2d;

use crate::engine::Ctx;
use crate::protocol::command::{Export, Import};
use crate::protocol::{CmdError, CmdResult, ErrorCode};
use cad_io::{FileFormat, MeshBody};
use cad_model::feature::{FeatureKind, ImportFeature, SketchFeature};
use cad_model::{ExportPreset, ExportQuality};
use serde_json::{json, Value};
use std::path::Path;

fn ext(p: &Path) -> String {
    p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

/// Export quality from the `quality` / `chord_tol` / `angle_tol` arguments
/// (default: Print (fine), 0.003 mm).
fn export_quality(a: &Export) -> CmdResult<ExportQuality> {
    let custom = a.chord_tol.is_some() || a.angle_tol.is_some();
    let preset = match &a.quality {
        Some(q) => ExportPreset::parse(q).ok_or_else(|| {
            CmdError::invalid(format!("unknown export quality {q:?}")).with_hint("use model, draft, standard, fine (default), ultra or custom (with chord_tol / angle_tol)")
        })?,
        None if custom => ExportPreset::Custom,
        None => ExportPreset::PrintFine,
    };
    let mut q = ExportQuality::preset(preset);
    if let Some(c) = a.chord_tol {
        if !(c.is_finite() && c > 0.0) {
            return Err(CmdError::invalid("chord_tol must be a positive number of mm"));
        }
        q.chord_mm = c.max(cad_model::resolution::MIN_EXPORT_CHORD_MM);
    }
    if let Some(d) = a.angle_tol {
        if !(d.is_finite() && d > 0.0) {
            return Err(CmdError::invalid("angle_tol must be a positive number of degrees"));
        }
        q.angle_deg = d;
    }
    Ok(q)
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

impl Ctx<'_> {
    pub fn export(&mut self, a: Export) -> CmdResult<Value> {
        let p = self.engine.path(&a.path);
        if let Some(dir) = p.parent().filter(|d| !d.as_os_str().is_empty())
            && !dir.exists()
        {
            return Err(CmdError::io(format!("folder {} does not exist", dir.display())));
        }
        let e = ext(&p);
        match e.as_str() {
            "pdf" => self.export_drawing(&p, a.drawing.as_deref(), a.bodies.as_ref()),
            "dxf" | "svg" => match &a.sketch {
                Some(s) => {
                    let id = self.sketch_id(Some(s))?;
                    let sk = match self.state().sketches.get(&id) {
                        Some(solved) => solved.sketch.clone(),
                        None => match &self.feature(id)?.kind {
                            FeatureKind::Sketch(d) => d.sketch.clone(),
                            _ => unreachable!("checked by sketch_id"),
                        },
                    };
                    sketch2d::export_sketch(&sk, &p).map_err(CmdError::io)?;
                    Ok(json!({"path": p.display().to_string(), "format": e, "content": "sketch"}))
                }
                None => self.export_drawing(&p, a.drawing.as_deref(), a.bodies.as_ref()),
            },
            _ => match FileFormat::from_extension(&e) {
                Some(f) if f.is_3d() => {
                    let q = export_quality(&a)?;
                    self.export_solids(&p, f, a.bodies.as_ref(), &q)
                }
                _ => Err(CmdError::new(ErrorCode::Unsupported, format!("unknown export format \".{e}\""))
                    .with_hint("use .stl .obj .3mf .step .gltf .glb (3D), .dxf .svg (sketch/drawing) or .pdf (drawing)")),
            },
        }
    }

    fn export_solids(&self, p: &Path, f: FileFormat, bodies: Option<&Vec<crate::protocol::args::BodyRef>>, q: &ExportQuality) -> CmdResult<Value> {
        let ids = self.bodies_or_all(bodies)?;
        let names = self.body_names();
        let name = |id| names.iter().find(|(b, _)| *b == id).map(|(_, n)| n.clone()).unwrap_or_default();
        let t = std::time::Instant::now();
        // Mesh formats: rebuild at the export quality on the side (the
        // document and its undo history are untouched). STEP is exact.
        let rebuilt = if f.kind() == cad_io::FormatKind::Mesh {
            cad_model::export::regenerate_for_export(&self.session.doc, self.studio_id()?, q, None)
        } else {
            None
        };
        let st = rebuilt.as_ref().unwrap_or_else(|| self.state());
        let solids: Vec<(String, &cad_kernel::Solid)> = ids
            .iter()
            .map(|id| st.body(*id).map(|b| (name(*id), b.solid.as_ref())).ok_or_else(|| CmdError::not_found(format!("body {} missing after export regeneration", id.0))))
            .collect::<CmdResult<_>>()?;
        let mut extra = json!({});
        if f == FileFormat::Step && solids.iter().any(|(_, s)| cad_kernel::step_has_exact_faces(s)) {
            let refs: Vec<(&str, &cad_kernel::Solid)> = solids.iter().map(|(n, s)| (n.as_str(), *s)).collect();
            let (text, log) = cad_kernel::step_export_logged(&refs);
            std::fs::write(p, text).map_err(|e| CmdError::io(e.to_string()))?;
            let reports: Vec<cad_kernel::StepReport> = solids.iter().map(|(_, s)| cad_kernel::step_report(s)).collect();
            extra = json!({
                "exact_step": log.is_empty(),
                "exact_faces": reports.iter().map(|r| r.exact_faces).sum::<usize>(),
                "faces": reports.iter().map(|r| r.faces).sum::<usize>(),
                "faceted_fallback": log,
            });
        } else {
            let meshes: Vec<MeshBody> = solids.iter().map(|(n, s)| MeshBody::new(n.clone(), s.mesh.clone())).collect();
            cad_io::export_mesh_file(p, &meshes).map_err(|e| CmdError::io(format!("export failed: {e}")))?;
            if f.kind() == cad_io::FormatKind::Mesh {
                extra = json!({
                    "quality": q.summary(),
                    "triangles": solids.iter().map(|(_, s)| s.mesh.triangles.len()).sum::<usize>(),
                    "watertight": solids.iter().all(|(_, s)| cad_kernel::is_watertight(&s.mesh)),
                });
            } else {
                extra = json!({"exact_step": false});
            }
        }
        let bytes = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        let mut out = json!({"path": p.display().to_string(), "format": f.extensions()[0], "bodies": ids.iter().map(|b| b.0).collect::<Vec<_>>(), "bytes": bytes, "ms": t.elapsed().as_millis() as u64});
        if let (Some(o), Some(e)) = (out.as_object_mut(), extra.as_object()) {
            o.extend(e.clone());
        }
        Ok(out)
    }

    pub fn import(&mut self, a: Import) -> CmdResult<Value> {
        let p = self.engine.path(&a.path);
        if !p.exists() {
            return Err(CmdError::io(format!("file {} does not exist", p.display())));
        }
        let e = ext(&p);
        if e == "dxf" {
            let doc = cad_io::dxf::read_file(&p).map_err(|e| CmdError::io(format!("DXF import failed: {e}")))?;
            let sk = sketch2d::dxf_to_sketch(&doc);
            if sk.entities.is_empty() {
                return Err(CmdError::invalid("the DXF file contains no supported geometry"));
            }
            let plane = self.plane_ref(a.plane.as_ref().unwrap_or(&Value::String("Top".into())))?;
            let name = a.name.or_else(|| p.file_stem().map(|s| s.to_string_lossy().into_owned()));
            let id = self.add_checked(FeatureKind::Sketch(SketchFeature { plane, sketch: sk }), name, true)?;
            return self.sketch_json(id);
        }
        let bodies = cad_io::import_mesh_file(&p).map_err(|e| CmdError::io(format!("import failed: {e}")))?;
        if bodies.is_empty() {
            return Err(CmdError::invalid(format!("{}: no bodies found", file_name(&p))));
        }
        let kind = FeatureKind::Import(ImportFeature { source_name: file_name(&p), bodies: bodies.iter().map(|b| (b.name.clone(), b.world_mesh())).collect() });
        let id = self.add_checked(kind, a.name.or(Some(format!("Import {}", file_name(&p)))), false)?;
        self.feature_result(id)
    }
}
