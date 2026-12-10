//! Everything the panes read/write (separate from the tile layout so both can be
//! borrowed at once).

use super::log::EventLog;
use crate::backend::Backend;
use crate::commands::{AppCommand, CommandQueue};
use crate::input::Action;
use crate::render::Viewport3d;
use crate::scene::{Highlights, SceneRef};
use crate::settings::Settings;
use crate::theme::Theme;
use crate::ui::modals::Modals;
use crate::ui::settings_window::SettingsWindow;
use crate::ui::toasts::Toasts;
use crate::ui::widgets::dialog::FeatureDialog;
use crate::ui::widgets::tree::TreeState;
use cad_core::DVec3;

pub struct AppState {
    pub settings: Settings,
    pub theme: Theme,
    pub backend: Box<dyn Backend>,
    pub viewport: Viewport3d,
    pub highlights: Highlights,
    pub dialog: Option<FeatureDialog>,
    pub tree_state: TreeState,
    pub queue: CommandQueue,
    pub toasts: Toasts,
    pub log: EventLog,
    pub modals: Modals,
    pub settings_window: SettingsWindow,
    pub cursor_world: Option<DVec3>,
    /// Style/fonts must be re-applied to the egui context.
    pub style_dirty: bool,
    pub settings_dirty: bool,
}

impl AppState {
    pub fn push(&mut self, c: AppCommand) {
        self.queue.push(c);
    }

    pub fn action(&mut self, a: Action) {
        self.queue.push(AppCommand::Action(a));
    }

    /// Selection shown in the viewport (global selection + active dialog selections).
    pub fn display_highlights(&self) -> Highlights {
        let mut h = self.highlights.clone();
        if let Some(d) = &self.dialog {
            for r in d.all_selected() {
                h.add(r);
            }
        }
        h
    }

    pub fn selection(&self) -> &[SceneRef] {
        &self.highlights.selected
    }

    /// Menu/tooltip text "Label (Shortcut)".
    pub fn action_text(&self, a: Action) -> String {
        match self.settings.keymap.shortcut_text(a) {
            Some(s) => format!("{} ({s})", a.label()),
            None => a.label().to_owned(),
        }
    }
}
