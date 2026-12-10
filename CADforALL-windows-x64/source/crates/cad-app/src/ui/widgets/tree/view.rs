//! Tree widget with selection, context menu, inline rename, drag-reorder and a
//! draggable rollback bar. All edits are emitted as [`TreeCommand`]s.

use super::model::TreeItem;
use crate::commands::{DropPlace, TreeCommand};
use crate::icons::{self, Icon};
use crate::theme::Theme;
use egui::{Align2, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use std::collections::HashSet;

const ROW_H: f32 = 26.0;
const INDENT: f32 = 16.0;

#[derive(Default, Debug)]
pub struct TreeState {
    pub selected: Vec<u64>,
    pub collapsed: HashSet<u64>,
    pub renaming: Option<(u64, String)>,
    /// True on the first frame of a rename so the text box takes focus once.
    pub rename_needs_focus: bool,
    rollback_drag: bool,
}

impl TreeState {
    pub fn start_rename(&mut self, items: &[TreeItem], id: u64) {
        if let Some(it) = TreeItem::find(items, id) {
            self.renaming = Some((id, it.label.clone()));
            self.rename_needs_focus = true;
        }
    }
}

struct Ctx<'a> {
    theme: &'a Theme,
    out: Vec<TreeCommand>,
}

/// Draw a list of items. `rollback = Some(n)` shows the rollback bar after `n` top-level items.
pub fn show_list(ui: &mut Ui, items: &[TreeItem], rollback: Option<usize>, state: &mut TreeState, theme: &Theme) -> Vec<TreeCommand> {
    let mut c = Ctx { theme, out: Vec::new() };
    let rb = rollback.unwrap_or(usize::MAX);
    let mut gaps: Vec<(usize, f32)> = Vec::new(); // (index, y of the gap before item index)
    let min_gap = items.iter().take_while(|i| !i.movable).count();
    for (idx, it) in items.iter().enumerate() {
        gaps.push((idx, ui.cursor().min.y));
        if idx == rb && !state.rollback_drag {
            rollback_bar(ui, state, &mut c);
        }
        row(ui, it, 0, idx >= rb, state, &mut c);
    }
    gaps.push((items.len(), ui.cursor().min.y));
    if rollback.is_some() && rb >= items.len() && !state.rollback_drag {
        rollback_bar(ui, state, &mut c);
    }
    if rollback.is_some() && state.rollback_drag {
        drag_rollback(ui, state, &gaps, min_gap, &mut c);
    }
    c.out
}

/// Remaining empty area: clicking it clears the tree selection.
pub fn fill_rest(ui: &mut Ui, state: &mut TreeState) {
    let rest = ui.allocate_response(Vec2::new(ui.available_width(), ui.available_height().max(20.0)), Sense::click());
    if rest.clicked() {
        state.selected.clear();
    }
}

fn rollback_bar(ui: &mut Ui, state: &mut TreeState, c: &mut Ctx) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 10.0), Sense::drag());
    let col = if resp.hovered() || resp.dragged() { c.theme.ui.accent } else { c.theme.ui.warning };
    ui.painter().line_segment([rect.left_center(), rect.right_center()], Stroke::new(3.0, col));
    ui.painter().rect_filled(Rect::from_center_size(rect.left_center() + egui::vec2(8.0, 0.0), Vec2::new(14.0, 8.0)), 2.0, col);
    let resp = resp.on_hover_cursor(egui::CursorIcon::ResizeVertical).on_hover_text("Rollback bar: drag to roll the history back");
    if resp.drag_started() {
        state.rollback_drag = true;
    }
}

fn drag_rollback(ui: &mut Ui, state: &mut TreeState, gaps: &[(usize, f32)], min_gap: usize, c: &mut Ctx) {
    let Some(p) = ui.ctx().pointer_latest_pos() else { return };
    let (idx, y) = gaps
        .iter()
        .filter(|(i, _)| *i >= min_gap)
        .min_by(|a, b| (a.1 - p.y).abs().partial_cmp(&(b.1 - p.y).abs()).unwrap())
        .copied()
        .unwrap_or((min_gap, p.y));
    let x0 = ui.min_rect().left();
    let x1 = x0 + ui.available_width();
    ui.painter().line_segment([Pos2::new(x0, y), Pos2::new(x1, y)], Stroke::new(3.0, c.theme.ui.accent));
    if !ui.input(|i| i.pointer.any_down()) {
        state.rollback_drag = false;
        c.out.push(TreeCommand::RollTo(idx));
    }
}

