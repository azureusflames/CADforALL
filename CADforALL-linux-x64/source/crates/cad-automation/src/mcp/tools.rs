//! MCP tools: one per protocol command.

use super::Backend;
use crate::schema::commands;
use serde_json::{json, Value};

/// Tool descriptors for `tools/list` (deterministic order).
pub fn list() -> Vec<Value> {
    commands()
        .iter()
        .map(|c| {
            let mut ex = (c.example)();
            if let Some(o) = ex.as_object_mut() {
                o.remove("cmd");
            }
            json!({
                "name": c.name,
                "title": c.name.replace('_', " "),
                "description": format!("{} Example arguments: {}", c.summary, ex),
                "inputSchema": (c.schema)(),
            })
        })
        .collect()
}

/// Execute `tools/call`. Err = protocol error (unknown tool / bad params).
pub fn call(backend: &mut dyn Backend, params: &Value) -> Result<Value, String> {
    let name = params.get("name").and_then(|n| n.as_str()).ok_or("tools/call needs \"name\"")?;
    if !commands().iter().any(|c| c.name == name) {
        return Err(format!("Unknown tool: {name}"));
    }
    let mut req = match params.get("arguments") {
        None | Some(Value::Null) => json!({}),
        Some(Value::Object(o)) => Value::Object(o.clone()),
        Some(_) => return Err("\"arguments\" must be an object".into()),
    };
    req["cmd"] = json!(name);
    let mut resp = backend.call(&req);
    let ok = resp["ok"] == json!(true);
    let mut content = Vec::new();
    if let Some(png) = resp.get_mut("result").and_then(|r| r.as_object_mut()).and_then(|r| r.remove("png_base64")) {
        content.push(json!({"type": "image", "data": png, "mimeType": "image/png"}));
    }
    resp.as_object_mut().map(|o| o.remove("id"));
    let text = serde_json::to_string(&resp).unwrap_or_default();
    content.insert(0, json!({"type": "text", "text": text}));
    Ok(json!({"content": content, "isError": !ok}))
}
