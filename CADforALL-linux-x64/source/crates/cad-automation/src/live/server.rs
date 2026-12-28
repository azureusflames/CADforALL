//! Localhost-only JSON-lines server used by the GUI's "Allow local AI control".
//!
//! Network threads only move text: each request line is handed to the GUI
//! thread through a channel ([`LiveServer::poll`], called every frame) and
//! the reply is written back. The first line of a connection must be
//! `{"auth": "<token>"}`; anything else closes the connection.

use super::token::token_eq;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const MAX_LINE: usize = 16 << 20;
const AUTH_TIMEOUT: Duration = Duration::from_secs(15);
const WRITE_TIMEOUT: Duration = Duration::from_secs(30);
const REPLY_TIMEOUT: Duration = Duration::from_secs(300);

type Waker = Arc<Mutex<Option<Box<dyn Fn() + Send + Sync>>>>;

struct Request {
    line: String,
    reply: Sender<String>,
}

pub struct LiveServer {
    pub port: u16,
    pub token: String,
    rx: Receiver<Request>,
    stop: Arc<AtomicBool>,
    waker: Waker,
}

fn unauthorized() -> String {
    json!({"ok": false, "error": {"code": "unauthorized", "message": "first line must be {\"auth\": \"<token>\"} with the token from ai-link.json"}}).to_string()
}

fn read_line(r: &mut BufReader<TcpStream>) -> Option<String> {
    let mut s = String::new();
    match r.by_ref().take((MAX_LINE + 1) as u64).read_line(&mut s) {
        Ok(0) | Err(_) => None,
        // Reject unbounded lines without a terminating newline rather than processing a truncated prefix.
        Ok(_) if s.len() > MAX_LINE && !s.ends_with('\n') => None,
        Ok(_) => Some(s.trim_end_matches(['\r', '\n']).to_string()),
    }
}

fn handle_conn(stream: TcpStream, token: String, tx: Sender<Request>, stop: Arc<AtomicBool>, waker: Waker) {
    let _ = stream.set_read_timeout(Some(AUTH_TIMEOUT));
    let _ = stream.set_write_timeout(Some(WRITE_TIMEOUT));
    let Ok(mut out) = stream.try_clone() else { return };
    let mut rd = BufReader::new(stream);
    let Some(first) = read_line(&mut rd) else { return };
    let given = serde_json::from_str::<Value>(&first).ok().and_then(|v| v.get("auth").and_then(|a| a.as_str()).map(str::to_string));
    if !given.is_some_and(|g| token_eq(&g, &token)) {
        let _ = writeln!(out, "{}", unauthorized());
        return;
    }
    // Authenticated idle clients (e.g. MCP sessions) may wait arbitrarily between tool calls.
    let _ = rd.get_ref().set_read_timeout(None);
    let hello = json!({"ok": true, "result": {"authenticated": true, "protocol": crate::PROTOCOL_VERSION}});
    if writeln!(out, "{hello}").is_err() {
        return;
    }
    while let Some(line) = read_line(&mut rd) {
        if stop.load(Ordering::SeqCst) {
            break;
        }
        if line.trim().is_empty() {
            continue;
        }
        let (rtx, rrx) = channel();
        if tx.send(Request { line, reply: rtx }).is_err() {
            break;
        }
        if let Some(w) = waker.lock().ok().as_ref().and_then(|w| w.as_ref()) {
            w();
        }
        let reply = rrx.recv_timeout(REPLY_TIMEOUT).unwrap_or_else(|_| {
            json!({"ok": false, "error": {"code": "busy", "message": "the GUI did not answer in time", "hint": "retry; is a dialog open?"}}).to_string()
        });
        if writeln!(out, "{reply}").is_err() {
            break;
        }
    }
}

impl LiveServer {
    /// Listen on 127.0.0.1:`port` (0 = any free port).
    pub fn start(port: u16, token: String) -> std::io::Result<Self> {
        let listener = TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, port)))?;
        let port = listener.local_addr()?.port();
        let (tx, rx) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let waker: Waker = Arc::new(Mutex::new(None));
        let (st, wk, tk) = (stop.clone(), waker.clone(), token.clone());
        std::thread::Builder::new().name("ai-link-accept".into()).spawn(move || {
            for conn in listener.incoming() {
                if st.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(conn) = conn else { continue };
                if !conn.peer_addr().is_ok_and(|a| a.ip().is_loopback()) {
                    continue;
                }
                let (tx, st, wk, tk) = (tx.clone(), st.clone(), wk.clone(), tk.clone());
                let _ = std::thread::Builder::new().name("ai-link-conn".into()).spawn(move || handle_conn(conn, tk, tx, st, wk));
            }
        })?;
        Ok(LiveServer { port, token, rx, stop, waker })
    }

    /// Called when a request arrives (e.g. to repaint an idle GUI).
    pub fn set_waker(&self, f: Box<dyn Fn() + Send + Sync>) {
        if let Ok(mut w) = self.waker.lock() {
            *w = Some(f);
        }
    }

    /// Handle up to `max` pending request lines on the calling thread.
    pub fn poll(&self, max: usize, mut handle: impl FnMut(&str) -> String) -> usize {
        let mut n = 0;
        while n < max {
            let Ok(req) = self.rx.try_recv() else { break };
            let _ = req.reply.send(handle(&req.line));
            n += 1;
        }
        n
    }
}

impl Drop for LiveServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Unblock the accept loop.
        let _ = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, self.port)), Duration::from_millis(200));
    }
}
