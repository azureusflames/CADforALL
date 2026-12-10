//! Tool strip above the sheet canvas.

use super::{DrawingEditor, DrawingEvent, DRAWING_TOOLBAR};
use crate::icons;
use crate::input::Action;
use cad_drawing::Drawing;

fn is_active(ed: &DrawingEditor, a: Action) -> bool {
    use super::tools::{DimKind, DrawTool};
    match (&ed.tool, a) {
        (DrawTool::BaseView, Action::DrwBaseView)
        | (DrawTool::Projected { .. }, Action::DrwProjectedView)
        | (DrawTool::Section { .. }, Action::DrwSectionView)
        | (DrawTool::Detail { .. }, Action::DrwDetailView)
        | (DrawTool::Note, Action::DrwNote)
        | (DrawTool::CenterMark, Action::DrwCenterMark)
        | (DrawTool::Centerline { .. }, Action::DrwCenterline) => true,
        (DrawTool::Dim { kind, .. }, _) => matches!(
            (kind, a),
            (DimKind::Horizontal, Action::DrwDimHorizontal)
                | (DimKind::Vertical, Action::DrwDimVertical)
                | (DimKind::Aligned, Action::DrwDimLinear)
                | (DimKind::Radius, Action::DrwDimRadius)
                | (DimKind::Diameter, Action::DrwDimDiameter)
                | (DimKind::Angle, Action::DrwDimAngle)
        ),
        _ => false,
    }
}

pub fn show(ed: &mut DrawingEditor, ui: &mut egui::Ui, d: &mut Drawing, out: &mut Vec<DrawingEvent>) {
    ui.horizontal_wrapped(|ui| {
        let sel = ui.selectable_label(ed.tool == super::tools::DrawTool::Select, "Select");
        if sel.clicked() {
            ed.tool = super::tools::DrawTool::Select;
        }
        for group in DRAWING_TOOLBAR {
            ui.separator();
            for a in *group {
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::click());
                let v = ui.visuals();
                let bg = if is_active(ed, *a) { v.selection.bg_fill } else if resp.hovered() { v.widgets.hovered.bg_fill } else { egui::Color32::TRANSPARENT };
                ui.painter().rect_filled(rect, 4.0, bg);
                icons::paint(ui.painter(), rect.shrink(3.0), a.icon(), v.text_color(), v.selection.stroke.color);
                if resp.on_hover_text(a.label()).clicked() {
                    ed.handle_action(*a, d, out);
                }
            }
        }
        ui.separator();
        if ui.button("Fit").on_hover_text("Zoom to fit the sheet").clicked() {
            ed.fit_pending = true;
        }
    });
}
