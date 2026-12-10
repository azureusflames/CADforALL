//! Standard parts library window (category tree → part → size → length,
//! thumbnail preview) and the printer calibration for fit presets.
//!
//! The window only chooses a [`PartSpec`]; the model backend inserts it
//! (part studio: opens the Standard part dialog prefilled for placement;
//! assembly: adds an instance with a mate connector).

pub mod calibration;
pub mod thumbnail;

use cad_parts::{Category, PartKind, PartSpec, ThreadDisplay};

const THUMB: [usize; 2] = [260, 190];

/// Where an insert goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LibraryTarget {
    #[default]
    PartStudio,
    Assembly,
}

pub struct PartsLibrary {
    pub open: bool,
    pub target: LibraryTarget,
    pub spec: PartSpec,
    /// Spec chosen with "Insert", waiting for the backend.
    pub pending: Option<PartSpec>,
    thumb: Option<(PartSpec, egui::TextureHandle)>,
    thumb_error: Option<String>,
}

impl Default for PartsLibrary {
    fn default() -> Self {
        PartsLibrary { open: false, target: LibraryTarget::PartStudio, spec: PartSpec::new(PartKind::default()), pending: None, thumb: None, thumb_error: None }
    }
}

impl PartsLibrary {
    /// Select a part kind with its default size / length.
    pub fn select(&mut self, k: PartKind) {
        let keep = (self.spec.thread, self.spec.detailed);
        self.spec = PartSpec::new(k);
        (self.spec.thread, self.spec.detailed) = keep;
    }

    /// Select a size (length reset to the size's default).
    pub fn select_size(&mut self, size: &str) {
        self.spec.size = size.to_string();
        self.spec.length = self.spec.kind.default_length(size).unwrap_or(0.0);
    }

    /// Show the window; returns true when "Insert" was clicked (the spec is
    /// then in `pending`).
    pub fn show(&mut self, ctx: &egui::Context) -> bool {
        if !self.open {
            return false;
        }
        let mut open = true;
        let mut insert = false;
        egui::Window::new("Standard parts")
            .open(&mut open)
            .default_size([720.0, 480.0])
            .collapsible(false)
            .show(ctx, |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(300.0);
                        egui::ScrollArea::vertical().id_salt("parts_tree").max_height(420.0).show(ui, |ui| self.tree(ui));
                    });
                    ui.separator();
                    ui.vertical(|ui| insert = self.details(ui));
                });
            });
        self.open = open && !insert;
        if insert {
            self.pending = Some(self.spec.clone());
        }
        insert
    }

    fn tree(&mut self, ui: &mut egui::Ui) {
        for c in Category::ALL {
            egui::CollapsingHeader::new(c.label()).default_open(c == self.spec.kind.category()).show(ui, |ui| {
                for k in c.parts() {
                    if ui.selectable_label(self.spec.kind == k, k.label()).clicked() {
                        self.select(k);
                    }
                }
            });
        }
    }

    fn details(&mut self, ui: &mut egui::Ui) -> bool {
        let k = self.spec.kind;
        ui.heading(k.label());
        egui::Grid::new("parts_lib_grid").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label("Size");
            let mut size = self.spec.size.clone();
            egui::ComboBox::from_id_salt("parts_size").selected_text(&size).show_ui(ui, |ui| {
                for s in k.sizes() {
                    ui.selectable_value(&mut size, s.to_string(), s);
                }
            });
            if size != self.spec.size {
                self.select_size(&size);
            }
            ui.end_row();
            if k.has_length() {
                ui.label("Length");
                let opts = k.lengths(&self.spec.size);
                let cur = opts.iter().find(|o| (o.mm - self.spec.length).abs() < 1e-6).map(|o| o.label.clone()).unwrap_or_else(|| format!("{:.2} mm (custom)", self.spec.length));
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("parts_len").selected_text(cur).show_ui(ui, |ui| {
                        for o in &opts {
                            ui.selectable_value(&mut self.spec.length, o.mm, &o.label);
                        }
                    });
                    ui.add(egui::DragValue::new(&mut self.spec.length).range(0.5..=1000.0).speed(0.5).suffix(" mm"));
                });
                ui.end_row();
            }
            if k.has_thread() {
                ui.label("Thread");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.spec.thread, ThreadDisplay::Cosmetic, "Cosmetic");
                    ui.radio_value(&mut self.spec.thread, ThreadDisplay::Modeled, "Modeled");
                });
                ui.end_row();
            }
            if k == PartKind::BallBearing {
                ui.label("Detail");
                ui.checkbox(&mut self.spec.detailed, "Rings and balls");
                ui.end_row();
            }
        });
        ui.add_space(4.0);
        ui.label(egui::RichText::new(self.spec.designation()).strong());
        if let Ok(lines) = cad_parts::part_info(&self.spec) {
            for l in lines {
                ui.label(format!("{}: {}", l.label, l.text));
            }
        }
        self.thumbnail(ui);
        ui.add_space(6.0);
        let label = match self.target {
            LibraryTarget::PartStudio => "Insert into part studio…",
            LibraryTarget::Assembly => "Insert into assembly",
        };
        ui.add_sized([220.0, 30.0], egui::Button::new(label)).clicked()
    }

    fn thumbnail(&mut self, ui: &mut egui::Ui) {
        let mut key = self.spec.clone();
        key.thread = ThreadDisplay::Cosmetic;
        if self.thumb.as_ref().map(|t| &t.0) != Some(&key) {
            match thumbnail::render_part(&key, THUMB[0], THUMB[1]) {
                Ok(px) => {
                    let img = egui::ColorImage::from_rgb(THUMB, &px);
                    let tex = ui.ctx().load_texture("standard_part_thumb", img, egui::TextureOptions::LINEAR);
                    self.thumb = Some((key, tex));
                    self.thumb_error = None;
                }
                Err(e) => {
                    self.thumb = None;
                    self.thumb_error = Some(e);
                }
            }
        }
        if let Some((_, tex)) = &self.thumb {
            ui.image((tex.id(), egui::vec2(THUMB[0] as f32, THUMB[1] as f32)));
        } else if let Some(e) = &self.thumb_error {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
    }
}
