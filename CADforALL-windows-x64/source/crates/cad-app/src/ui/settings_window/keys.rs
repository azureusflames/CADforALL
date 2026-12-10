//! Keyboard shortcut editor: rebind, add, remove, reset, conflict warnings.

use super::Changes;
use crate::input::{Action, KeyChord};
use crate::settings::Settings;
use egui::RichText;

/// Grab the next key press (with modifiers) while capturing.
fn captured_chord(ui: &egui::Ui) -> Option<KeyChord> {
    ui.input(|i| {
        i.events.iter().find_map(|e| match e {
            egui::Event::Key { key, pressed: true, modifiers, .. } if KeyChord::is_bindable(*key) => Some(KeyChord::from_event(*key, *modifiers)),
            _ => None,
        })
    })
}

pub fn show(ui: &mut egui::Ui, s: &mut Settings, capture: &mut Option<Action>, filter: &mut String, ch: &mut Changes) {
    ui.horizontal(|ui| {
        ui.label("Filter");
        ui.text_edit_singleline(filter);
        if ui.button("Reset all to defaults").clicked() {
            s.keymap.reset_all();
            ch.any = true;
        }
    });
    let conflicts = s.keymap.conflicts();
    if !conflicts.is_empty() {
        egui::Frame::new().stroke(egui::Stroke::new(1.0, ui.visuals().warn_fg_color)).inner_margin(6.0).show(ui, |ui| {
            ui.label(RichText::new(format!("{} conflicting shortcut(s):", conflicts.len())).color(ui.visuals().warn_fg_color));
            for c in &conflicts {
                let names: Vec<&str> = c.actions.iter().map(|a| a.label()).collect();
                ui.label(format!("{}: {}", c.chord, names.join(", ")));
            }
        });
    }
    if let Some(a) = *capture {
        ui.label(RichText::new(format!("Press the new shortcut for '{}' (Escape cancels)…", a.label())).strong());
        if let Some(c) = captured_chord(ui) {
            if c.key != egui::Key::Escape || c.ctrl || c.shift || c.alt {
                let others = s.keymap.conflicts_with(a, c);
                s.keymap.add(a, c);
                ch.any = true;
                if !others.is_empty() {
                    let names: Vec<&str> = others.iter().map(|o| o.label()).collect();
                    ch.message = Some((crate::commands::Level::Warning, format!("{c} is also bound to {}", names.join(", "))));
                }
            }
            *capture = None;
        }
    }
    let f = filter.to_lowercase();
    for cat in Action::categories() {
        let actions: Vec<Action> = Action::ALL.iter().copied().filter(|a| a.category() == cat && (f.is_empty() || a.label().to_lowercase().contains(&f))).collect();
        if actions.is_empty() {
            continue;
        }
        egui::CollapsingHeader::new(cat).default_open(!f.is_empty()).show(ui, |ui| {
            egui::Grid::new(("keys", cat)).num_columns(3).striped(true).spacing([12.0, 6.0]).show(ui, |ui| {
                for a in actions {
                    row(ui, s, a, capture, ch);
                }
            });
        });
    }
}

fn row(ui: &mut egui::Ui, s: &mut Settings, a: Action, capture: &mut Option<Action>, ch: &mut Changes) {
    ui.label(a.label());
    ui.horizontal(|ui| {
        for c in s.keymap.chords(a).to_vec() {
            let conflict = !s.keymap.conflicts_with(a, c).is_empty();
            let text = RichText::new(c.to_string());
            let text = if conflict { text.color(ui.visuals().warn_fg_color) } else { text };
            if ui.button(text).on_hover_text("Click to remove").clicked() {
                s.keymap.remove(a, c);
                ch.any = true;
            }
        }
        let capturing = *capture == Some(a);
        if ui.add(egui::Button::new(if capturing { "press keys…" } else { "+ add" }).selected(capturing)).clicked() {
            *capture = if capturing { None } else { Some(a) };
        }
    });
    if ui.button("Reset").clicked() {
        s.keymap.reset(a);
        ch.any = true;
    }
    ui.end_row();
}
