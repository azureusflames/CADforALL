//! Opt-in live link between a running GUI and AI clients.
//!
//! * [`server::LiveServer`] — 127.0.0.1-only JSON-lines listener; the GUI
//!   polls it each frame and applies requests to the open document.
//! * [`client::LiveClient`] — what `cadforall-cli mcp --live` uses.
//! * [`token`] — the `ai-link.json` file (port + random token).

pub mod client;
pub mod server;
pub mod token;

pub use client::LiveClient;
pub use server::LiveServer;
pub use token::{link_file, random_token, read_link, write_link, LinkInfo, DEFAULT_PORT};
