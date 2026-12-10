//! Settings window: category list on the left, page on the right. Changes apply
//! live; the file is written when the window closes (and on exit).

mod general;
pub use general::lock_text;
mod keys;
mod mouse;
mod theme_page;
mod ui_page;
mod viewport_page;
pub mod widgets;

use crate::input::Action;
use crate::settings::Settings;
use crate::theme::Theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Interface,
    Theme,
    Units,
    Viewport,
    Mouse,
    Keyboard,
    Performance,
}

impl Page {
    const ALL: [Page; 8] = [Page::General, Page::Interface, Page::Theme, Page::Units, Page::Viewport, Page::Mouse, Page::Keyboard, Page::Performance];
    fn label(self) -> &'static str {
        match self {
            Page::General => "General",
            Page::Interface => "Interface & fonts",
            Page::Theme => "Theme & colors",
            Page::Units => "Units",
            Page::Viewport => "Viewport",
            Page::Mouse => "Mouse",
            Page::Keyboard => "Keyboard shortcuts",
            Page::Performance => "Quality & performance",
        }
    }
}

/// What a page changed (so the app knows what to re-apply).
#[derive(Default)]
pub struct Changes {
    pub style: bool,
    pub any: bool,
    pub message: Option<(crate::commands::Level, String)>,
}

pub struct SettingsWindow {
    pub open: bool,
    page: Page,
    /// Action waiting for a key press to bind.
    capture: Option<Action>,
    key_filter: String,
    rename_buf: String,
}

impl Default for SettingsWindow {
    fn default() -> Self {
        Self { open: false, page: Page::General, capture: None, key_filter: String::new(), rename_buf: String::new() }
    }
}

impl SettingsWindow {
    pub fn open_page(&mut self, p: Page) {
        self.open = true;
        self.page = p;
    }

    /// True while waiting for a shortcut key (global shortcuts are suspended).
    pub fn capturing(&self) -> bool {
        self.open && self.capture.is_some()
    }

    /// Returns what changed this frame and whether the window was just closed.
    pub fn show(&mut self, ctx: &egui::Context, settings: &mut Settings, theme: &mut Theme) -> (Changes, bool) {
        let mut ch = Changes::default();
        if !self.open {
            return (ch, false);
        }
        let mut open = self.open;
        egui::Window::new("Settings")
            .open(&mut open)
            .default_size([760.0, 560.0])
            .min_size([560.0, 380.0])
            .collapsible(false)
            .show(ctx, |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(190.0);
                        for p in Page::ALL {
                            if ui.add_sized([180.0, 30.0], egui::Button::new(p.label()).selected(self.page == p)).clicked() {
                                self.page = p;
                                self.capture = None;
                            }
                        }
                        ui.add_space(12.0);
                        if ui.button("Reset all settings").on_hover_text("Restore every setting to its default").clicked() {
                            let themes = settings.themes.clone();
                            *settings = Settings { themes, ..Settings::default() };
                            ch.style = true;
                            ch.any = true;
                        }
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.page_ui(ui, settings, theme, &mut ch));
                    });
                });
            });
        let closed = self.open && !open;
        self.open = open;
        if closed {
            self.capture = None;
        }
        (ch, closed)
    }

    fn page_ui(&mut self, ui: &mut egui::Ui, s: &mut Settings, theme: &mut Theme, ch: &mut Changes) {
        ui.heading(self.page.label());
        ui.add_space(6.0);
        match self.page {
            Page::General => general::general(ui, s, ch),
            Page::Interface => ui_page::show(ui, s, ch),
            Page::Theme => theme_page::show(ui, s, theme, &mut self.rename_buf, ch),
            Page::Units => general::units(ui, s, ch),
            Page::Viewport => viewport_page::show(ui, s, ch),
            Page::Mouse => mouse::show(ui, s, ch),
            Page::Keyboard => keys::show(ui, s, &mut self.capture, &mut self.key_filter, ch),
            Page::Performance => general::performance(ui, s, ch),
        }
    }
}
