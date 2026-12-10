//! Underlay list in the properties pane: visibility, opacity, placement, lock.

use crate::sketch_mode::api::SketchEvent;
use crate::sketch_mode::editor::SketchEditor;
use cad_sketch::underlay::ImageUnderlay;
use egui::RichText;

enum Op {
    Set(ImageUnderlay),
    Delete(u64),
    Calibrate(u64),
}

impl SketchEditor {
    pub(in crate::sketch_mode) fn underlay_ui(&mut self, ui: &mut egui::Ui) -> Vec<SketchEvent> {
        let mut ev = vec![];
        if ui.button("🖼 Insert image underlay…").on_hover_text("PNG or JPEG reference picture on the sketch plane (stored in the document)").clicked() {
            ev.extend(self.insert_image_dialog());
        }
        let mut op = None;
        for u in &self.sketch.underlays {
            let mut v = u.clone();
            ui.collapsing(RichText::new(format!("Image: {} ({}×{} px)", u.name, u.width_px, u.height_px)), |ui| {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut v.visible, "Visible");
                    ui.checkbox(&mut v.locked, "Lock");
                });
                ui.checkbox(&mut v.show_outside_edit, "Show when not editing the sketch");
                ui.add(egui::Slider::new(&mut v.opacity, 0.05..=1.0).text("Opacity"));
                ui.add_enabled_ui(!u.locked, |ui| {
                    let mut c = v.center();
                    let mut w = v.size().x;
                    let mut deg = v.rotation.to_degrees();
                    ui.horizontal(|ui| {
                        ui.label("Centre");
                        ui.add(egui::DragValue::new(&mut c.x).speed(0.5).suffix(" mm"));
                        ui.add(egui::DragValue::new(&mut c.y).speed(0.5).suffix(" mm"));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Width");
                        ui.add(egui::DragValue::new(&mut w).speed(0.5).range(0.01..=1e6).suffix(" mm"));
                        ui.label("Rotation");
                        ui.add(egui::DragValue::new(&mut deg).speed(1.0).suffix("°"));
                    });
                    if (deg - v.rotation.to_degrees()).abs() > 1e-9 {
                        v.rotate_about_center(deg.to_radians() - v.rotation);
                    }
                    if (w - v.size().x).abs() > 1e-12 && w > 0.0 {
                        let cc = v.center();
                        v.scale *= w / v.size().x;
                        v.origin += cc - v.center();
                    }
                    let d = c - v.center();
                    v.origin += d;
                    ui.horizontal(|ui| {
                        if ui.button("Calibrate…").on_hover_text("Click two points of a known distance, then type it").clicked() {
                            op = Some(Op::Calibrate(u.id));
                        }
                        if ui.button("Delete").clicked() {
                            op = Some(Op::Delete(u.id));
                        }
                    });
                });
                ui.label(RichText::new(format!("{:.0} KiB embedded · reference only (not exported)", u.data.len() as f64 / 1024.0)).weak());
            });
            if op.is_none() && v != *u {
                op = Some(Op::Set(v));
            }
        }
        match op {
            Some(Op::Set(v)) => ev.extend(self.edit_sketch(|sk| match sk.underlays.iter_mut().find(|u| u.id == v.id) {
                Some(u) => {
                    *u = v;
                    true
                }
                None => false,
            })),
            Some(Op::Delete(id)) => ev.extend(self.edit_sketch(|sk| {
                let n = sk.underlays.len();
                sk.underlays.retain(|u| u.id != id);
                sk.underlays.len() != n
            })),
            Some(Op::Calibrate(id)) => ev.extend(self.start_calibration(id)),
            None => {}
        }
        ui.separator();
        ev
    }
}
