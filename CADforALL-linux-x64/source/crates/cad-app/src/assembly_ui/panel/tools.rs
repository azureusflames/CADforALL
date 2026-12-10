//! Panel content for the mate tool and the animate tool.

use super::super::state::Tool;
use super::super::tools::{animate as anim, mate::MATE_KINDS};
use super::super::types::AsmEvent;
use super::super::AssemblyEditor;
use cad_assembly::mate::ValueKind;
use cad_assembly::Assembly;
use egui::Ui;

pub fn mate(ed: &mut AssemblyEditor, ui: &mut Ui, asm: &Assembly, out: &mut Vec<AsmEvent>) {
    let Tool::Mate(t) = &mut ed.tool else { return };
    ui.heading("Mate");
    egui::ComboBox::from_label("Mate type").selected_text(super::super::tools::mate::kind_label(t.kind)).show_ui(ui, |ui| {
        for (k, l) in MATE_KINDS {
            ui.selectable_value(&mut t.kind, k, l);
        }
    });
    match &t.first {
        None => ui.label("Hover a face, edge or vertex and click to pick the first mate connector."),
        Some(p) => {
            let name = asm.instance(p.instance).map(|i| i.name.clone()).unwrap_or_default();
            ui.label(format!("First: {name} ({})", p.inferred.source.label()));
            ui.label("Now pick the second mate connector on another instance.")
        }
    };
    if let Some(h) = ed.hover.as_ref() {
        ui.label(format!("Under cursor: {}", h.inferred.source.label()));
    }
    let mut cancel = false;
    ui.horizontal(|ui| {
        if t.first.is_some() && ui.button("Repick first").clicked() {
            t.first = None;
        }
        cancel = ui.button("Cancel").clicked();
    });
    if cancel {
        ed.tool = Tool::None;
        ed.hover = None;
        out.push(AsmEvent::Status("Mate cancelled".into()));
    }
}

pub fn animate(ed: &mut AssemblyEditor, ui: &mut Ui, asm: &mut Assembly, out: &mut Vec<AsmEvent>) {
    let units = ed.units.clone();
    let Tool::Animate(t) = &mut ed.tool else { return };
    let Some(m) = asm.mate(t.mate).cloned() else {
        ed.tool = Tool::None;
        return;
    };
    ui.heading(format!("Animate: {}", m.name));
    let angle = m.kind.primary_value() == Some(ValueKind::Angle);
    let mut v = t.value;
    let fmt = |x: f64| if angle { units.fmt_angle(x) } else { units.fmt_length(x) };
    ui.label(format!("Value: {}", fmt(v)));
    let slider = egui::Slider::new(&mut v, t.min..=t.max).show_value(false);
    if ui.add(slider).changed() {
        anim::set_value(t, asm, v);
    }
    ui.horizontal(|ui| {
        ui.label(format!("{} … {}", fmt(t.min), fmt(t.max)));
    });
    ui.horizontal(|ui| {
        let label = if t.playing { "Pause" } else { "Play" };
        if ui.button(label).clicked() {
            t.playing = !t.playing;
        }
        ui.add(egui::Slider::new(&mut t.speed, 0.05..=1.0).text("speed"));
    });
    if t.playing {
        let dt = ui.input(|i| i.stable_dt).min(0.1) as f64;
        anim::step(t, asm, dt);
        ui.ctx().request_repaint();
    }
    ui.horizontal(|ui| {
        if ui.button("Keep this position").clicked() {
            ed.tool = Tool::None;
            ed.analysis.key = 0;
            out.push(AsmEvent::Changed);
        } else if ui.button("Close").clicked()
            && let Tool::Animate(t) = std::mem::replace(&mut ed.tool, Tool::None)
        {
            *asm = t.snapshot;
        }
    });
}
