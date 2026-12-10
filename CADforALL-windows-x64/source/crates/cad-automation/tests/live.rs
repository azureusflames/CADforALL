//! Live link: token check and request forwarding through the GUI-side poll loop.
use cad_automation::live::{LiveClient, LiveServer, LinkInfo};
use cad_automation::Automation;
use serde_json::json;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[test]
fn rejects_bad_token_and_serves_good_one() {
    let server = LiveServer::start(0, "secret-token-123".into()).unwrap();
    let port = server.port;
    let stop = Arc::new(AtomicBool::new(false));
    let st = stop.clone();
    // "GUI thread": poll the server and apply commands to its session.
    let gui = std::thread::spawn(move || {
        let mut a = Automation::default();
        a.engine.allow_replace_document = false;
        while !st.load(Ordering::SeqCst) {
            server.poll(8, |line| a.execute_str(line).to_string());
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    });
    // wrong token -> unauthorized, connection closed
    let s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let mut w = s.try_clone().unwrap();
    writeln!(w, "{}", json!({"auth": "wrong"})).unwrap();
    let mut rd = BufReader::new(s);
    let mut line = String::new();
    rd.read_line(&mut line).unwrap();
    let v: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!(v["error"]["code"], "unauthorized");
    writeln!(w, "{}", json!({"cmd": "info"})).ok();
    line.clear();
    assert_eq!(rd.read_line(&mut line).unwrap_or(0), 0, "connection is closed after a bad token");
    assert!(LiveClient::connect(&LinkInfo { port, token: "nope".into() }).is_err());
    // right token -> commands run on the "GUI" session
    let mut c = LiveClient::connect(&LinkInfo { port, token: "secret-token-123".into() }).unwrap();
    let r = c.call(&json!({"cmd": "primitive", "shape": "sphere", "radius": 5}));
    assert_eq!(r["ok"], true, "{r}");
    let r = c.call(&json!({"cmd": "info"}));
    assert_eq!(r["result"]["bodies"].as_array().unwrap().len(), 1);
    assert_eq!(c.call(&json!({"cmd": "new_document"}))["error"]["code"], "unsupported");
    assert_eq!(c.call(&json!({"cmd": "undo"}))["ok"], true);
    stop.store(true, Ordering::SeqCst);
    gui.join().unwrap();
}
