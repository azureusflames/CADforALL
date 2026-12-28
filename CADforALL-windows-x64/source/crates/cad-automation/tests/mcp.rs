//! MCP over an in-memory stdio pipe.
use cad_automation::mcp::serve;
use cad_automation::Automation;
use serde_json::{json, Value};

fn session(msgs: &[Value]) -> Vec<Value> {
    let input: String = msgs.iter().map(|m| format!("{m}\n")).collect::<String>() + "not json\n";
    let mut out = Vec::new();
    serve(&mut Automation::default(), input.as_bytes(), &mut out).unwrap();
    String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
}

#[test]
fn legacy_handshake_list_and_call() {
    let r = session(&[
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
        json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "primitive", "arguments": {"shape": "box", "size": [10, 10, 10]}}}),
        json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "render_view", "arguments": {"width": 64, "height": 48}}}),
        json!({"jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": {"name": "extrude", "arguments": {"depth": "5 mm"}}}),
        json!({"jsonrpc": "2.0", "id": 6, "method": "tools/call", "params": {"name": "no_such_tool", "arguments": {}}}),
        json!({"jsonrpc": "2.0", "id": 7, "method": "ping"}),
        json!({"jsonrpc": "2.0", "id": 8, "method": "bogus/method"}),
    ]);
    assert_eq!(r.len(), 9, "one reply per request (not the notification) + parse error: {r:#?}");
    assert_eq!(r[0]["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(r[0]["result"]["serverInfo"]["name"], "cadforall");
    assert!(r[0]["result"]["capabilities"]["tools"].is_object());
    let tools = r[1]["result"]["tools"].as_array().unwrap();
    assert!(tools.len() > 40);
    let ext = tools.iter().find(|t| t["name"] == "extrude").unwrap();
    assert_eq!(ext["inputSchema"]["type"], "object");
    assert!(ext["description"].as_str().unwrap().len() > 50);
    assert_eq!(r[2]["result"]["isError"], false);
    let text: Value = serde_json::from_str(r[2]["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(text["ok"], true);
    let content = r[3]["result"]["content"].as_array().unwrap();
    assert_eq!(content[1]["type"], "image");
    assert_eq!(content[1]["mimeType"], "image/png");
    assert!(content[1]["data"].as_str().unwrap().starts_with("iVBOR"));
    assert!(!content[0]["text"].as_str().unwrap().contains("iVBOR"), "base64 is not duplicated in the text");
    assert_eq!(r[4]["result"]["isError"], true, "extrude without a sketch is a tool error");
    assert_eq!(r[5]["error"]["code"], -32602);
    assert_eq!(r[6]["result"]["resultType"], "complete");
    assert_eq!(r[7]["error"]["code"], -32601);
    assert_eq!(r[8]["error"]["code"], -32700);
}

#[test]
fn modern_stateless_requests() {
    let meta = json!({"io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {}});
    let r = session(&[
        json!({"jsonrpc": "2.0", "id": "d", "method": "server/discover", "params": {"_meta": meta}}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {"_meta": meta}}),
        json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"_meta": meta, "name": "info", "arguments": {}}}),
        json!({"jsonrpc": "2.0", "id": 4, "method": "tools/list", "params": {"_meta": {"io.modelcontextprotocol/protocolVersion": "1900-01-01"}}}),
    ]);
    assert!(r[0]["result"]["supportedVersions"].as_array().unwrap().contains(&json!("2026-07-28")));
    assert_eq!(r[0]["result"]["resultType"], "complete");
    assert!(r[0]["result"]["_meta"]["io.modelcontextprotocol/serverInfo"].is_object());
    assert_eq!(r[1]["result"]["cacheScope"], "public");
    assert_eq!(r[2]["result"]["isError"], false);
    assert_eq!(r[3]["error"]["code"], -32022);
    assert_eq!(r[3]["error"]["data"]["requested"], "1900-01-01");
}

#[test]
fn invalid_jsonrpc_requests_emit_32600() {
    let input = "[]\n42\n{\"jsonrpc\":\"2.0\",\"id\":9}\n{\"jsonrpc\":\"2.0\",\"id\":10,\"method\":123}\n";
    let mut out = Vec::new();
    serve(&mut Automation::default(), input.as_bytes(), &mut out).unwrap();
    let replies: Vec<Value> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(replies.len(), 4, "{replies:#?}");
    for rep in &replies {
        assert_eq!(rep["error"]["code"], -32600, "{rep}");
    }
    assert_eq!(replies[2]["id"], 9);
    assert_eq!(replies[3]["id"], 10);
}