fn row(ui: &mut Ui, it: &TreeItem, depth: usize, rolled_back: bool, state: &mut TreeState, c: &mut Ctx) {
    let t = c.theme;
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, ROW_H), Sense::click_and_drag());
    let selected = state.selected.contains(&it.id);
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, 3.0, t.ui.selection_bg);
    } else if resp.hovered() {
        p.rect_filled(rect, 3.0, t.ui.button_hover.gamma_multiply(0.5));
    }
    let mut x = rect.min.x + 4.0 + depth as f32 * INDENT;
    if !it.children.is_empty() {
        let arrow = Rect::from_min_size(Pos2::new(x, rect.min.y + 5.0), Vec2::splat(16.0));
        let open = !state.collapsed.contains(&it.id);
        let pts = if open { [(0.2, 0.35), (0.5, 0.7), (0.8, 0.35)] } else { [(0.35, 0.2), (0.7, 0.5), (0.35, 0.8)] };
        let pts: Vec<Pos2> = pts.iter().map(|(a, b)| arrow.min + egui::vec2(a * 16.0, b * 16.0)).collect();
        p.add(egui::Shape::line(pts, Stroke::new(1.5, t.ui.text_weak)));
        if resp.clicked() && ui.input(|i| i.pointer.interact_pos()).is_some_and(|q| arrow.contains(q)) {
            if open { state.collapsed.insert(it.id); } else { state.collapsed.remove(&it.id); }
        }
    }
    x += 18.0;
    let text_col = if it.error.is_some() {
        t.ui.error
    } else if it.suppressed || rolled_back {
        t.ui.text_weak
    } else {
        t.ui.text
    };
    let icon = if it.suppressed { Icon::Suppressed } else { it.icon };
    icons::paint(p, Rect::from_min_size(Pos2::new(x, rect.min.y + 3.0), Vec2::splat(20.0)), icon, text_col, t.ui.accent);
    x += 26.0;
    label_or_rename(ui, it, rect, x, text_col, state, c);
    visibility_toggle(ui, it, rect, c);
    interactions(ui, it, &resp, rect, selected, state, c);
    if !state.collapsed.contains(&it.id) {
        for ch in &it.children {
            row(ui, ch, depth + 1, rolled_back, state, c);
        }
    }
}

fn label_or_rename(ui: &mut Ui, it: &TreeItem, rect: Rect, x: f32, col: egui::Color32, state: &mut TreeState, c: &mut Ctx) {
    if let Some((id, buf)) = &mut state.renaming
        && *id == it.id {
            let r = Rect::from_min_max(Pos2::new(x, rect.min.y + 1.0), Pos2::new(rect.max.x - 30.0, rect.max.y - 1.0));
            let resp = ui.put(r, egui::TextEdit::singleline(buf));
            // Grab focus only once when renaming starts; requesting it every frame
            // re-captured focus on the frame Enter was pressed, leaving the box locked.
            if state.rename_needs_focus {
                resp.request_focus();
                state.rename_needs_focus = false;
            } else if resp.lost_focus() || !resp.has_focus() {
                if !ui.input(|i| i.key_pressed(egui::Key::Escape)) && !buf.trim().is_empty() {
                    c.out.push(TreeCommand::Rename { id: it.id, name: buf.trim().to_owned() });
                }
                ui.memory_mut(|m| m.surrender_focus(resp.id));
                state.renaming = None;
            }
            return;
        }
    let p = ui.painter();
    p.text(Pos2::new(x, rect.center().y), Align2::LEFT_CENTER, &it.label, FontId::proportional(15.0), col);
    if it.suppressed {
        let w = ui.fonts_mut(|f| f.layout_no_wrap(it.label.clone(), FontId::proportional(15.0), col).size().x);
        p.line_segment([Pos2::new(x, rect.center().y), Pos2::new(x + w, rect.center().y)], Stroke::new(1.0, col));
    }
    if it.error.is_some() || it.warning.is_some() {
        let icon = if it.error.is_some() { Icon::Error } else { Icon::Warning };
        let colr = if it.error.is_some() { c.theme.ui.error } else { c.theme.ui.warning };
        icons::paint(p, Rect::from_min_size(Pos2::new(rect.max.x - 52.0, rect.min.y + 4.0), Vec2::splat(18.0)), icon, colr, colr);
    }
}

