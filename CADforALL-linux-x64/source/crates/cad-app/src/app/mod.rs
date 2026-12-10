//! Application shell: owns layout + state, runs one frame, dispatches commands.

mod window_debug;
mod actions;
mod dispatch;
mod files;
pub mod log;
pub mod state;
mod style;

use crate::backend::model::ModelBackend;
use crate::backend::{FrameCtx, UiCtx};
use crate::settings::general::StartupBehavior;
use crate::commands::{AppCommand, CommandQueue, Level, Notification};
use crate::render::gpu::ViewportRenderer;
use crate::render::Viewport3d;
use crate::scene::Highlights;
use crate::settings::Settings;
use crate::ui::{bottom_bar, layout::Layout, menu_bar, modals::Modals, panes::PaneBehavior, settings_window::SettingsWindow, toasts::Toasts, toolbar};
use state::AppState;

pub struct CadApp {
    layout: Layout,
    s: AppState,
    allow_close: bool,
    title: String,
}

/// Initial document: CLI path, `--demo-model`, or the startup setting.
fn startup_document(s: &mut AppState) {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let file = args.iter().find(|a| !a.starts_with("--")).map(std::path::PathBuf::from);
    let demo = args.iter().any(|a| a == "--demo-model");
    // `--action=<ActionId>` runs actions at startup (scripted screenshots / demos)
    // `--select-plane=<n>` (1 Top, 2 Front, 3 Right) preselects a datum plane
    for a in &args {
        if let Some(id) = a.strip_prefix("--select-plane=").and_then(|v| v.parse().ok()) {
            s.push(AppCommand::Selection(crate::commands::SelectionCommand::Set(vec![crate::scene::SceneRef::Plane(id)])));
        } else if let Some(act) = a.strip_prefix("--action=").and_then(crate::input::Action::from_id) {
            s.action(act);
        }
    }
    let open = |s: &mut AppState, p: std::path::PathBuf| s.push(AppCommand::File(crate::commands::FileCommand::Open(p)));
    if let Some(p) = file {
        open(s, p);
    } else if demo {
        s.backend = Box::new(ModelBackend::with_demo_model());
    } else {
        match s.settings.general.startup {
            StartupBehavior::DemoScene => s.backend = Box::new(ModelBackend::with_demo_model()),
            StartupBehavior::ReopenLast => {
                if let Some(p) = s.settings.general.recent_files.first().cloned().filter(|p| p.exists()) {
                    open(s, p);
                }
            }
            StartupBehavior::NewDocument => {}
        }
    }
}

