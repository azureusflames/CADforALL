//! Model Context Protocol server over stdio (newline-delimited JSON-RPC 2.0),
//! hand-written with serde_json.
//!
//! Dual-era: legacy clients (`initialize` handshake, protocol 2024-11-05 …
//! 2025-11-25) and stateless 2026-07-28 clients (`server/discover`, version in
//! `params._meta`) are both served. Every protocol command is one MCP tool.

mod tools;

use crate::live::LiveClient;
use crate::Automation;
use serde_json::{json, Value};
use std::io::{BufRead, Write};

/// Newest first. 2026-07-28 is stateless (no `initialize`).
pub const SUPPORTED_VERSIONS: [&str; 5] = ["2026-07-28", "2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const LATEST_LEGACY: &str = "2025-11-25";
const META_VERSION: &str = "io.modelcontextprotocol/protocolVersion";

pub const INSTRUCTIONS: &str = "CADforALL parametric CAD (offline). Workflow: info -> create_sketch (entities + dimensions) -> extrude/revolve -> fillet/chamfer with edge selectors -> render_view to look at the result -> save/export. Faces/edges are chosen with selectors like \"top\" or {\"of_face\":\"top\",\"type\":\"circle\"}; list_faces/list_edges describe geometry; lengths are expressions like \"10 mm\" or \"#width\". Every change is one undo step (undo). Errors carry a hint on how to fix them.";

/// Something that executes protocol requests: a local session or the live GUI.
pub trait Backend {
    fn call(&mut self, req: &Value) -> Value;
}

impl Backend for Automation {
    fn call(&mut self, req: &Value) -> Value {
        self.execute(req)
    }
}

impl Backend for LiveClient {
    fn call(&mut self, req: &Value) -> Value {
        LiveClient::call(self, req)
    }
}

fn rpc_ok(id: &Value, mut result: Value) -> Value {
    if result.is_object() && result.get("resultType").is_none() {
        result["resultType"] = json!("complete");
    }
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn rpc_err(id: &Value, code: i64, message: &str, data: Option<Value>) -> Value {
    let mut e = json!({"code": code, "message": message});
    if let Some(d) = data {
        e["data"] = d;
    }
    json!({"jsonrpc": "2.0", "id": id, "error": e})
}

fn server_info() -> Value {
    json!({"name": "cadforall", "title": "CADforALL", "version": env!("CARGO_PKG_VERSION")})
}

/// MCP server state (only the legacy handshake is remembered).
#[derive(Default)]
pub struct Server {
    pub legacy_version: Option<String>,
}

impl Server {
    /// Handle one JSON-RPC message; `None` for notifications.
    pub fn handle(&mut self, backend: &mut dyn Backend, msg: &Value) -> Option<Value> {
        if let Some(batch) = msg.as_array() {
            if batch.is_empty() {
                return Some(rpc_err(&Value::Null, -32600, "invalid request: empty batch", None));
            }
            let out: Vec<Value> = batch.iter().filter_map(|m| self.handle(backend, m)).collect();
            return (!out.is_empty()).then_some(Value::Array(out));
        }
        let Some(obj) = msg.as_object() else {
            return Some(rpc_err(&Value::Null, -32600, "invalid request: expected JSON object", None));
        };
        let err_id = obj.get("id").cloned().unwrap_or(Value::Null);
        if let Some(jv) = obj.get("jsonrpc")
            && jv.as_str() != Some("2.0")
        {
            return Some(rpc_err(&err_id, -32600, "invalid request: jsonrpc must be \"2.0\"", None));
        }
        let method = match obj.get("method") {
            Some(Value::String(m)) if !m.is_empty() => Some(m.as_str()),
            Some(_) => return Some(rpc_err(&err_id, -32600, "invalid request: method must be a non-empty string", None)),
            None => None,
        };
        let id = obj.get("id").cloned();
        let (Some(method), Some(id)) = (method, id) else {
            // Stray responses (containing result or error) and valid notifications (method + no id) need no answer.
            if method.is_none() && obj.get("result").is_none() && obj.get("error").is_none() {
                return Some(rpc_err(&err_id, -32600, "invalid request: missing method", None));
            }
            return None;
        };
        let params = msg.get("params").cloned().unwrap_or(json!({}));
        if let Some(v) = params.get("_meta").and_then(|m| m.get(META_VERSION)).and_then(|v| v.as_str())
            && !SUPPORTED_VERSIONS.contains(&v)
        {
            return Some(rpc_err(&id, -32022, "Unsupported protocol version", Some(json!({"supported": SUPPORTED_VERSIONS, "requested": v}))));
        }
        Some(match method {
            "initialize" => {
                let req = params.get("protocolVersion").and_then(|v| v.as_str()).unwrap_or(LATEST_LEGACY);
                let ver = if SUPPORTED_VERSIONS[1..].contains(&req) { req } else { LATEST_LEGACY };
                self.legacy_version = Some(ver.to_string());
                rpc_ok(&id, json!({"protocolVersion": ver, "capabilities": {"tools": {"listChanged": false}}, "serverInfo": server_info(), "instructions": INSTRUCTIONS}))
            }
            "server/discover" => rpc_ok(
                &id,
                json!({"supportedVersions": SUPPORTED_VERSIONS, "capabilities": {"tools": {}}, "_meta": {"io.modelcontextprotocol/serverInfo": server_info()},
                       "instructions": INSTRUCTIONS, "ttlMs": 3_600_000, "cacheScope": "public"}),
            ),
            "ping" => rpc_ok(&id, json!({})),
            "tools/list" => rpc_ok(&id, json!({"tools": tools::list(), "ttlMs": 3_600_000, "cacheScope": "public"})),
            "tools/call" => match tools::call(backend, &params) {
                Ok(r) => rpc_ok(&id, r),
                Err(m) => rpc_err(&id, -32602, &m, None),
            },
            "resources/list" => rpc_ok(&id, json!({"resources": []})),
            "prompts/list" => rpc_ok(&id, json!({"prompts": []})),
            other => rpc_err(&id, -32601, &format!("method not found: {other}"), None),
        })
    }
}

/// Serve MCP on a line-based reader/writer until EOF.
pub fn serve(backend: &mut dyn Backend, input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
    let mut server = Server::default();
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(msg) => server.handle(backend, &msg),
            Err(e) => Some(rpc_err(&Value::Null, -32700, &format!("parse error: {e}"), None)),
        };
        if let Some(r) = reply {
            writeln!(output, "{r}")?;
            output.flush()?;
        }
    }
    Ok(())
}
