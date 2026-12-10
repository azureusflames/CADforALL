//! Feature toolbar (switches to the sketch toolbar in sketch mode).

use crate::app::state::AppState;
use crate::input::Action;
use crate::ui::widgets::buttons::{tool_button, tool_button_size};

const COMMON: [Action; 6] = [Action::Undo, Action::Redo, Action::ZoomFit, Action::Measure, Action::SectionView, Action::PrintCheck];

const MODELING: &[&[Action]] = &[
    &[Action::NewSketch],
    &[Action::Extrude, Action::Revolve, Action::Sweep, Action::Loft],
    &[Action::Fillet, Action::Chamfer, Action::Shell, Action::Hole, Action::Draft],
    &[Action::OffsetFace, Action::MoveFace, Action::ReplaceFace, Action::DeleteFace],
    &[Action::LinearPattern, Action::CircularPattern, Action::MirrorFeature],
    &[Action::BooleanFeature, Action::SplitPart, Action::TransformFeature, Action::Primitive],
    &[Action::Gear, Action::Thread, Action::StandardPart, Action::Fit],
    &[Action::PlaneFeature, Action::AxisFeature],
];

const SKETCH: &[&[Action]] = &[
    &[Action::FinishSketch],
    &[Action::SketchSelect, Action::SketchLine, Action::SketchRectangle, Action::SketchCenterRectangle, Action::SketchCircle, Action::SketchCircle3Point, Action::SketchArc, Action::SketchCenterPointArc, Action::SketchTangentArc, Action::SketchSpline, Action::SketchEllipse, Action::SketchPoint, Action::SketchSlot, Action::SketchPolygon, Action::SketchText, Action::SketchImage],
    &[Action::SketchConstruction, Action::SketchTrim, Action::SketchExtend, Action::SketchSplit, Action::SketchOffset, Action::SketchMirror, Action::SketchFillet, Action::SketchChamfer, Action::SketchLinearPattern, Action::SketchCircularPattern, Action::SketchUseEdges],
    &[Action::Dimension, Action::ConstrainCoincident, Action::ConstrainHorizontal, Action::ConstrainVertical, Action::ConstrainParallel, Action::ConstrainPerpendicular, Action::ConstrainTangent, Action::ConstrainEqual, Action::ConstrainMidpoint, Action::ConstrainConcentric, Action::ConstrainSymmetric, Action::ConstrainCollinear, Action::ConstrainNormal, Action::ConstrainPointOnCurve, Action::ConstrainFix],
];

/// One toolbar slot.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Item {
    Sep,
    Btn(Action, bool),
}

/// Approximate width of a separator incl. spacing.
const SEP_W: f32 = 10.0;
const GAP: f32 = 4.0;

pub fn show(ui: &mut egui::Ui, s: &mut AppState) {
    let v = s.backend.view();
    let kind = v.tabs.iter().find(|t| t.id == v.active_tab).map(|t| t.kind);
    let groups = match kind {
        Some(crate::commands::DocKind::Assembly) => crate::assembly_ui::ASSEMBLY_TOOLBAR,
        Some(crate::commands::DocKind::Drawing) => crate::drawing_ui::DRAWING_TOOLBAR,
        _ if v.sketch_mode => SKETCH,
        _ => MODELING,
    };
    let labels = s.settings.ui.toolbar_labels;
    let size = s.settings.ui.toolbar_icon_size.clamp(16.0, 48.0);
    let rows = s.settings.ui.toolbar_rows.clamp(1, 3) as usize;
    let mut items: Vec<Item> = COMMON.iter().map(|a| Item::Btn(*a, false)).collect();
    for g in groups {
        items.push(Item::Sep);
        items.extend(g.iter().map(|a| Item::Btn(*a, labels)));
    }
    let widths: Vec<f32> = items
        .iter()
        .map(|it| match it {
            Item::Sep => SEP_W,
            Item::Btn(a, l) => tool_button_size(ui, a.label(), *l, size).x + GAP,
        })
        .collect();
    // Wheel over the toolbar scrolls it sideways (it has no vertical extent to scroll).
    if ui.rect_contains_pointer(ui.max_rect()) {
        ui.input_mut(|i| {
            if i.smooth_scroll_delta.x == 0.0 {
                i.smooth_scroll_delta.x = i.smooth_scroll_delta.y;
            }
            i.smooth_scroll_delta.y = 0.0;
        });
    }
    let avail = ui.available_width() - 8.0;
    for (r, range) in wrap_rows(&widths, avail, rows).into_iter().enumerate() {
        let row = trim_separators(&items[range]);
        if row.is_empty() {
            continue;
        }
        let last = r + 1 == rows;
        let mut sa = egui::ScrollArea::horizontal().id_salt(("cad_toolbar_row", r)).auto_shrink([false, true]);
        if last {
            sa = sa.scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible);
        }
        // The scroll style must be set on the parent before the area is created:
        // a solid (non-floating) bar gets its own strip below the buttons instead
        // of covering their labels, with a gap above it.
        ui.scope(|ui| {
            let sc = &mut ui.spacing_mut().scroll;
            sc.floating = false;
            sc.bar_inner_margin = 6.0;
            sc.bar_outer_margin = 2.0;
            sc.bar_width = sc.bar_width.max(8.0);
            sa.show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = GAP;
                    for it in row {
                        match *it {
                            Item::Sep => {
                                ui.separator();
                            }
                            Item::Btn(a, l) => button(ui, s, a, l, size),
                        }
                    }
                });
            });
        });
    }
}