impl CadApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let (settings, settings_err) = Settings::load();
        let gpu = cc.wgpu_render_state.as_ref();
        if let Some(rs) = gpu {
            ViewportRenderer::install(rs);
        }
        let theme = settings.themes.active_theme();
        let mut s = AppState {
            theme,
            backend: Box::new(ModelBackend::default()),
            viewport: Viewport3d::new(gpu.is_some()),
            highlights: Highlights::default(),
            dialog: None,
            tree_state: Default::default(),
            queue: CommandQueue::default(),
            toasts: Toasts::default(),
            log: Default::default(),
            modals: Modals::default(),
            settings_window: SettingsWindow::default(),
            cursor_world: None,
            style_dirty: true,
            settings_dirty: false,
            settings,
        };
        s.log.push(0.0, Level::Info, "CADforALL started");
        if let Some(e) = settings_err {
            s.push(AppCommand::Notify(Notification::warn(e)));
        }
        if gpu.is_none() {
            s.push(AppCommand::Notify(Notification::error("wgpu renderer unavailable: 3D view disabled")));
        }
        startup_document(&mut s);
        Self { layout: Layout::load(), s, allow_close: false, title: String::new() }
    }

    /// Run per-frame backend work (settings sync, autosave) and keep the window title current.
    fn backend_frame(&mut self, ctx: &egui::Context) {
        let s = &mut self.s;
        let mut f = FrameCtx { settings: &mut s.settings, settings_changed: false, queue: &mut s.queue, time: ctx.input(|i| i.time) };
        s.backend.frame(&mut f);
        if f.settings_changed {
            s.settings_dirty = true;
        }
        let v = s.backend.view();
        let title = format!("{}{} — CADforALL", v.document_name, if v.dirty { " *" } else { "" });
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    fn panels(&mut self, ui: &mut egui::Ui) {
        let s = &mut self.s;
        egui::Panel::top("cad_menu").show(ui, |ui| menu_bar::show(ui, s, &self.layout));
        if self.layout.show_toolbar {
            egui::Panel::top("cad_toolbar").show(ui, |ui| toolbar::show(ui, s));
        }
        let (tabs, status) = (self.layout.show_doc_tabs, self.layout.show_status_bar);
        if tabs || status {
            // Fixed height (not resizable/remembered) so it can't end up clipped after
            // the window is maximized or loses focus.
            egui::Panel::bottom("cad_bottom_bar")
                .resizable(false)
                .exact_size(bottom_bar::HEIGHT)
                .show(ui, |ui| bottom_bar::show(ui, s, tabs, status));
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(s.theme.ui.extreme_bg)).show(ui, |ui| {
            let mut behavior = PaneBehavior { state: s };
            self.layout.tree.ui(&mut behavior, ui);
        });
    }

    fn windows(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let s = &mut self.s;
        let (ch, closed) = s.settings_window.show(ctx, &mut s.settings, &mut s.theme);
        if ch.style {
            s.theme = s.settings.themes.active_theme();
            s.style_dirty = true;
        }
        s.settings_dirty |= ch.any;
        if let Some((lvl, msg)) = ch.message {
            s.push(AppCommand::Notify(Notification::new(lvl, msg)));
        }
        if closed {
            self.save_settings();
        }
        let s = &mut self.s;
        let selection = s.highlights.selected.clone();
        let mut u = UiCtx { theme: &s.theme, settings: &s.settings, selection: &selection, queue: &mut s.queue };
        s.backend.windows(ctx, &mut u);
        crate::render::section::window::show(ctx, s);
        if let Some(cmd) = s.modals.show(ctx, &s.theme) {
            s.push(cmd);
        }
        let bottom = if self.layout.show_status_bar || self.layout.show_doc_tabs { crate::ui::bottom_bar::HEIGHT + 4.0 } else { 0.0 };
        s.toasts.show(ctx, &s.theme, s.settings.general.toast_seconds, bottom);
        let _ = now;
    }

    fn keyboard(&mut self, ctx: &egui::Context) {
        if self.s.settings_window.capturing() || self.s.modals.is_open() || self.s.backend.wants_keyboard() {
            return;
        }
        let sketch = self.s.backend.view().sketch_mode;
        for a in self.s.settings.keymap.collect(ctx, sketch) {
            self.s.action(a);
        }
    }

    fn handle_close_request(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.viewport().close_requested()) || self.allow_close {
            return;
        }
        if self.s.settings.general.confirm_on_close && self.s.backend.view().dirty {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.s.push(AppCommand::Confirm {
                title: "Quit CADforALL?".into(),
                message: "The document has unsaved changes. Quit anyway?".into(),
                then: Box::new(AppCommand::ForceQuit),
            });
        }
    }

    pub fn save_settings(&mut self) {
        match self.s.settings.save() {
            Ok(()) => self.s.settings_dirty = false,
            Err(e) => self.s.push(AppCommand::Notify(Notification::error(format!("Could not save settings: {e}")))),
        }
    }
}

impl eframe::App for CadApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        crate::app::window_debug::log_changes(&ctx);
        if self.s.style_dirty {
            style::apply(&ctx, &mut self.s);
        }
        self.backend_frame(&ctx);
        self.keyboard(&ctx);
        self.handle_close_request(&ctx);
        self.panels(ui);
        self.windows(&ctx);
        self.dispatch_all(&ctx);
    }

    fn save(&mut self, _storage: &mut dyn eframe::Storage) {
        let _ = self.layout.save();
        if self.s.settings_dirty {
            self.save_settings();
        }
    }

    fn on_exit(&mut self) {
        let _ = self.layout.save();
        let _ = self.s.settings.save();
    }

    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        self.s.theme.ui.panel_bg.to_normalized_gamma_f32()
    }
}
