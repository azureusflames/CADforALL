//! Import (meshes / STEP → ImportFeature, DXF → sketch) and export
//! (bodies → STL/OBJ/3MF/glTF/GLB/STEP, sketch → DXF/SVG).

use super::dialogs::{self, Built};
use super::refmap::RefMap;
use super::ModelBackend;
use crate::backend::BackendCtx;
use crate::commands::Notification;
use crate::scene::SceneRef;
use cad_io::{FileFormat, MeshBody};
use cad_model::feature::ImportFeature;
use cad_model::regen::Body;
use cad_model::{BodyId, FeatureId, FeatureKind};
use std::path::Path;

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

impl ModelBackend {
    pub(crate) fn import(&mut self, p: &Path, ctx: &mut BackendCtx) {
        match FileFormat::detect_path(p) {
            Some(FileFormat::Dxf) => {
                let built = Built { dialog: dialogs::sketch::dxf_dialog(&file_name(p)), refs: Default::default() };
                self.start_dialog(built, None, None, ctx);
                if let Some(ds) = &mut self.dialog {
                    ds.dxf_path = Some(p.to_path_buf());
                }
            }
            Some(FileFormat::Svg) => ctx.notify(Notification::warn("SVG import is not supported")),
            _ => match cad_io::import_mesh_file(p) {
                Ok(bodies) if bodies.is_empty() => ctx.notify(Notification::warn(format!("{}: no bodies found", file_name(p)))),
                Ok(bodies) => {
                    let n = bodies.len();
                    let kind = FeatureKind::Import(ImportFeature { source_name: file_name(p), bodies: bodies.iter().map(|b| (b.name.clone(), b.world_mesh())).collect() });
                    self.session.add_feature(self.studio, kind, Some(format!("Import {}", file_name(p))));
                    ctx.notify(Notification::success(format!("Imported {n} bod{} from {}", if n == 1 { "y" } else { "ies" }, file_name(p))));
                    ctx.events.push(crate::backend::BackendEvent::ZoomFit);
                }
                Err(e) => ctx.notify(Notification::error(format!("Import failed: {e}"))),
            },
        }
    }

    /// Bodies to export: selected parts (or parts of selected faces/edges), else all visible.
    fn export_bodies(&self, sel: &[SceneRef]) -> Vec<Body> {
        let state = self.base_state();
        let map = RefMap::new(state, &self.cache);
        let mut ids: Vec<BodyId> = sel.iter().filter_map(|r| map.to_model(r)).filter_map(|s| RefMap::body_of(&s)).collect();
        ids.dedup();
        let studio = self.session.doc.studio(self.studio);
        let hidden = |b: &Body| studio.is_some_and(|s| s.body_props.iter().any(|p| p.body == b.id && p.hidden));
        state.bodies.iter().filter(|b| if ids.is_empty() { !hidden(b) } else { ids.contains(&b.id) }).cloned().collect()
    }

    pub(crate) fn export(&mut self, p: &Path, ctx: &mut BackendCtx) {
        let res = match FileFormat::detect_path(p) {
            Some(FileFormat::Dxf | FileFormat::Svg) => self.export_sketch(p, ctx.selection),
            Some(f) if f.kind() == cad_io::FormatKind::Mesh => {
                // Mesh formats: quality dialog, then a background job (export_ui).
                let bodies = self.export_bodies(ctx.selection);
                if bodies.is_empty() {
                    Err("there are no parts to export".to_string())
                } else {
                    let studio = self.session.doc.studio(self.studio);
                    let list = bodies
                        .iter()
                        .map(|b| super::export_ui::ExportBody {
                            id: b.id,
                            name: studio.map(|st| super::scene_build::body_name_pub(st, b)).unwrap_or_default(),
                            color: studio.and_then(|st| st.body_props.iter().find(|x| x.body == b.id).and_then(|x| x.color)),
                        })
                        .collect();
                    self.open_export_dialog(p.to_path_buf(), f, list);
                    return;
                }
            }
            Some(f) => self.export_solids(p, f, ctx.selection),
            None => Err("unknown file extension".into()),
        };
        match res {
            Ok(msg) => ctx.notify(Notification::success(msg)),
            Err(e) => ctx.notify(Notification::error(format!("Export failed: {e}"))),
        }
    }

    fn export_solids(&self, p: &Path, f: FileFormat, sel: &[SceneRef]) -> Result<String, String> {
        let bodies = self.export_bodies(sel);
        if bodies.is_empty() {
            return Err("there are no parts to export".into());
        }
        let studio = self.session.doc.studio(self.studio).ok_or("no part studio")?;
        let name = |b: &Body| super::scene_build::body_name_pub(studio, b);
        if f == FileFormat::Step && bodies.iter().any(|b| cad_kernel::step_has_exact_faces(&b.solid)) {
            let names: Vec<String> = bodies.iter().map(name).collect();
            let solids: Vec<(&str, &cad_kernel::Solid)> = names.iter().map(String::as_str).zip(bodies.iter().map(|b| b.solid.as_ref())).collect();
            let (text, log) = cad_kernel::step_export_logged(&solids);
            std::fs::write(p, text).map_err(|e| e.to_string())?;
            for l in &log {
                eprintln!("STEP export: faceted fallback: {l}");
            }
            let how = if log.is_empty() { "exact STEP".to_string() } else { format!("exact STEP, {} face(s) as facets", log.len()) };
            return Ok(format!("Exported {} part(s) to {} ({how})", bodies.len(), file_name(p)));
        }
        let meshes: Vec<MeshBody> = bodies
            .iter()
            .map(|b| {
                let mb = MeshBody::new(name(b), b.solid.mesh.clone());
                match studio.body_props.iter().find(|x| x.body == b.id).and_then(|x| x.color) {
                    Some(c) => mb.with_color(c),
                    None => mb,
                }
            })
            .collect();
        cad_io::export_mesh_file(p, &meshes).map_err(|e| e.to_string())?;
        Ok(format!("Exported {} part(s) to {}", bodies.len(), file_name(p)))
    }

    /// Sketch to export: the one being edited, else the sketch of a selected
    /// sketch entity / region, else the last sketch.
    fn export_sketch_id(&self, sel: &[SceneRef]) -> Option<FeatureId> {
        if let Some(s) = &self.sketch {
            return Some(s.feature());
        }
        let state = self.base_state();
        let picked = sel.iter().find_map(|r| match r {
            SceneRef::SketchEntity { sketch, .. } if state.sketches.contains_key(&FeatureId(*sketch)) => Some(FeatureId(*sketch)),
            SceneRef::Face { body, .. } => super::ids::region_sketch(*body),
            _ => None,
        });
        picked.or_else(|| state.sketches.keys().last().copied())
    }

    fn export_sketch(&self, p: &Path, sel: &[SceneRef]) -> Result<String, String> {
        let id = self.export_sketch_id(sel).ok_or("there is no sketch to export")?;
        let sk = match &self.sketch {
            Some(s) if s.feature() == id => s.editor.sketch().clone(),
            _ => self.base_state().sketches.get(&id).map(|s| s.sketch.clone()).ok_or("sketch not solved")?,
        };
        super::dxf::export_sketch(&sk, p)?;
        Ok(format!("Exported sketch to {}", file_name(p)))
    }
}
