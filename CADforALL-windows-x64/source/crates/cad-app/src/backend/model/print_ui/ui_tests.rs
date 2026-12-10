//! Headless check of the "Analyze for printing" window on the demo model:
//! the background analysis finishes, the summary is shown and the overlay
//! is produced (no window, no GPU).

use crate::backend::model::ModelBackend;
use crate::backend::UiCtx;
use crate::commands::CommandQueue;
use crate::settings::Settings;
use crate::theme::Theme;
use cad_inspect::print::report::OverlayKind;

fn text(shapes: &[egui::epaint::ClippedShape]) -> String {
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
    let mut out = String::new();
    shapes.iter().for_each(|s| collect(&s.shape, &mut out));
    out
}

#[test]
fn print_window_analyzes_the_demo_part() {
    let mut b = ModelBackend::with_demo_model();
    b.print.open = true;
    b.print.loaded = true;
    b.print.overlay_kind = Some(OverlayKind::Overhang);
    let ctx = egui::Context::default();
    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 2400.0))), ..Default::default() };
    let (theme, settings) = (Theme::default(), Settings::default());
    let mut queue = CommandQueue::default();
    let mut shown = String::new();
    for _ in 0..400 {
        let mut full = ctx.run_ui(input.clone(), |ui| {
            let mut u = UiCtx { theme: &theme, settings: &settings, selection: &[], queue: &mut queue };
            b.print_window(ui.ctx(), &mut u);
        });
        full.textures_delta.clear();
        shown = text(&full.shapes);
        if shown.contains("Watertight") && b.print.overlay().is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    for want in ["Analyze for printing", "Build direction", "Overhang limit", "Volume", "Filament (solid)", "Watertight"] {
        assert!(shown.contains(want), "missing {want:?}:\n{shown}");
    }
    let o = b.print.overlay().expect("overlay built");
    assert_eq!(o.title, "Overhangs");
    assert_eq!(o.legend.len(), 3);
}
