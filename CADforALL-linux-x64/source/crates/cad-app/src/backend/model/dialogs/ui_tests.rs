//! Headless GUI checks of the Gear / Thread dialogs: the dialogs are laid
//! out by the real `FeatureDialog` view inside an `egui::Context` with a
//! fixed screen size (no window, no GPU) and the painted text is inspected.

use crate::settings::units::UnitSettings;
use crate::theme::Theme;
use crate::ui::widgets::dialog::{view, FeatureDialog};

/// Lay the dialog out in a 360 × 2400 px side panel; return all painted text.
pub(super) fn painted_text(d: &mut FeatureDialog) -> String {
    let ctx = egui::Context::default();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(360.0, 2400.0))),
        ..Default::default()
    };
    let (units, theme) = (UnitSettings::default(), Theme::default());
    let mut out = String::new();
    // Two passes: egui sizes combo boxes etc. on the first frame.
    for _ in 0..2 {
        let mut full = ctx.run_ui(input.clone(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                view::show(ui, d, &units, &theme);
            });
        });
        full.textures_delta.clear(); // no GPU: font atlas uploads are discarded
        out.clear();
        for s in &full.shapes {
            collect(&s.shape, &mut out);
        }
    }
    out
}

fn collect(s: &egui::Shape, out: &mut String) {
    match s {
        egui::Shape::Text(t) => {
            out.push_str(t.galley.text());
            out.push('\n');
        }
        egui::Shape::Vec(v) => v.iter().for_each(|x| collect(x, out)),
        _ => {}
    }
}

fn gear(type_index: usize) -> String {
    let mut d = super::gear::dialog();
    super::fields::set_choice(&mut d, "type", type_index);
    super::gear::refresh(&mut d);
    painted_text(&mut d)
}

#[test]
fn gear_dialog_shows_only_relevant_fields_per_type() {
    let spur = gear(0);
    for want in ["Gear", "Type", "Spur", "Teeth", "Number of teeth", "Module", "Pressure angle", "Face width", "Pitch Ø 48.000 mm", "Bore", "Keyed", "DIN 6885 key 2 × 2", "Hub", "Placement", "Operation"] {
        assert!(spur.contains(want), "spur dialog lacks {want:?}:\n{spur}");
    }
    for absent in ["Helix angle", "Thread starts", "Ring outer diameter", "Rack base height", "Spiral angle", "Mating gear teeth"] {
        assert!(!spur.contains(absent), "spur dialog shows {absent:?}");
    }
    let helical = gear(1);
    assert!(helical.contains("Helix angle") && helical.contains("Hand"));
    let internal = gear(3);
    assert!(internal.contains("Ring outer diameter") && !internal.contains("Bore diameter"));
    let rack = gear(4);
    assert!(rack.contains("Rack base height") && !rack.contains("Pitch Ø"));
    let bevel = gear(5);
    assert!(bevel.contains("Spiral angle") && bevel.contains("Mating gear teeth") && bevel.contains("Cone angle"));
    let worm = gear(6);
    assert!(worm.contains("Thread starts") && worm.contains("Lead angle") && !worm.contains("Number of teeth"));
    let wheel = gear(7);
    assert!(wheel.contains("Centre distance to worm"));
}

#[test]
fn spline_and_relief_fields_toggle() {
    let mut d = super::gear::dialog();
    super::fields::set_choice(&mut d, "bore_shape", 2);
    super::fields::set_flag(&mut d, "tip_relief", true);
    super::gear::refresh(&mut d);
    let t = painted_text(&mut d);
    assert!(t.contains("Spline size") && t.contains("W15x0.8x17"), "{t}");
    assert!(!t.contains("Bore diameter") && !t.contains("Keyed"));
    assert!(t.contains("Relief at the tip") && t.contains("Relief shape"));
}

#[test]
fn thread_dialog_layout() {
    let mut d = super::thread::dialog();
    super::thread::refresh(&mut d);
    let t = painted_text(&mut d);
    for want in ["Thread", "Cylindrical face", "Standard", "ISO metric coarse", "Size", "Length", "Internal / external", "Representation", "Automatic run-out"] {
        assert!(t.contains(want), "thread dialog lacks {want:?}:\n{t}");
    }
    assert!(!t.contains("Flank angle") && !t.contains("Run-out length (0"));
    super::fields::set_choice(&mut d, "standard", 4);
    super::fields::set_choice(&mut d, "profile", 4);
    super::thread::refresh(&mut d);
    let t = painted_text(&mut d);
    assert!(t.contains("Pitch") && t.contains("Flank angle") && t.contains("Thread depth"));
}
