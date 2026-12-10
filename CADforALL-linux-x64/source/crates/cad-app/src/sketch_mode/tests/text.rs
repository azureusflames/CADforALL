//! Text tool, text properties panel, underlay panel and calibration (ADR-031).

use super::*;

fn ui_frame(ed: &mut SketchEditor) -> Vec<SketchEvent> {
    let ctx = egui::Context::default();
    let mut ev = vec![];
    let mut full = ctx.run_ui(egui::RawInput::default(), |ui| {
        ev = ed.ui_panel(ui);
    });
    full.textures_delta.clear(); // no GPU: font atlas uploads are discarded
    ev
}

#[test]
fn text_tool_places_text_and_selects_it() {
    let mut ed = editor(Sketch::new());
    tool(&mut ed, Action::SketchText);
    ui_frame(&mut ed); // options panel (text field, font picker) renders
    let ev = click(&mut ed, v(10.0, 5.0));
    assert!(ev.contains(&SketchEvent::Changed));
    let sk = ed.sketch();
    let t = sk.text_ids()[0];
    assert_eq!(sk.geometry(t).unwrap().as_text().unwrap().text, "Text");
    assert_eq!(ed.selection().0, &[t]);
    assert_eq!(ed.active_tool(), crate::sketch_mode::ToolKind::Select);
    // the overlay draws glyph contours, and the text can be picked inside its box
    let o = ed.overlay();
    assert!(o.entities.iter().filter(|e| e.id == t).count() >= 4);
    // properties panel renders for the selected text without changing it
    let before = ed.sketch().clone();
    ui_frame(&mut ed);
    assert_eq!(ed.sketch(), &before);
    // regions: every letter of "Text"
    assert_eq!(cad_sketch::text_regions(ed.sketch(), &cad_sketch::regions(ed.sketch()), None).len(), 4);
}

#[test]
fn underlay_panel_and_calibration() {
    let mut ed = editor(Sketch::new());
    let mut png = Vec::new();
    {
        let mut e = png::Encoder::new(&mut png, 10, 10);
        e.set_color(png::ColorType::Rgb);
        let mut w = e.write_header().unwrap();
        w.write_image_data(&[50u8; 300]).unwrap();
    }
    ed.insert_underlay_bytes("ref.png", png);
    ui_frame(&mut ed);
    let id = ed.sketch().underlays[0].id;
    ed.start_calibration(id);
    click(&mut ed, v(-50.0, 0.0));
    click(&mut ed, v(0.0, 0.0));
    // type the distance through the tool options, then confirm
    ed.set_calibration_distance("25 mm");
    ed.handle_action(Action::Confirm);
    let u = &ed.sketch().underlays[0];
    assert!((u.size().x - 50.0).abs() < 1e-9, "{}", u.size().x);
}
