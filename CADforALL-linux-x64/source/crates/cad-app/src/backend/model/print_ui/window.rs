//! The panel window.

use super::job::{Job, Poll, Results};
use super::{apply, overlay, PrintPanel};
use crate::backend::model::refmap::RefMap;
use crate::backend::model::ModelBackend;
use crate::backend::UiCtx;
use cad_core::DVec3;
use cad_inspect::print::report::OverlayKind;
use cad_kernel::Solid;
use cad_mesh::Mesh;
use cad_model::BodyId;
use egui::RichText;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

fn merged(bodies: &[(BodyId, Arc<Solid>)]) -> Mesh {
    let mut m = Mesh::default();
    for (_, s) in bodies {
        m.append(&s.mesh);
    }
    m
}

fn dir_label(d: DVec3) -> String {
    for (v, l) in [(DVec3::Z, "+Z"), (-DVec3::Z, "−Z"), (DVec3::X, "+X"), (-DVec3::X, "−X"), (DVec3::Y, "+Y"), (-DVec3::Y, "−Y")] {
        if d.dot(v) > 0.9999 {
            return l.into();
        }
    }
    format!("({:.3}, {:.3}, {:.3})", d.x, d.y, d.z)
}

impl ModelBackend {
    /// Bodies the panel works on: selected parts, else every visible part.
    fn print_bodies(&self, u: &UiCtx) -> Vec<(BodyId, String, Arc<Solid>)> {
        let map = RefMap::new(self.base_state(), &self.cache);
        let sel: Vec<BodyId> = u.selection.iter().filter_map(|r| map.to_model(r)).filter_map(|s| RefMap::body_of(&s)).collect();
        let studio = self.session.doc.studio(self.studio);
        self.base_state()
            .bodies
            .iter()
            .filter(|b| if sel.is_empty() { !studio.and_then(|s| s.body_props.iter().find(|p| p.body == b.id)).is_some_and(|p| p.hidden) } else { sel.contains(&b.id) })
            .map(|b| (b.id, b.name.clone(), b.solid.clone()))
            .collect()
    }

    /// Start / collect the background analysis and keep the overlay current.
    fn print_tick(&mut self, ctx: &egui::Context, u: &UiCtx) {
        let bodies = self.print_bodies(u);
        let generation = {
            let mut h = DefaultHasher::new();
            (self.session.generation, self.studio).hash(&mut h);
            for (id, _, _) in &bodies {
                id.hash(&mut h);
            }
            h.finish()
        };
        let p = &mut self.print;
        if let Some(j) = &p.job {
            match j.poll() {
                Poll::Ready(res) => {
                    p.next_key += 1;
                    p.results = Some(Results { generation: j.generation, settings: j.settings.clone(), bodies: res, key: p.next_key });
                    p.failed = None;
                    p.job = None;
                }
                Poll::Disconnected => {
                    p.failed = Some((j.generation, j.settings.clone()));
                    p.job = None;
                }
                Poll::Pending => {}
            }
        }
        let fresh = |g: u64, s: &cad_inspect::print::PrintSettings| g == generation && *s == self.print.settings;
        let have = self.print.results.as_ref().is_some_and(|r| fresh(r.generation, &r.settings));
        let running = self.print.job.as_ref().is_some_and(|j| fresh(j.generation, &j.settings));
        let failed = self.print.failed.as_ref().is_some_and(|(g, s)| fresh(*g, s));
        if !failed && self.print.failed.is_some() {
            self.print.failed = None;
        }
        if !have && !running && !failed && !self.editing_live() {
            self.print.job = Some(Job::spawn(generation, self.print.settings.clone(), bodies));
        }
        if self.print.job.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        let p = &mut self.print;
        match (&p.results, p.overlay_kind) {
            (Some(r), Some(k)) => {
                if p.overlay_inputs != Some((r.key, k)) {
                    p.next_key += 1;
                    p.overlay = Some(Arc::new(overlay::build(r, k, p.next_key)));
                    p.overlay_inputs = Some((r.key, k));
                }
            }
            _ => {
                p.overlay = None;
                p.overlay_inputs = None;
            }
        }
    }

