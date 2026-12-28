//! Renders a [`FeatureDialog`] and reports user interaction as [`DialogCommand`]s.

use super::model::{FeatureDialog, Field, FieldKind};
use super::quantity::{parse_quantity_with, QuantityKind, Variables};
use crate::commands::DialogCommand;
use crate::icons::{self, Icon};
use crate::scene::pick_result::SelectKind;
use crate::scene::SceneRef;
use crate::settings::units::UnitSettings;
use crate::theme::Theme;
use crate::ui::widgets::buttons::icon_button;
use egui::{Response, RichText, Ui};
use std::collections::HashMap;

struct FieldViewCtx<'a> {
    units: &'a UnitSettings,
    vars: &'a Variables,
    labels: &'a HashMap<SceneRef, String>,
    theme: &'a Theme,
}

pub fn show(ui: &mut Ui, d: &mut FeatureDialog, units: &UnitSettings, theme: &Theme) -> Vec<DialogCommand> {
    let mut out = Vec::new();
    header(ui, d, theme, &mut out);
    ui.separator();
    let active = d.active_selection.clone();
    let vars = d.variables.clone();
    let labels = std::mem::take(&mut d.item_labels);
    let ctx = FieldViewCtx { units, vars: &vars, labels: &labels, theme };
    for f in d.fields.iter_mut().filter(|f| f.visible) {
        let is_active = active.as_deref() == Some(f.key.as_str());
        field(ui, f, is_active, &ctx, &mut out);
    }
    d.item_labels = labels;
    ui.separator();
    let mut preview = d.preview;
    if ui.checkbox(&mut preview, "Preview").changed() {
        d.preview = preview;
        out.push(DialogCommand::PreviewToggled(preview));
    }
    if let Some(e) = &d.error {
        ui.colored_label(theme.ui.error, e);
    }
    for c in &out {
        if let DialogCommand::ActivateSelection { key } = c {
            d.active_selection = Some(key.clone());
        }
    }
    out
}

fn header(ui: &mut Ui, d: &FeatureDialog, theme: &Theme, out: &mut Vec<DialogCommand>) {
    ui.horizontal(|ui| {
        icons::icon_ui(ui, d.icon, 24.0);
        ui.label(RichText::new(&d.title).heading());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icon_button(ui, Icon::Close, "Cancel (Esc)", theme).clicked() {
                out.push(DialogCommand::Cancel);
            }
            let ok = ui.add_enabled_ui(d.is_valid(), |ui| icon_button(ui, Icon::Check, "Accept", theme)).inner;
            if ok.clicked() {
                out.push(DialogCommand::Ok);
            }
        });
    });
}

fn emit_changed(out: &mut Vec<DialogCommand>, key: &str) {
    out.push(DialogCommand::FieldChanged { key: key.into() });
}

fn field(ui: &mut Ui, f: &mut Field, active: bool, ctx: &FieldViewCtx, out: &mut Vec<DialogCommand>) {
    let key = f.key.clone();
    let optional = f.optional;
    let resp = match &mut f.kind {
        FieldKind::Quantity { kind, expr, value, min } => {
            ui.label(&f.label);
            quantity_field(ui, &key, *kind, expr, value, *min, ctx, out)
        }
        FieldKind::Selection { filter, items, max } => {
            ui.label(&f.label);
            selection_field(ui, &key, optional, active, filter, items, *max, ctx, out)
        }
        FieldKind::Choice { options, selected } => {
            ui.label(&f.label);
            choice_field(ui, &key, options, selected, out)
        }
        FieldKind::Toggle(b) => {
            let r = ui.checkbox(b, &f.label);
            if r.changed() {
                emit_changed(out, &key);
            }
            r
        }
        FieldKind::Flip(b) => flip_field(ui, &key, &f.label, b, ctx.theme, out),
        FieldKind::Text(s) => {
            ui.label(&f.label);
            let r = ui.text_edit_singleline(s);
            if r.changed() {
                emit_changed(out, &key);
            }
            r
        }
        FieldKind::Info { text, heading } => info_field(ui, &f.label, text, *heading, ctx.theme),
    };
    if let Some(t) = &f.tooltip {
        resp.on_hover_text(t);
    }
    ui.add_space(4.0);
}

