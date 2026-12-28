//! Client side of the live link (used by `cadforall-cli mcp --live` / `repl --live`).

use super::token::LinkInfo;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::Duration;

const MAX_REPLY_LINE: usize = 64 << 20;

pub struct LiveClient {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
}

impl LiveClient {
    /// Connect to the GUI on 127.0.0.1 and authenticate.
    pub fn connect(info: &LinkInfo) -> Result<Self, String> {
        let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, info.port));
        let s = TcpStream::connect_timeout(&addr, Duration::from_secs(3))
            .map_err(|e| format!("cannot connect to CADforALL on 127.0.0.1:{}: {e} (is the GUI running with \"Allow local AI control\" on?)", info.port))?;
        let _ = s.set_read_timeout(Some(Duration::from_secs(310)));
        let _ = s.set_write_timeout(Some(Duration::from_secs(30)));
        let writer = s.try_clone().map_err(|e| e.to_string())?;
        let mut c = LiveClient { reader: BufReader::new(s), writer };
        let hello = c.call(&json!({"auth": info.token}));
        if hello["ok"] != json!(true) {
            return Err(format!("the GUI refused the connection: {}", hello["error"]["message"].as_str().unwrap_or("unknown error")));
        }
        Ok(c)
    }

    /// Send one request and wait for its response.
    pub fn call(&mut self, req: &Value) -> Value {
        let fail = |m: String| json!({"ok": false, "error": {"code": "io", "message": m, "hint": "the GUI closed the link; restart it or re-enable AI control"}});
        if let Err(e) = writeln!(self.writer, "{req}") {
            return fail(format!("send failed: {e}"));
        }
        let mut line = String::new();
        match self.reader.by_ref().take((MAX_REPLY_LINE + 1) as u64).read_line(&mut line) {
            Ok(0) => fail("connection closed".into()),
            Ok(_) if line.len() > MAX_REPLY_LINE && !line.ends_with('\n') => fail("response line exceeded maximum size".into()),
            Ok(_) => serde_json::from_str(line.trim()).unwrap_or_else(|e| fail(format!("bad reply: {e}"))),
            Err(e) => fail(format!("receive failed: {e}")),
        }
    }
}