    pub(crate) fn print_window(&mut self, ctx: &egui::Context, u: &mut UiCtx) {
        if !self.print.open {
            return;
        }
        self.print_tick(ctx, u);
        let mut open = true;
        let mut act = Act::None;
        let face_up = crate::render::section::window::plane_from_selection(&self.scene, u.selection).map(|p| -p.normal);
        let p = &mut self.print;
        let before = p.settings.clone();
        egui::Window::new("Analyze for printing").open(&mut open).default_width(380.0).vscroll(true).show(ctx, |ui| {
            settings_ui(ui, p, face_up);
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Overlay");
                ui.selectable_value(&mut p.overlay_kind, None, "None");
                ui.selectable_value(&mut p.overlay_kind, Some(OverlayKind::Overhang), "Overhangs");
                ui.selectable_value(&mut p.overlay_kind, Some(OverlayKind::Thickness), "Wall thickness");
            });
            ui.separator();
            summary_ui(ui, p);
            ui.separator();
            ui.strong("Orientation");
            ui.checkbox(&mut p.rotate_part, "Rotate the part when applying (adds Transform features)");
            if ui.button("Suggest orientation").clicked() {
                act = Act::Suggest;
            }
            for (i, c) in p.orientations.iter().take(3).enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!("{}. {}", i + 1, c.label));
                    if ui.small_button("Apply").clicked() {
                        act = Act::Orient(c.up);
                    }
                });
                ui.label(RichText::new(format!("   support {:.0} mm² · height {:.1} mm · bed contact {:.0} mm²{}", c.support_area, c.height, c.bed_area, if c.fits_bed { "" } else { " · too big" })).weak());
            }
            ui.separator();
            ui.strong("Split for bed");
            if ui.button("Plan split").clicked() {
                act = Act::Plan;
            }
            if let Some(plan) = &p.split {
                if plan.fits {
                    ui.label("The part fits the bed: no split needed.");
                } else {
                    ui.label(format!("{} pieces, {} cut(s):", plan.pieces, plan.planes.len()));
                    for c in &plan.planes {
                        ui.label(RichText::new(format!("   {} = {:.2} mm (cut area {:.0} mm²)", dir_label(c.normal), c.offset, c.section_area)).monospace());
                    }
                    ui.checkbox(&mut p.dowels, "Alignment dowels (holes + pins)");
                    if p.dowels {
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut p.dowel.diameter).range(1.0..=20.0).speed(0.1).prefix("Ø ").suffix(" mm"));
                            ui.add(egui::DragValue::new(&mut p.dowel.length).range(2.0..=100.0).speed(0.2).prefix("L ").suffix(" mm"));
                            ui.add(egui::DragValue::new(&mut p.dowel.clearance).range(0.0..=1.0).speed(0.01).prefix("gap ").suffix(" mm"));
                        });
                    }
                    if ui.button("Create split feature").clicked() {
                        act = Act::Split;
                    }
                }
            }
        });
        if p.settings != before {
            p.dirty = true;
        }
        if !open {
            p.open = false;
        }
        self.print_act(act, u);
    }

    fn print_act(&mut self, act: Act, u: &UiCtx) {
        let bodies: Vec<(BodyId, Arc<Solid>)> = self.print_bodies(u).into_iter().map(|b| (b.0, b.2)).collect();
        match act {
            Act::None => return,
            Act::Suggest => self.print.orientations = cad_inspect::print::orient::rank_orientations(&merged(&bodies), &self.print.settings),
            Act::Plan => {
                let s = &self.print.settings;
                self.print.split = Some(cad_inspect::print::bed::plan_split(&merged(&bodies), s.up(), s.bed, s.bed_margin));
            }
            Act::Orient(up) => {
                if self.print.rotate_part {
                    if self.editing_live() {
                        return;
                    }
                    if apply::orient_parts(&mut self.session, self.studio, &bodies, up) {
                        self.print.settings.build_dir = [0.0, 0.0, 1.0];
                    }
                } else {
                    self.print.settings.build_dir = up.to_array();
                }
                self.print.dirty = true;
                self.print.orientations.clear();
                self.print.split = None;
            }
            Act::Split => {
                if self.editing_live() {
                    return;
                }
                if let Some(plan) = self.print.split.take() {
                    let d = self.print.dowels.then(|| self.print.dowel.def());
                    apply::split_for_bed(&mut self.session, self.studio, bodies.iter().map(|b| b.0).collect(), &plan, d);
                }
            }
        }
        if self.sync.generation != Some(self.session.generation) {
            self.refresh();
        }
    }
}

enum Act {
    None,
    Suggest,
    Plan,
    Orient(DVec3),
    Split,
}

