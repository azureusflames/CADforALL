//! Process-wide state of the local AI link (one GUI per process).

use cad_automation::live::{link_file, random_token, write_link, LinkInfo, LiveServer};
use cad_automation::Engine;
use std::path::PathBuf;
use std::sync::Mutex;

pub struct Running {
    pub server: LiveServer,
    pub engine: Engine,
    pub file: Option<PathBuf>,
}

/// Current link state.
#[derive(Default)]
pub enum LinkState {
    #[default]
    Off,
    Running(Box<Running>),
    /// Start failed for this port (not retried until the port or toggle changes).
    Failed { port: u16, error: String },
}

pub static LINK: Mutex<LinkState> = Mutex::new(LinkState::Off);

/// Start listening on `port`; writes the connection file.
pub fn start(port: u16) -> LinkState {
    let token = random_token();
    match LiveServer::start(port, token.clone()) {
        Ok(server) => {
            let file = link_file();
            let mut error = None;
            if let Some(f) = &file
                && let Err(e) = write_link(f, &LinkInfo { port: server.port, token })
            {
                error = Some(e.to_string());
            }
            if let Some(e) = error {
                return LinkState::Failed { port, error: format!("cannot write the token file: {e}") };
            }
            let engine = Engine { allow_replace_document: false, ..Engine::default() };
            LinkState::Running(Box::new(Running { server, engine, file }))
        }
        Err(e) => LinkState::Failed { port, error: format!("cannot listen on 127.0.0.1:{port}: {e}") },
    }
}

/// Stop listening and delete the connection file.
pub fn stop(state: &mut LinkState) {
    if let LinkState::Running(r) = std::mem::take(state)
        && let Some(f) = &r.file
    {
        let _ = std::fs::remove_file(f);
    }
}

/// One-line status for the settings page.
pub fn status() -> String {
    match &*LINK.lock().unwrap_or_else(|e| e.into_inner()) {
        LinkState::Off => "Off".into(),
        LinkState::Running(r) => format!("Listening on 127.0.0.1:{}", r.server.port),
        LinkState::Failed { error, .. } => format!("Error: {error}"),
    }
}
