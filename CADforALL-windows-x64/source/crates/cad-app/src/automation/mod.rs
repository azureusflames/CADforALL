//! Opt-in local AI control of the open document.
//!
//! When Settings → General → "Allow local AI control" is on, a
//! [`cad_automation::live::LiveServer`] listens on 127.0.0.1 (configurable
//! port) and `ai-link.json` (port + random token) is written to the config
//! dir. Requests arrive on network threads and are applied here, on the GUI
//! thread, once per frame through the same [`cad_automation::Engine`] the CLI
//! uses — so every AI change is an ordinary undo step the user can see and undo.
//!
//! * [`link`] — process-wide link state (start/stop, status text)
//! * [`apply`] — `ModelBackend::ai_link_tick`: poll + apply + refresh the view
//! * [`settings_ui`] — the settings rows

mod apply;
pub mod link;
mod settings_ui;

pub use settings_ui::settings_rows;
