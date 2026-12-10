//! Transient notifications in the bottom-right corner.

use crate::commands::{Level, Notification};
use crate::icons;
use crate::theme::Theme;
use egui::{Align2, Context, Id, RichText};

struct Toast {
    n: Notification,
    created: f64,
}

#[derive(Default)]
pub struct Toasts {
    items: Vec<Toast>,
}

impl Toasts {
    pub fn push(&mut self, n: Notification, now: f64) {
        self.items.push(Toast { n, created: now });
        if self.items.len() > 6 {
            self.items.remove(0);
        }
    }

    pub fn show(&mut self, ctx: &Context, theme: &Theme, seconds: f32, bottom_offset: f32) {
        let now = ctx.input(|i| i.time);
        // errors stay twice as long
        self.items.retain(|t| now - t.created < seconds as f64 * if t.n.level == Level::Error { 2.0 } else { 1.0 });
        if self.items.is_empty() {
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
        let mut close = None;
        egui::Area::new(Id::unique("cad_toasts"))
            .anchor(Align2::RIGHT_BOTTOM, egui::vec2(-12.0, -bottom_offset - 12.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                for (i, t) in self.items.iter().enumerate() {
                    let col = level_color(theme, t.n.level);
                    egui::Frame::popup(ui.style()).stroke(egui::Stroke::new(1.5, col)).show(ui, |ui| {
                        ui.set_max_width(380.0);
                        ui.horizontal(|ui| {
                            icons::paint(ui.painter(), egui::Rect::from_min_size(ui.cursor().min, egui::vec2(20.0, 20.0)), t.n.level.icon(), col, col);
                            ui.add_space(24.0);
                            ui.label(RichText::new(&t.n.text).color(theme.ui.text));
                            if ui.small_button("x").clicked() {
                                close = Some(i);
                            }
                        });
                    });
                    ui.add_space(4.0);
                }
            });
        if let Some(i) = close {
            self.items.remove(i);
        }
    }
}

pub fn level_color(theme: &Theme, l: Level) -> egui::Color32 {
    match l {
        Level::Info => theme.ui.info,
        Level::Success => theme.ui.success,
        Level::Warning => theme.ui.warning,
        Level::Error => theme.ui.error,
    }
}
