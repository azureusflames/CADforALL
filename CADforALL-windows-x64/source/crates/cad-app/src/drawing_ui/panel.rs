//! Properties pane: tool options, selection properties, sheet and title block.

use super::tools::views::ORIENTATIONS;
use super::tools::DrawTool;
use super::{DrawingEditor, DrawingEvent};
use cad_drawing::annotation::AnnotationKind;
use cad_drawing::title_block::format_scale;
use cad_drawing::{Drawing, Orientation, ProjectionAngle, SheetSize};
use egui::Ui;

const SIZES: [(SheetSize, &str); 10] = [
    (SheetSize::A4, "A4"),
    (SheetSize::A3, "A3"),
    (SheetSize::A2, "A2"),
    (SheetSize::A1, "A1"),
    (SheetSize::A0, "A0"),
    (SheetSize::AnsiA, "ANSI A"),
    (SheetSize::AnsiB, "ANSI B"),
    (SheetSize::AnsiC, "ANSI C"),
    (SheetSize::AnsiD, "ANSI D"),
    (SheetSize::AnsiE, "ANSI E"),
];

pub fn show(ed: &mut DrawingEditor, ui: &mut Ui, d: &mut Drawing) -> Vec<DrawingEvent> {
    let mut changed = false;
    tool_options(ed, ui);
    if let Some(&vid) = ed.sel.views.first() {
        changed |= view_props(ui, d, vid);
    } else if let Some(&aid) = ed.sel.annotations.first() {
        changed |= annotation_props(ui, d, aid);
        changed |= super::hole_callout_ui::apply_to(ui, d, aid, &ed.hole_callouts);
    }
    egui::CollapsingHeader::new("Sheet").default_open(ed.sel.is_empty()).show(ui, |ui| changed |= sheet(ui, d));
    egui::CollapsingHeader::new("Title block").default_open(false).show(ui, |ui| changed |= title_block(ui, d));
    egui::CollapsingHeader::new("Dimension style").default_open(false).show(ui, |ui| changed |= dim_style(ui, d));
    ed.panel_dirty |= changed;
    if ed.panel_dirty && !ui.input(|i| i.pointer.primary_down()) {
        ed.panel_dirty = false;
        vec![DrawingEvent::Changed]
    } else {
        Vec::new()
    }
}

fn tool_options(ed: &mut DrawingEditor, ui: &mut Ui) {
    ui.heading(ed.tool.label());
    ui.label(ed.tool.hint());
    match ed.tool {
        DrawTool::BaseView => {
            let f = &mut ed.form;
            egui::ComboBox::from_label("Orientation").selected_text(ORIENTATIONS[f.orientation].1).show_ui(ui, |ui| {
                for (i, (_, l)) in ORIENTATIONS.iter().enumerate() {
                    ui.selectable_value(&mut f.orientation, i, *l);
                }
            });
            ui.checkbox(&mut f.auto_scale, "Automatic scale");
            if !f.auto_scale {
                scale_combo(ui, "Scale", &mut f.scale);
            }
            ui.checkbox(&mut f.show_hidden, "Show hidden lines");
        }
        DrawTool::Note => {
            ui.label("Note text");
            ui.text_edit_multiline(&mut ed.note_text);
            if let Some(c) = super::hole_callout_ui::pick(ui, &ed.hole_callouts) {
                ed.note_text = c;
            }
        }
        _ => {}
    }
    ui.separator();
}

fn scale_combo(ui: &mut Ui, label: &str, s: &mut f64) -> bool {
    let mut changed = false;
    egui::ComboBox::from_label(label).selected_text(format_scale(*s)).show_ui(ui, |ui| {
        for v in super::placement::STANDARD_SCALES {
            changed |= ui.selectable_value(s, v, format_scale(v)).changed();
        }
    });
    changed
}

fn view_props(ui: &mut Ui, d: &mut Drawing, id: cad_drawing::ViewId) -> bool {
    let independent = d.view(id).is_ok_and(|v| matches!(v.kind, cad_drawing::ViewKind::Base { .. } | cad_drawing::ViewKind::Detail { .. }));
    let Ok(v) = d.view_mut(id) else { return false };
    let mut changed = false;
    ui.heading("View");
    ui.horizontal(|ui| {
        ui.label("Label");
        changed |= ui.text_edit_singleline(&mut v.label).changed();
    });
    if independent {
        if scale_combo(ui, "Scale", &mut v.scale) {
            changed = true;
            let (root_id, new) = (v.id, v.scale);
            // Projected / section / auxiliary descendants inherit the scale recursively.
            let mut queue = vec![root_id];
            while let Some(pid) = queue.pop() {
                for c in d.views.iter_mut() {
                    if matches!(
                        c.kind,
                        cad_drawing::ViewKind::Projected { parent, .. }
                            | cad_drawing::ViewKind::Section { parent, .. }
                            | cad_drawing::ViewKind::Auxiliary { parent, .. }
                            if parent == pid
                    ) {
                        c.scale = new;
                        queue.push(c.id);
                    }
                }
            }
            ui.separator();
            return changed;
        }
    } else {
        ui.label(format!("Scale {}", format_scale(v.scale)));
    }
    changed |= ui.checkbox(&mut v.show_hidden, "Show hidden lines").changed();
    changed |= ui.checkbox(&mut v.show_tangent, "Show tangent edges").changed();
    changed |= ui.checkbox(&mut v.show_label, "Show label").changed();
    ui.separator();
    changed
}

