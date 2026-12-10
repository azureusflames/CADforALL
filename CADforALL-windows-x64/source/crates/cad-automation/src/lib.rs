//! cad-automation: drive CADforALL from scripts and local AI agents.
//!
//! * [`protocol`] — the versioned JSON command protocol (`{"cmd": ..}` → `{"ok": ..}`).
//! * [`engine`] — [`Engine`] applies commands to a `cad_model::Session`
//!   (headless, or the GUI's open document via the live link); [`Automation`]
//!   bundles an engine with its own session.
//! * [`select`] — stable face/edge ids and declarative selectors ("top face").
//! * [`sketch`] / [`features`] — LLM-friendly sketch and feature helpers.
//! * [`query`] / [`render`] / [`io`] — geometry queries, PNG snapshots, import/export.
//! * [`schema`] — self-description of every command (JSON Schema).
//! * [`mcp`] — Model Context Protocol server over stdio.
//! * [`live`] — opt-in localhost link to a running GUI (token protected).
//! * [`cli`] — the `cadforall-cli` front end.
//!
//! Everything is local: no network access except the explicitly enabled
//! 127.0.0.1 live link. Lengths are in document units in and out.

pub mod cli;
pub mod engine;
pub mod features;
pub mod inspect;
pub mod io;
pub mod live;
pub mod mcp;
pub mod protocol;
pub mod query;
pub mod render;
pub mod schema;
pub mod select;
pub mod sketch;

pub use engine::{Automation, Engine};
pub use protocol::{CmdError, Command, ErrorCode, PROTOCOL_VERSION};
