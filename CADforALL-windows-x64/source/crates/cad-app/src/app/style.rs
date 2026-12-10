//! Applies theme, fonts and UI scale to the egui context.

use super::state::AppState;
use crate::commands::{AppCommand, Notification};
use crate::settings::fonts::build_font_definitions;
use crate::theme::visuals::build_style;

pub fn apply(ctx: &egui::Context, s: &mut AppState) {
    let (fonts, err) = build_font_definitions(&s.settings.ui.fonts);
    ctx.set_fonts(fonts);
    if let Some(e) = err {
        s.push(AppCommand::Notify(Notification::warn(e)));
    }
    let style = build_style(&s.theme, &s.settings.ui.fonts);
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style);
    ctx.set_theme(if s.theme.dark { egui::Theme::Dark } else { egui::Theme::Light });
    ctx.set_zoom_factor(s.settings.ui.scale.clamp(0.5, 3.0));
    s.style_dirty = false;
}