fn annotation_props(ui: &mut Ui, d: &mut Drawing, id: u64) -> bool {
    let style = d.dim_style;
    let Some(a) = d.annotations.iter_mut().find(|a| a.id == id) else { return false };
    let mut changed = false;
    ui.heading("Annotation");
    let current = a.text(&style).unwrap_or_default();
    if a.measured_value().is_some() {
        ui.label(format!("Measured: {current}"));
    }
    match &mut a.kind {
        AnnotationKind::Note { text, height, .. } => {
            changed |= ui.text_edit_multiline(text).changed();
            changed |= ui.add(egui::Slider::new(height, 0.0..=20.0).text("height (0 = default)")).changed();
        }
        AnnotationKind::Leader { text, .. } => changed |= ui.text_edit_singleline(text).changed(),
        AnnotationKind::Linear { text_override, .. }
        | AnnotationKind::Radius { text_override, .. }
        | AnnotationKind::Diameter { text_override, .. }
        | AnnotationKind::Angle { text_override, .. } => {
            let mut on = text_override.is_some();
            if ui.checkbox(&mut on, "Override text").changed() {
                *text_override = on.then(|| current.clone());
                changed = true;
            }
            if let Some(t) = text_override {
                changed |= ui.text_edit_singleline(t).changed();
            }
        }
        AnnotationKind::CenterMark { size, .. } => changed |= ui.add(egui::Slider::new(size, 0.5..=50.0).text("size (mm)")).changed(),
        _ => {}
    }
    ui.separator();
    changed
}

fn sheet(ui: &mut Ui, d: &mut Drawing) -> bool {
    let mut changed = false;
    let cur = SIZES.iter().find(|(s, _)| *s == d.sheet.size).map(|(_, l)| *l).unwrap_or("Custom");
    egui::ComboBox::from_label("Size").selected_text(cur).show_ui(ui, |ui| {
        for (s, l) in SIZES {
            changed |= ui.selectable_value(&mut d.sheet.size, s, l).changed();
        }
    });
    ui.horizontal(|ui| {
        changed |= ui.radio_value(&mut d.sheet.orientation, Orientation::Landscape, "Landscape").changed();
        changed |= ui.radio_value(&mut d.sheet.orientation, Orientation::Portrait, "Portrait").changed();
    });
    ui.horizontal(|ui| {
        ui.label("Projection");
        changed |= ui.radio_value(&mut d.projection, ProjectionAngle::Third, "Third angle").changed();
        changed |= ui.radio_value(&mut d.projection, ProjectionAngle::First, "First angle").changed();
    });
    changed
}

fn title_block(ui: &mut Ui, d: &mut Drawing) -> bool {
    let t = &mut d.title_block;
    let mut changed = false;
    egui::Grid::new("drw_title_block").num_columns(2).show(ui, |ui| {
        for (label, field) in [
            ("Title", &mut t.title),
            ("Part number", &mut t.part_number),
            ("Material", &mut t.material),
            ("Scale (blank = auto)", &mut t.scale),
            ("Date", &mut t.date),
            ("Drawn by", &mut t.drawn_by),
            ("Revision", &mut t.revision),
            ("Sheet", &mut t.sheet),
        ] {
            ui.label(label);
            changed |= ui.text_edit_singleline(field).changed();
            ui.end_row();
        }
    });
    changed
}

fn dim_style(ui: &mut Ui, d: &mut Drawing) -> bool {
    let s = &mut d.dim_style;
    let mut changed = false;
    changed |= ui.add(egui::Slider::new(&mut s.length_precision, 0..=6).text("length decimals")).changed();
    changed |= ui.add(egui::Slider::new(&mut s.angle_precision, 0..=4).text("angle decimals")).changed();
    changed |= ui.add(egui::Slider::new(&mut s.text_height, 1.5..=10.0).text("text height (mm)")).changed();
    changed |= ui.checkbox(&mut s.show_units, "Show units").changed();
    changed
}
