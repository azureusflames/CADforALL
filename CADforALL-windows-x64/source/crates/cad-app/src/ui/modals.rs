//! Modal dialogs: about box and confirmation prompts.

use crate::commands::AppCommand;
use crate::theme::Theme;
use egui::{Context, Id, RichText};

pub struct Confirm {
    pub title: String,
    pub message: String,
    pub then: AppCommand,
}

#[derive(Default)]
pub struct Modals {
    pub about: bool,
    pub confirm: Option<Confirm>,
}

impl Modals {
    /// Returns a command to run when the user confirms.
    pub fn show(&mut self, ctx: &Context, theme: &Theme) -> Option<AppCommand> {
        if self.about {
            let r = egui::Modal::new(Id::unique("cad_about")).show(ctx, |ui| {
                ui.set_width(420.0);
                ui.heading("CADforALL");
                ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
                ui.add_space(6.0);
                ui.label("A free, fully local, parametric 3D CAD program written in Rust.");
                ui.label("No accounts, no network, no telemetry.");
                ui.label(RichText::new("Licensed MIT OR Apache-2.0").color(theme.ui.text_weak));
                ui.add_space(8.0);
                ui.button("Close").clicked()
            });
            if r.inner || r.should_close() {
                self.about = false;
            }
        }
        let mut run = None;
        if let Some(c) = &self.confirm {
            let mut decided: Option<bool> = None;
            let r = egui::Modal::new(Id::unique("cad_confirm")).show(ctx, |ui| {
                ui.set_width(380.0);
                ui.heading(&c.title);
                ui.add_space(4.0);
                ui.label(&c.message);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("OK").clicked() {
                        decided = Some(true);
                    }
                    if ui.button("Cancel").clicked() {
                        decided = Some(false);
                    }
                });
            });
            if r.should_close() {
                decided = Some(false);
            }
            if let Some(ok) = decided {
                if ok {
                    run = Some(c.then.clone());
                }
                self.confirm = None;
            }
        }
        run
    }

    pub fn is_open(&self) -> bool {
        self.about || self.confirm.is_some()
    }
}