#[allow(clippy::too_many_arguments)]
fn quantity_field(
    ui: &mut Ui,
    key: &str,
    kind: QuantityKind,
    expr: &mut String,
    value: &mut Result<f64, String>,
    min: Option<f64>,
    ctx: &FieldViewCtx,
    out: &mut Vec<DialogCommand>,
) -> Response {
    let r = ui.add(egui::TextEdit::singleline(expr).desired_width(f32::INFINITY));
    if r.changed() {
        *value = parse_quantity_with(expr, kind, ctx.units, ctx.vars).and_then(|v| match min {
            Some(m) if v < m => Err(format!("Must be at least {m}")),
            _ => Ok(v),
        });
        emit_changed(out, key);
    }
    if let Err(e) = value {
        ui.colored_label(ctx.theme.ui.error, e.as_str());
    }
    r
}

#[allow(clippy::too_many_arguments)]
fn selection_field(
    ui: &mut Ui,
    key: &str,
    optional: bool,
    active: bool,
    filter: &[SelectKind],
    items: &mut Vec<SceneRef>,
    max: Option<usize>,
    ctx: &FieldViewCtx,
    out: &mut Vec<DialogCommand>,
) -> Response {
    let kinds: Vec<&str> = filter.iter().map(|k| k.label()).collect();
    let text = if items.is_empty() {
        format!("Click to select {}{}", kinds.join(" / "), if optional { " (optional)" } else { "" })
    } else {
        format!("{} selected{}", items.len(), max.map(|m| format!(" (max {m})")).unwrap_or_default())
    };
    let fill = if active { ctx.theme.ui.selection_bg } else { ctx.theme.ui.extreme_bg };
    let stroke = egui::Stroke::new(if active { 2.0 } else { 1.0 }, if active { ctx.theme.ui.accent } else { ctx.theme.ui.border });
    let r = egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(4.0)
        .inner_margin(6.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(text);
            let mut remove = None;
            for (i, it) in items.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(ctx.labels.get(it).cloned().unwrap_or_else(|| it.label()));
                    if ui.small_button("x").on_hover_text("Remove").clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                items.remove(i);
                emit_changed(out, key);
            }
        })
        .response
        .interact(egui::Sense::click());
    if r.clicked() {
        out.push(DialogCommand::ActivateSelection { key: key.into() });
    }
    r
}

fn choice_field(ui: &mut Ui, key: &str, options: &[String], selected: &mut usize, out: &mut Vec<DialogCommand>) -> Response {
    let before = *selected;
    let r = egui::ComboBox::from_id_salt(key)
        .width(ui.available_width() - 8.0)
        .selected_text(options.get(*selected).cloned().unwrap_or_default())
        .show_index(ui, selected, options.len(), |i| options[i].clone());
    if *selected != before {
        emit_changed(out, key);
    }
    r
}

fn flip_field(ui: &mut Ui, key: &str, label: &str, b: &mut bool, theme: &Theme, out: &mut Vec<DialogCommand>) -> Response {
    let r = ui
        .horizontal(|ui| {
            let r = icon_button(ui, Icon::Flip, "Flip direction", theme);
            ui.label(label);
            if *b {
                ui.label(RichText::new("(flipped)").color(theme.ui.accent));
            }
            r
        })
        .inner;
    if r.clicked() {
        *b = !*b;
        emit_changed(out, key);
    }
    r
}

fn info_field(ui: &mut Ui, label: &str, text: &str, heading: bool, theme: &Theme) -> Response {
    if heading {
        ui.add_space(2.0);
        let r = ui.label(RichText::new(label).strong().color(theme.ui.accent));
        ui.separator();
        r
    } else {
        if !label.is_empty() {
            ui.label(label);
        }
        ui.label(RichText::new(text).weak())
    }
}
