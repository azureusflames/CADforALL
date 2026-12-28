//! Central command dispatcher: GUI-level commands are handled here, model-level
//! commands are forwarded to the backend and its events applied.

use super::CadApp;
use crate::backend::{BackendCtx, BackendEvent};
use crate::commands::{AppCommand, CameraCommand, DialogCommand, Notification, SelectionCommand, TreeCommand};
use crate::ui::modals::Confirm;

impl CadApp {
    pub(super) fn dispatch_all(&mut self, ctx: &egui::Context) {
        // commands may enqueue further commands; bound the loop defensively
        for _ in 0..8 {
            let cmds = self.s.queue.take();
            if cmds.is_empty() {
                break;
            }
            for c in cmds {
                self.dispatch(ctx, c);
            }
        }
    }

    fn dispatch(&mut self, ctx: &egui::Context, cmd: AppCommand) {
        let now = ctx.input(|i| i.time);
        match cmd {
            AppCommand::Action(a) => {
                if !self.app_action(ctx, a) {
                    self.forward(ctx, &AppCommand::Action(a));
                }
            }
            AppCommand::Notify(n) => {
                self.s.log.push(now, n.level, n.text.clone());
                if n.toast {
                    self.s.toasts.push(n, now);
                }
            }
            AppCommand::Confirm { title, message, then } => self.s.modals.confirm = Some(Confirm { title, message, then: *then }),
            AppCommand::ForceQuit => {
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            AppCommand::Selection(sc) => self.selection(sc),
            AppCommand::File(crate::commands::FileCommand::Pick(p)) => super::actions::pick(&mut self.s, p),
            AppCommand::Camera(cc) => self.camera(cc, now),
            AppCommand::Tree(TreeCommand::Select { .. } | TreeCommand::Hover(_)) => {}
            AppCommand::Dialog(DialogCommand::ActivateSelection { ref key }) => {
                if let Some(d) = &mut self.s.dialog {
                    d.active_selection = Some(key.clone());
                }
            }
            other => {
                if matches!(other, AppCommand::Document(crate::commands::DocCommand::Activate(_) | crate::commands::DocCommand::New(_))) {
                    self.s.tree_state.selected.clear();
                }
                self.forward(ctx, &other);
            }
        }
    }

    fn selection(&mut self, sc: SelectionCommand) {
        let h = &mut self.s.highlights;
        match sc {
            SelectionCommand::Hover(r) => h.hovered = r,
            SelectionCommand::Clear => h.selected.clear(),
            SelectionCommand::Set(v) => h.selected = v,
            SelectionCommand::Click { pick, additive } => {
                let Some(p) = pick else {
                    if !additive {
                        h.selected.clear();
                    }
                    return;
                };
                // an open dialog with an active selection field takes the click
                if let Some(d) = &mut self.s.dialog
                    && d.offer_pick(p.target) {
                        let key = d.active_selection.clone().unwrap_or_default();
                        self.s.push(AppCommand::Dialog(DialogCommand::FieldChanged { key }));
                        return;
                    }
                if additive {
                    h.toggle(p.target);
                } else {
                    h.selected = vec![p.target];
                }
            }
        }
    }

    fn camera(&mut self, cc: CameraCommand, now: f64) {
        let ms = self.s.settings.mouse.view_animation_ms;
        let view = self.s.backend.view();
        match cc {
            CameraCommand::SetView(v) => self.s.viewport.set_view(v, view.scene, now, ms),
            CameraCommand::ZoomFit => self.s.viewport.zoom_fit(view.scene, now, ms),
            CameraCommand::NormalTo { normal, up } => self.s.viewport.normal_to(normal, up, now, ms),
        }
    }

    /// Send a command to the backend and apply the events it returns.
    pub(super) fn forward(&mut self, ctx: &egui::Context, cmd: &AppCommand) {
        let selection = self.s.highlights.selected.clone();
        let mut bctx = BackendCtx { selection: &selection, units: &self.s.settings.units, dialog: self.s.dialog.as_ref(), events: Vec::new() };
        let handled = self.s.backend.handle(cmd, &mut bctx);
        let events = bctx.events;
        if !handled {
            log::debug!("unhandled command {cmd:?}");
        }
        for e in events {
            self.apply_event(ctx, e);
        }
    }

    fn apply_event(&mut self, ctx: &egui::Context, e: BackendEvent) {
        let now = ctx.input(|i| i.time);
        let ms = self.s.settings.mouse.view_animation_ms;
        match e {
            BackendEvent::Notify(n) => self.s.push(AppCommand::Notify(n)),
            BackendEvent::OpenDialog(d) => {
                self.s.dialog = Some(d);
                self.layout.set_open(crate::ui::layout::Pane::Properties, true);
            }
            BackendEvent::DialogError(err) => {
                if let Some(d) = &mut self.s.dialog {
                    d.error = err;
                }
            }
            BackendEvent::ReplaceDialog(mut d) => {
                if let Some(old) = &self.s.dialog {
                    d.active_selection = old.active_selection.clone();
                    d.sync_active_selection();
                    self.s.dialog = Some(d);
                }
            }
            BackendEvent::Command(c) => self.s.push(c),
            BackendEvent::DocumentPath(p) => {
                let g = &mut self.s.settings.general;
                g.recent_files.retain(|x| *x != p);
                g.recent_files.insert(0, p);
                g.recent_files.truncate(g.recent_files_count.max(1) as usize);
                self.s.settings_dirty = true;
            }
            BackendEvent::CloseDialog => self.s.dialog = None,
            BackendEvent::SetSelection(v) => self.s.highlights.selected = v,
            BackendEvent::ZoomFit => {
                let view = self.s.backend.view();
                self.s.viewport.zoom_fit(view.scene, now, ms);
            }
            BackendEvent::LookAt { normal, up } => self.s.viewport.normal_to(normal, up, now, ms),
        }
    }

    pub(super) fn notify(&mut self, n: Notification) {
        self.s.push(AppCommand::Notify(n));
    }
}