fn visibility_toggle(ui: &mut Ui, it: &TreeItem, rect: Rect, c: &mut Ctx) {
    let Some(v) = it.visible else { return };
    let r = Rect::from_min_size(Pos2::new(rect.max.x - 26.0, rect.min.y + 3.0), Vec2::splat(20.0));
    let resp = ui.interact(r, ui.scope_id().with(("vis", it.id)), Sense::click());
    let col = if resp.hovered() { c.theme.ui.accent } else { c.theme.ui.text_weak };
    icons::paint(ui.painter(), r, if v { Icon::Eye } else { Icon::EyeOff }, col, col);
    if resp.on_hover_text(if v { "Hide" } else { "Show" }).clicked() {
        c.out.push(TreeCommand::ToggleVisibility(it.id));
    }
}

fn interactions(ui: &mut Ui, it: &TreeItem, resp: &egui::Response, rect: Rect, selected: bool, state: &mut TreeState, c: &mut Ctx) {
    let mut resp = resp.clone();
    if let Some(e) = it.error.as_ref().or(it.warning.as_ref()) {
        resp = resp.on_hover_text(e);
    }
    if resp.clicked() {
        let additive = ui.input(|i| i.modifiers.command || i.modifiers.shift);
        if !additive {
            state.selected.clear();
        }
        if !(additive && selected) {
            state.selected.push(it.id);
        } else {
            state.selected.retain(|x| *x != it.id);
        }
        c.out.push(TreeCommand::Select { id: it.id, additive });
    }
    if resp.double_clicked() {
        c.out.push(TreeCommand::Edit(it.id));
    }
    if resp.hovered() {
        c.out.push(TreeCommand::Hover(Some(it.id)));
    }
    if it.movable {
        resp.dnd_set_drag_payload(it.id);
    }
    if let Some(dragged) = resp.dnd_hover_payload::<u64>()
        && *dragged != it.id {
            let below = ui.ctx().pointer_latest_pos().is_some_and(|p| p.y > rect.center().y);
            let y = if below { rect.max.y } else { rect.min.y };
            ui.painter().line_segment([Pos2::new(rect.min.x, y), Pos2::new(rect.max.x, y)], Stroke::new(2.0, c.theme.ui.accent));
        }
    if let Some(dragged) = resp.dnd_release_payload::<u64>()
        && *dragged != it.id && it.movable {
            let below = ui.ctx().pointer_latest_pos().is_some_and(|p| p.y > rect.center().y);
            let place = if below { DropPlace::After } else { DropPlace::Before };
            c.out.push(TreeCommand::Reorder { id: *dragged, target: it.id, place });
        }
    resp.context_menu(|ui| context_menu(ui, it, state, c));
}

fn context_menu(ui: &mut Ui, it: &TreeItem, state: &mut TreeState, c: &mut Ctx) {
    if ui.button("Edit…").clicked() {
        c.out.push(TreeCommand::Edit(it.id));
    }
    if ui.button("Rename").clicked() {
        state.renaming = Some((it.id, it.label.clone()));
        state.rename_needs_focus = true;
    }
    if it.movable {
        let label = if it.suppressed { "Unsuppress" } else { "Suppress" };
        if ui.button(label).clicked() {
            c.out.push(TreeCommand::Suppress { id: it.id, suppressed: !it.suppressed });
        }
    }
    if let Some(v) = it.visible
        && ui.button(if v { "Hide" } else { "Show" }).clicked() {
            c.out.push(TreeCommand::ToggleVisibility(it.id));
        }
    if it.movable {
        if ui.button("Roll to here").clicked() {
            c.out.push(TreeCommand::RollToItem(it.id));
        }
        ui.separator();
        if ui.button("Delete").clicked() {
            c.out.push(TreeCommand::Delete(it.id));
        }
    }
}
