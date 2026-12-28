//! Mesh export dialog (quality preset / custom tolerances, estimated
//! triangle count and file size) and the background export job: the part
//! studio is regenerated at the export resolution on a worker thread from a
//! copy of the document (the open document and its undo history are not
//! touched), then the file is written. The UI stays responsive and the job
//! can be cancelled (checked between features). ADR-025.

use super::ModelBackend;
use crate::backend::UiCtx;
use crate::commands::{AppCommand, Notification};
use cad_io::{FileFormat, MeshBody};
use cad_model::export::MeshEstimate;
use cad_model::{BodyId, Document, ExportPreset, ExportQuality, ItemId};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Instant;

/// A body to export: id, display name, colour.
#[derive(Clone, Debug)]
pub struct ExportBody {
    pub id: BodyId,
    pub name: String,
    pub color: Option<[f32; 4]>,
}

/// The open export dialog.
pub struct PendingExport {
    pub path: PathBuf,
    pub format: FileFormat,
    /// None until initialised from the settings' default.
    pub quality: Option<ExportQuality>,
    pub bodies: Vec<ExportBody>,
    estimate: Option<(ExportQuality, MeshEstimate)>,
}

/// A running export.
pub struct ExportJob {
    rx: Receiver<Result<String, String>>,
    cancel: Arc<AtomicBool>,
    label: String,
    started: Instant,
}

#[derive(Default)]
pub struct ExportUi {
    pub pending: Option<PendingExport>,
    pub job: Option<ExportJob>,
}

impl ExportUi {
    /// Cancel any running export worker and close any pending export dialog
    /// (called when replacing the open document).
    pub fn reset(&mut self) {
        self.pending = None;
        if let Some(job) = self.job.take() {
            job.cancel.store(true, Ordering::Relaxed);
        }
    }
}

/// "12.3 MB" style size.
pub fn human_bytes(b: u64) -> String {
    let b = b as f64;
    if b >= 1e9 {
        format!("{:.2} GB", b / 1e9)
    } else if b >= 1e6 {
        format!("{:.1} MB", b / 1e6)
    } else if b >= 1e3 {
        format!("{:.0} kB", b / 1e3)
    } else {
        format!("{b:.0} B")
    }
}

/// Thousands separators: 1234567 → "1 234 567".
pub fn group(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// Quality preset combo + custom fields. Returns true if changed.
pub fn quality_editor(ui: &mut egui::Ui, q: &mut ExportQuality, id: &str) -> bool {
    let mut changed = false;
    egui::Grid::new(id).num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
        ui.label("Quality");
        egui::ComboBox::from_id_salt(id).selected_text(q.preset.label()).show_ui(ui, |ui| {
            for p in ExportPreset::ALL {
                let text = match p.tolerances() {
                    Some((c, a)) => format!("{} — {c} mm, {a}°", p.label()),
                    None => p.label().to_string(),
                };
                changed |= ui.selectable_value(&mut q.preset, p, text).changed();
            }
        });
        ui.end_row();
        if q.preset == ExportPreset::Custom {
            ui.label("Max deviation (chord)");
            changed |= ui
                .add(egui::DragValue::new(&mut q.chord_mm).speed(0.0005).range(cad_model::resolution::MIN_EXPORT_CHORD_MM..=1.0).max_decimals(4).suffix(" mm"))
                .changed();
            ui.end_row();
            ui.label("Max angle between facets");
            changed |= ui.add(egui::DragValue::new(&mut q.angle_deg).speed(0.1).range(0.5..=45.0).suffix(" °")).changed();
            ui.end_row();
        }
    });
    changed
}

impl ModelBackend {
    /// Open the export dialog for a mesh format.
    pub(crate) fn open_export_dialog(&mut self, path: PathBuf, format: FileFormat, bodies: Vec<ExportBody>) {
        self.export_ui.pending = Some(PendingExport { path, format, quality: None, bodies, estimate: None });
    }