/// Wrap items onto rows only as needed to fit `avail`, using at most `rows` rows
/// (the setting is a maximum); the last allowed row takes everything left over
/// and scrolls if it still doesn't fit.
fn wrap_rows(widths: &[f32], avail: f32, rows: usize) -> Vec<std::ops::Range<usize>> {
    let rows = rows.max(1);
    let mut out = Vec::new();
    let mut start = 0;
    while start < widths.len() {
        if out.len() + 1 == rows {
            out.push(start..widths.len());
            break;
        }
        let mut end = start;
        let mut w = 0.0;
        while end < widths.len() && (end == start || w + widths[end] <= avail) {
            w += widths[end];
            end += 1;
        }
        out.push(start..end);
        start = end;
    }
    out
}

/// Drop separators at the start or end of a row.
fn trim_separators(row: &[Item]) -> &[Item] {
    let a = row.iter().position(|i| *i != Item::Sep).unwrap_or(row.len());
    let b = row.iter().rposition(|i| *i != Item::Sep).map_or(a, |p| p + 1);
    &row[a..b.max(a)]
}

fn button(ui: &mut egui::Ui, s: &mut AppState, a: Action, labels: bool, size: f32) {
    let tip = s.action_text(a);
    let enabled = match a {
        Action::Undo => s.backend.view().can_undo,
        Action::Redo => s.backend.view().can_redo,
        _ => true,
    };
    let theme = s.theme.clone();
    let on = a == Action::SectionView && s.viewport.section.enabled;
    let r = ui.add_enabled_ui(enabled, |ui| tool_button(ui, a.icon(), a.label(), &tip, on, labels, size, &theme)).inner;
    if r.clicked() {
        s.action(a);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_fills_rows_then_overflows_last() {
        let w = [10.0; 10];
        assert_eq!(wrap_rows(&w, 35.0, 1), vec![0..10]);
        assert_eq!(wrap_rows(&w, 35.0, 2), vec![0..3, 3..10]);
        assert_eq!(wrap_rows(&w, 35.0, 3), vec![0..3, 3..6, 6..10]);
    }

    #[test]
    fn wide_window_uses_one_row() {
        let w = [10.0; 10];
        assert_eq!(wrap_rows(&w, 1000.0, 2), vec![0..10]);
        assert_eq!(wrap_rows(&w, 1000.0, 3), vec![0..10]);
    }

    #[test]
    fn wrap_always_places_oversized_item() {
        assert_eq!(wrap_rows(&[50.0, 50.0], 10.0, 3), vec![0..1, 1..2]);
    }

    #[test]
    fn separators_trimmed_at_row_edges() {
        let b = Item::Btn(Action::Undo, false);
        assert_eq!(trim_separators(&[Item::Sep, b, Item::Sep]), &[b]);
        assert!(trim_separators(&[Item::Sep]).is_empty());
    }
}
