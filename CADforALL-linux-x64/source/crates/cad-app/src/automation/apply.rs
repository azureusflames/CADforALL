//! Per-frame: start/stop the link to match the settings, then apply pending
//! AI requests to the open document on the GUI thread.

use super::link::{self, LinkState, LINK};
use crate::backend::model::ModelBackend;
use crate::backend::UiCtx;
use crate::commands::{AppCommand, Notification};
use serde_json::json;

/// Requests handled per frame (keeps the GUI responsive during long batches).
const PER_FRAME: usize = 8;

fn busy() -> String {
    json!({"ok": false, "error": {"code": "busy", "message": "the user is editing a feature or sketch in the GUI",
        "hint": "wait a few seconds and retry"}})
    .to_string()
}

impl ModelBackend {
    pub(crate) fn ai_link_tick(&mut self, ctx: &egui::Context, u: &mut UiCtx) {
        let (want, port) = (u.settings.general.ai_control, u.settings.general.ai_port);
        let mut state = LINK.lock().unwrap_or_else(|e| e.into_inner());
        let restart = match &*state {
            LinkState::Off => want,
            LinkState::Running(r) => !want || (port != 0 && r.server.port != port),
            LinkState::Failed { port: p, .. } => !want || *p != port,
        };
        if restart {
            link::stop(&mut state);
            if want {
                *state = link::start(port);
                match &*state {
                    LinkState::Running(r) => {
                        let c = ctx.clone();
                        r.server.set_waker(Box::new(move || c.request_repaint()));
                        u.queue.push(AppCommand::Notify(Notification::info(format!("Local AI control enabled on 127.0.0.1:{}", r.server.port))));
                    }
                    LinkState::Failed { error, .. } => u.queue.push(AppCommand::Notify(Notification::error(format!("Local AI control: {error}")))),
                    LinkState::Off => {}
                }
            }
        }
        let LinkState::Running(run) = &mut *state else { return };
        let generation = self.session.generation;
        let live = self.editing_live();
        let studio = self.studio;
        let session = &mut self.session;
        let run = &mut **run;
        let handled = run.server.poll(PER_FRAME, |line| {
            if live {
                return busy();
            }
            run.engine.studio = Some(studio);
            run.engine.execute_str(session, line).to_string()
        });
        drop(state);
        if handled > 0 && self.session.generation != generation {
            self.reset_editor_baselines();
            self.refresh();
            self.update_asm_scene();
            for n in self.new_errors() {
                u.queue.push(AppCommand::Notify(n));
            }
        }
        if handled == PER_FRAME {
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::CommandQueue;
    use crate::settings::Settings;
    use crate::theme::Theme;
    use cad_automation::live::{LinkInfo, LiveClient};

    fn tick(b: &mut ModelBackend, ctx: &egui::Context, s: &Settings) {
        let theme = Theme::default();
        let mut queue = CommandQueue::default();
        let mut u = UiCtx { theme: &theme, settings: s, selection: &[], queue: &mut queue };
        b.ai_link_tick(ctx, &mut u);
    }

    #[test]
    fn link_applies_ai_commands_on_the_gui_thread() {
        let dir = std::env::temp_dir().join(format!("cadfa-ai-link-{}", std::process::id()));
        // SAFETY: test-only; keeps the token file out of the real config dir.
        unsafe { std::env::set_var("CADFORALL_CONFIG_DIR", &dir) };
        let ctx = egui::Context::default();
        let mut b = ModelBackend::default();
        let mut s = Settings::default();
        assert!(!s.general.ai_control, "off by default");
        s.general.ai_control = true;
        s.general.ai_port = 0; // any free port
        tick(&mut b, &ctx, &s);
        let info = match &*LINK.lock().unwrap() {
            LinkState::Running(r) => LinkInfo { port: r.server.port, token: r.server.token.clone() },
            _ => panic!("link did not start: {}", link::status()),
        };
        assert!(dir.join(cad_automation::live::token::LINK_FILE).exists());
        let client = std::thread::spawn(move || {
            assert!(LiveClient::connect(&LinkInfo { token: "bad".into(), ..info.clone() }).is_err());
            let mut c = LiveClient::connect(&info).unwrap();
            let r = c.call(&json!({"cmd": "primitive", "shape": "box", "size": [10, 10, 10]}));
            assert_eq!(r["ok"], true, "{r}");
        });
        while !client.is_finished() {
            tick(&mut b, &ctx, &s);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        client.join().unwrap();
        assert_eq!(b.session.result(b.studio).unwrap().bodies.len(), 1);
        assert!(b.session.history.can_undo(), "the AI change is an undo step");
        s.general.ai_control = false;
        tick(&mut b, &ctx, &s);
        assert!(matches!(*LINK.lock().unwrap(), LinkState::Off));
        assert!(!dir.join(cad_automation::live::token::LINK_FILE).exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
