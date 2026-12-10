//! `cadforall-cli`: headless front end (scripts, one-shot commands, JSON-lines
//! REPL, MCP server). See [`USAGE`].

mod args;

use crate::live::{read_link, LiveClient};
use crate::mcp::{self, Backend};
use crate::Automation;
use args::Args;
use cad_model::Session;
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

pub const USAGE: &str = "cadforall-cli — drive CADforALL headlessly (offline)

USAGE:
  cadforall-cli run <script.json> [--doc in.cadfa] [--save out.cadfa] [--keep-going] [--quiet]
  cadforall-cli exec '<json request or array>' [--doc in.cadfa] [--save out.cadfa]
  cadforall-cli repl [--doc in.cadfa | --live]      JSON lines on stdin -> one response per line
  cadforall-cli mcp  [--doc in.cadfa | --live]      Model Context Protocol server on stdio
  cadforall-cli info <file.cadfa>
  cadforall-cli export <file.cadfa> <out.stl|.step|.3mf|.obj|.glb|.gltf|.pdf|.dxf|.svg> [--quality model|draft|standard|fine|ultra] [--chord-tol MM]
  cadforall-cli schema [command]
  cadforall-cli --version

A script is a JSON array of requests ({\"cmd\": ...}), an object {\"commands\": [...]},
or JSON lines. Relative paths in a script are relative to the script's folder.
--live talks to a running GUI with Settings > General > \"Allow local AI control\" on
(reads the port and token from ai-link.json in the config dir).";

fn load_session(doc: Option<&str>) -> Result<Session, String> {
    match doc {
        Some(p) => Session::open(PathBuf::from(p)).map_err(|e| format!("cannot open {p}: {e}")),
        None => Ok(Session::default()),
    }
}

fn save_if(a: &mut Automation, path: Option<&str>) -> Result<(), String> {
    if let Some(p) = path {
        a.session.save(Some(PathBuf::from(p))).map_err(|e| format!("cannot save {p}: {e}"))?;
    }
    Ok(())
}

/// Parse a script file into requests.
pub fn parse_script(text: &str) -> Result<Vec<Value>, String> {
    let t = text.trim_start_matches('\u{feff}').trim();
    if let Ok(v) = serde_json::from_str::<Value>(t) {
        return match v {
            Value::Array(a) => Ok(a),
            Value::Object(ref o) if o.contains_key("commands") && !o.contains_key("cmd") => {
                o["commands"].as_array().cloned().ok_or_else(|| "\"commands\" must be an array".to_string())
            }
            Value::Object(_) => Ok(vec![v]),
            _ => Err("a script must be a JSON array of requests".into()),
        };
    }
    t.lines()
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with("//"))
        .enumerate()
        .map(|(i, l)| serde_json::from_str(l).map_err(|e| format!("line {}: {e}", i + 1)))
        .collect()
}

/// Run a script file. Returns (responses, all_ok).
pub fn run_script(a: &mut Automation, path: &Path, keep_going: bool) -> Result<(Vec<Value>, bool), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let reqs = parse_script(&text)?;
    a.engine.base_dir = path.parent().map(Path::to_path_buf);
    let mut out = Vec::new();
    let mut all_ok = true;
    for r in &reqs {
        let resp = a.execute(r);
        let ok = resp["ok"] == json!(true);
        out.push(resp);
        if !ok {
            all_ok = false;
            if !keep_going {
                break;
            }
        }
    }
    Ok((out, all_ok))
}

fn live_client() -> Result<LiveClient, String> {
    let path = crate::live::link_file().ok_or("no config directory")?;
    let info = read_link(&path)?;
    LiveClient::connect(&info)
}

fn repl(backend: &mut dyn Backend) -> Result<(), String> {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        let resp = match serde_json::from_str::<Value>(&line) {
            Ok(v) => backend.call(&v),
            Err(e) => json!({"ok": false, "error": {"code": "bad_request", "message": format!("invalid JSON: {e}")}}),
        };
        writeln!(out, "{resp}").map_err(|e| e.to_string())?;
        out.flush().map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn print(v: &Value) {
    println!("{}", serde_json::to_string_pretty(v).unwrap_or_default());
}

/// Entry point; returns the process exit code.
pub fn main_with_args(argv: Vec<String>) -> i32 {
    match run(argv) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            2
        }
    }
}