    pub(crate) fn export_windows(&mut self, ctx: &egui::Context, u: &mut UiCtx) {
        self.export_dialog(ctx, u);
        self.export_poll(ctx, u);
    }

    fn export_dialog(&mut self, ctx: &egui::Context, u: &mut UiCtx) {
        let Some(pe) = &mut self.export_ui.pending else { return };
        let q = pe.quality.get_or_insert(u.settings.export.default_quality);
        let mut q2 = *q;
        let file = pe.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let state = self.session.result(self.studio);
        let solids: Vec<&cad_kernel::Solid> = state
            .map(|st| pe.bodies.iter().filter_map(|b| st.body(b.id)).map(|b| b.solid.as_ref()).collect())
            .unwrap_or_default();
        if pe.estimate.as_ref().is_none_or(|(eq, _)| *eq != q2) {
            pe.estimate = Some((q2, cad_model::export::estimate(&solids, &self.session.doc.resolution, &q2)));
        }
        let est = pe.estimate.map(|e| e.1).unwrap_or_default();
        let model_tris: usize = solids.iter().map(|s| s.mesh.triangles.len()).sum();
        let (mut go, mut cancel) = (false, false);
        egui::Window::new("Export mesh").collapsible(false).resizable(false).default_width(420.0).show(ctx, |ui| {
            ui.label(format!("{} — {} part(s) to {}", pe.format.name(), pe.bodies.len(), file));
            ui.add_space(6.0);
            quality_editor(ui, &mut q2, "export_quality");
            ui.add_space(6.0);
            let bytes = pe.format.estimate_mesh_bytes(est.triangles, est.vertices).unwrap_or(0);
            ui.label(format!("Estimated: ~{} triangles, ~{}", group(est.triangles), human_bytes(bytes)));
            ui.label(egui::RichText::new(format!("Model mesh: {} triangles ({})", group(model_tris), self.session.doc.resolution.preset.label())).weak());
            if q2.preset != ExportPreset::Model {
                ui.label(egui::RichText::new("The part studio is rebuilt at this quality in the background; your document is not changed.").weak());
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                go = ui.button("Export").clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });
        if let Some(q) = &mut pe.quality {
            *q = q2;
        }
        if cancel {
            self.export_ui.pending = None;
        } else if go {
            let pe = self.export_ui.pending.take().expect("checked");
            self.start_export_job(pe, ctx);
        }
    }

    fn start_export_job(&mut self, pe: PendingExport, ctx: &egui::Context) {
        let q = pe.quality.unwrap_or_default();
        let doc: Document = self.session.doc.clone();
        let studio: ItemId = self.studio;
        // "Same as model": the current solids (Arc clones, no regeneration).
        let current: Vec<(ExportBody, Arc<cad_kernel::Solid>)> = self
            .session
            .result(studio)
            .map(|st| pe.bodies.iter().filter_map(|b| st.body(b.id).map(|x| (b.clone(), x.solid.clone()))).collect())
            .unwrap_or_default();
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = channel();
        let (c2, ctx2, label) = (cancel.clone(), ctx.clone(), q.summary());
        std::thread::spawn(move || {
            let r = run_export(&doc, studio, &q, &pe, current, &c2);
            let _ = tx.send(r);
            ctx2.request_repaint();
        });
        self.export_ui.job = Some(ExportJob { rx, cancel, label, started: Instant::now() });
    }

    fn export_poll(&mut self, ctx: &egui::Context, u: &mut UiCtx) {
        let Some(job) = &self.export_ui.job else { return };
        match job.rx.try_recv() {
            Ok(r) => {
                let n = match r {
                    Ok(m) => Notification::success(m),
                    Err(e) => Notification::error(format!("Export failed: {e}")),
                };
                u.queue.push(AppCommand::Notify(n));
                self.export_ui.job = None;
                return;
            }
            Err(TryRecvError::Disconnected) => {
                u.queue.push(AppCommand::Notify(Notification::error("Export failed: worker stopped")));
                self.export_ui.job = None;
                return;
            }
            Err(TryRecvError::Empty) => {}
        }
        let mut stop = false;
        egui::Window::new("Exporting").collapsible(false).resizable(false).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(format!("Rebuilding at {} … {:.1} s", job.label, job.started.elapsed().as_secs_f64()));
            });
            stop = ui.button("Cancel").clicked();
        });
        if stop {
            job.cancel.store(true, Ordering::Relaxed);
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

/// Worker: regenerate at the export quality (unless "same as model"),
/// then write the mesh file. Returns the success message.
fn run_export(
    doc: &Document,
    studio: ItemId,
    q: &ExportQuality,
    pe: &PendingExport,
    current: Vec<(ExportBody, Arc<cad_kernel::Solid>)>,
    cancel: &AtomicBool,
) -> Result<String, String> {
    let t = Instant::now();
    let solids: Vec<(ExportBody, Arc<cad_kernel::Solid>)> = if q.to_kernel().is_none() {
        current
    } else {
        let st = cad_model::export::regenerate_for_export(doc, studio, q, Some(cancel)).ok_or("cancelled")?;
        pe.bodies.iter().filter_map(|b| st.body(b.id).map(|x| (b.clone(), x.solid.clone()))).collect()
    };
    if cancel.load(Ordering::Relaxed) {
        return Err("cancelled".into());
    }
    if solids.is_empty() {
        return Err("there are no parts to export".into());
    }
    let tris: usize = solids.iter().map(|(_, s)| s.mesh.triangles.len()).sum();
    let meshes: Vec<MeshBody> = solids
        .iter()
        .map(|(b, s)| {
            let mb = MeshBody::new(b.name.clone(), s.mesh.clone());
            match b.color {
                Some(c) => mb.with_color(c),
                None => mb,
            }
        })
        .collect();
    cad_io::export_mesh_file(&pe.path, &meshes).map_err(|e| e.to_string())?;
    let bytes = std::fs::metadata(&pe.path).map(|m| m.len()).unwrap_or(0);
    let file = pe.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(format!(
        "Exported {} part(s) to {file}: {} triangles, {} ({}, {:.1} s)",
        solids.len(),
        group(tris),
        human_bytes(bytes),
        q.summary(),
        t.elapsed().as_secs_f64()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatting() {
        assert_eq!(group(1234567), "1 234 567");
        assert_eq!(group(12), "12");
        assert_eq!(human_bytes(2_500_000), "2.5 MB");
    }

    #[test]
    fn worker_exports_at_quality() {
        let mut s = cad_model::Session::default();
        let st = s.doc.studios[0].id;
        let shape = cad_model::feature::PrimitiveShape::Sphere { radius: cad_model::Expr::new("25 mm") };
        let id = s
            .add_feature(st, cad_model::FeatureKind::Primitive(cad_model::feature::PrimitiveFeature { shape, plane: cad_model::PlaneRef::Top, op: Default::default() }), None)
            .unwrap();
        let dir = std::env::temp_dir().join(format!("cadforall_export_ui_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("s.stl");
        let bodies = vec![ExportBody { id: BodyId(id.0), name: "Sphere".into(), color: None }];
        let pe = PendingExport { path: path.clone(), format: FileFormat::Stl, quality: None, bodies, estimate: None };
        let cancel = AtomicBool::new(false);
        let model_tris = s.result(st).unwrap().bodies[0].solid.mesh.triangles.len();
        let msg = run_export(&s.doc, st, &ExportQuality::default(), &pe, Vec::new(), &cancel).unwrap();
        assert!(msg.contains("Print (fine)"), "{msg}");
        let bytes = std::fs::metadata(&path).unwrap().len();
        assert!(bytes > 84 + 50 * model_tris as u64, "export is finer than the model mesh");
        cancel.store(true, Ordering::Relaxed);
        assert!(run_export(&s.doc, st, &ExportQuality::default(), &pe, Vec::new(), &cancel).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
