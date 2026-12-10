//! Headless checks of the Standard part and Fit dialogs + library window.

use super::fields::set_choice;
use super::ui_tests::painted_text;
use cad_model::FeatureKind;

#[test]
fn standard_part_dialog_lists_and_converts() {
    let mut d = super::standard_part::dialog();
    super::standard_part::prefill_part(&mut d, &cad_model::feature::StandardPartFeature::default());
    super::standard_part::refresh(&mut d);
    let t = painted_text(&mut d);
    for want in ["Standard part", "Category", "Socket head cap screw (ISO 4762)", "M6", "16 mm", "Head Ø: 10 mm", "Placement", "Operation"] {
        assert!(t.contains(want), "lacks {want:?}:\n{t}");
    }
    assert!(!t.contains("Rings and balls"));
    // Switch to bearings: size list follows, length hidden, detail shown.
    set_choice(&mut d, "category", 4);
    super::standard_part::refresh(&mut d);
    let t = painted_text(&mut d);
    assert!(t.contains("608") && t.contains("Rings and balls") && !t.contains("Custom length"), "{t}");
    let refs = super::FieldRefs::new();
    let studio = cad_model::PartStudio::new(cad_model::ItemId(1), "s");
    let state = cad_model::RegenState::default();
    let ctx = super::ConvCtx { state: &state, studio: &studio, editing: None };
    let FeatureKind::StandardPart(f) = super::standard_part::to_kind(&d, &refs, &ctx).unwrap() else { panic!() };
    assert_eq!(f.part, cad_model::feature::PartKind::BallBearing);
    assert_eq!(f.size, "608");
}

#[test]
fn fit_dialog_hides_gap_for_iso() {
    let mut d = super::fit::dialog();
    super::fit::refresh(&mut d);
    let t = painted_text(&mut d);
    assert!(t.contains("Gap per side") && t.contains("Hole / slot faces"), "{t}");
    let iso = cad_parts::FitPreset::all().iter().position(|p| p.is_iso()).unwrap();
    set_choice(&mut d, "preset", iso);
    super::fit::refresh(&mut d);
    assert!(!painted_text(&mut d).contains("Gap per side"));
}

#[test]
fn library_window_renders() {
    let ctx = egui::Context::default();
    let mut lib = crate::parts_ui::PartsLibrary::default();
    lib.open = true;
    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 800.0))), ..Default::default() };
    let mut text = String::new();
    for _ in 0..2 {
        let mut out = ctx.run_ui(input.clone(), |ui| {
            lib.show(ui.ctx());
        });
        out.textures_delta.clear();
        text = format!("{:?}", out.shapes.len());
    }
    assert!(lib.open && text != "0");
    lib.select(cad_parts::PartKind::HexNut);
    assert_eq!(lib.spec.size, "M6");
}