fn settings_ui(ui: &mut egui::Ui, p: &mut PrintPanel, face_up: Option<DVec3>) {
    let s = &mut p.settings;
    ui.horizontal(|ui| {
        ui.label("Build direction");
        let cur = DVec3::from_array(s.build_dir);
        egui::ComboBox::from_id_salt("print_build_dir").selected_text(dir_label(cur)).show_ui(ui, |ui| {
            for (v, l) in [(DVec3::Z, "+Z"), (-DVec3::Z, "−Z"), (DVec3::X, "+X"), (-DVec3::X, "−X"), (DVec3::Y, "+Y"), (-DVec3::Y, "−Y")] {
                if ui.selectable_label(cur.dot(v) > 0.9999, l).clicked() {
                    s.build_dir = v.to_array();
                }
            }
        });
        if ui.add_enabled(face_up.is_some(), egui::Button::new("Selected face down")).on_hover_text("Print with the selected planar face on the bed").clicked() {
            s.build_dir = face_up.expect("enabled").to_array();
        }
    });
    egui::Grid::new("print_settings").num_columns(2).show(ui, |ui| {
        ui.label("Overhang limit");
        ui.add(egui::Slider::new(&mut s.overhang_angle_deg, 10.0..=80.0).suffix("°"));
        ui.end_row();
        ui.label("Min wall");
        ui.add(egui::DragValue::new(&mut s.min_wall).range(0.1..=10.0).speed(0.05).suffix(" mm"));
        ui.end_row();
        ui.label("Min hole / pin Ø");
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut s.min_hole).range(0.1..=20.0).speed(0.05).suffix(" mm"));
            ui.add(egui::DragValue::new(&mut s.min_pin).range(0.1..=20.0).speed(0.05).suffix(" mm"));
        });
        ui.end_row();
        ui.label("Bed X × Y × Z");
        ui.horizontal(|ui| {
            for v in &mut s.bed {
                ui.add(egui::DragValue::new(v).range(10.0..=2000.0).speed(1.0));
            }
        });
        ui.end_row();
        ui.label("Filament");
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut s.density).range(0.5..=3.0).speed(0.01).suffix(" g/cm³"));
            ui.add(egui::DragValue::new(&mut s.filament_diameter).range(1.0..=3.0).speed(0.01).prefix("Ø ").suffix(" mm"));
        });
        ui.end_row();
    });
}

fn summary_ui(ui: &mut egui::Ui, p: &PrintPanel) {
    if p.failed.is_some() && p.job.is_none() {
        ui.label(RichText::new("Print analysis failed unexpectedly.").color(egui::Color32::from_rgb(220, 70, 70)));
    }
    let Some(r) = &p.results else {
        if p.failed.is_none() {
            ui.label("Analyzing…");
        }
        return;
    };
    if p.job.is_some() {
        ui.label(RichText::new("Updating…").weak());
    }
    if r.bodies.is_empty() {
        ui.label("No parts to analyze.");
    }
    for b in &r.bodies {
        let s = &b.report.summary;
        ui.strong(&b.name);
        egui::Grid::new(("print_summary", b.id.0)).num_columns(2).striped(true).show(ui, |ui| {
            let mut row = |k: &str, v: String| {
                ui.label(k);
                ui.label(RichText::new(v).monospace());
                ui.end_row();
            };
            row("Volume", format!("{:.1} cm³", s.volume / 1000.0));
            row("Filament (solid)", format!("{:.2} m · {:.1} g", s.filament_m, s.filament_g));
            row("Size", format!("{:.1} × {:.1} × {:.1} mm", s.size[0], s.size[1], s.size[2]));
            row("Fits bed", if s.fits_bed { "yes".into() } else { "NO".into() });
            row("Watertight", if s.watertight { "yes".into() } else { format!("no ({} open edges)", s.open_edges) });
            row("Manifold", if s.manifold { "yes".into() } else { "no".into() });
            row("Support footprint", format!("{:.0} mm²", b.report.overhang.support_area));
            row("Thinnest wall", b.report.thickness.min_thickness.map_or("–".into(), |t| format!("{t:.2} mm")));
        });
        let w = b.report.warnings(&r.settings);
        if w.is_empty() {
            ui.label(RichText::new("✔ Looks printable").color(egui::Color32::from_rgb(60, 170, 80)));
        }
        for line in w {
            ui.label(RichText::new(format!("⚠ {line}")).color(egui::Color32::from_rgb(230, 150, 40)));
        }
    }
}