fn run(argv: Vec<String>) -> Result<i32, String> {
    let a = Args::parse(argv)?;
    let cmd = a.positional.first().map(String::as_str).unwrap_or("help");
    match cmd {
        "help" | "-h" | "--help" => {
            println!("{USAGE}");
            Ok(0)
        }
        "version" | "-V" | "--version" => {
            println!("cadforall-cli {} (protocol {})", env!("CARGO_PKG_VERSION"), crate::PROTOCOL_VERSION);
            Ok(0)
        }
        "run" => {
            let script = a.positional.get(1).ok_or("run needs a script path")?;
            let mut au = Automation::new(load_session(a.opt("doc"))?);
            let (resps, ok) = run_script(&mut au, Path::new(script), a.flag("keep-going"))?;
            if !a.flag("quiet") {
                resps.iter().for_each(|r| println!("{r}"));
            } else if let Some(bad) = resps.iter().find(|r| r["ok"] != json!(true)) {
                println!("{bad}");
            }
            save_if(&mut au, a.opt("save"))?;
            Ok(if ok { 0 } else { 1 })
        }
        "exec" => {
            let text = a.positional.get(1).ok_or("exec needs a JSON request")?;
            let mut au = Automation::new(load_session(a.opt("doc"))?);
            let reqs = parse_script(text)?;
            let resps: Vec<Value> = reqs.iter().map(|r| au.execute(r)).collect();
            let ok = resps.iter().all(|r| r["ok"] == json!(true));
            if resps.len() == 1 { print(&resps[0]) } else { print(&Value::Array(resps)) }
            save_if(&mut au, a.opt("save"))?;
            Ok(if ok { 0 } else { 1 })
        }
        "repl" => {
            if a.flag("live") {
                repl(&mut live_client()?)?;
            } else {
                repl(&mut Automation::new(load_session(a.opt("doc"))?))?;
            }
            Ok(0)
        }
        "mcp" => {
            let (stdin, stdout) = (std::io::stdin(), std::io::stdout());
            let res = if a.flag("live") {
                mcp::serve(&mut live_client()?, stdin.lock(), stdout.lock())
            } else {
                mcp::serve(&mut Automation::new(load_session(a.opt("doc"))?), stdin.lock(), stdout.lock())
            };
            res.map_err(|e| e.to_string())?;
            Ok(0)
        }
        "info" => {
            let file = a.positional.get(1).ok_or("info needs a .cadfa file")?;
            let mut au = Automation::new(load_session(Some(file))?);
            let r = au.execute(&json!({"cmd": "info"}));
            print(&r["result"]);
            Ok(if r["ok"] == json!(true) { 0 } else { 1 })
        }
        "export" => {
            let (file, out) = (a.positional.get(1).ok_or("export needs <file.cadfa> <out>")?, a.positional.get(2).ok_or("export needs an output path")?);
            let mut au = Automation::new(load_session(Some(file))?);
            let mut req = json!({"cmd": "export", "path": out});
            if let Some(q) = a.opt("quality") {
                req["quality"] = json!(q);
            }
            if let Some(c) = a.opt("chord-tol").and_then(|c| c.parse::<f64>().ok()) {
                req["chord_tol"] = json!(c);
            }
            let r = au.execute(&req);
            print(&r);
            Ok(if r["ok"] == json!(true) { 0 } else { 1 })
        }
        "schema" => {
            let mut au = Automation::default();
            let req = match a.positional.get(1) {
                Some(c) => json!({"cmd": "describe_schema", "command": c}),
                None => json!({"cmd": "describe_schema", "all": true}),
            };
            let r = au.execute(&req);
            print(&r["result"]);
            Ok(if r["ok"] == json!(true) { 0 } else { 1 })
        }
        other => Err(format!("unknown subcommand \"{other}\"\n\n{USAGE}")),
    }
}
