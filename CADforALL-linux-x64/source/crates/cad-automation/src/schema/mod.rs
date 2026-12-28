//! Self-description of the protocol: a JSON Schema and a short description
//! (with an example) for every command. Used by `describe_schema` and as the
//! MCP tool list.

mod build;
mod table;

use crate::protocol::command::DescribeSchema;
use crate::protocol::{CmdError, CmdResult, PROTOCOL_VERSION};
use serde_json::{json, Value};
pub use table::{commands, CmdDoc};

/// Names of every command.
pub fn command_names() -> Vec<&'static str> {
    commands().iter().map(|c| c.name).collect()
}

fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            cur.push((prev[j] + usize::from(ca != *cb)).min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}

/// The most similar command name (for "did you mean").
pub fn closest_command(name: &str) -> Option<&'static str> {
    let n = name.to_ascii_lowercase();
    commands()
        .iter()
        .map(|c| (if c.name.contains(&n) || n.contains(c.name) { 0 } else { edit_distance(&n, c.name) }, c.name))
        .min()
        .filter(|(d, _)| *d <= 4)
        .map(|(_, c)| c)
}

pub fn full(c: &CmdDoc) -> Value {
    json!({"name": c.name, "description": c.summary, "input_schema": (c.schema)(), "example": (c.example)()})
}

/// `describe_schema`.
pub fn describe(d: &DescribeSchema) -> CmdResult<Value> {
    if let Some(name) = &d.command {
        let c = commands().into_iter().find(|c| c.name == name.trim()).ok_or_else(|| {
            let hint = closest_command(name).map(|c| format!("did you mean \"{c}\"?")).unwrap_or_else(|| "omit \"command\" to list all commands".into());
            CmdError::not_found(format!("no command \"{name}\"")).with_hint(hint)
        })?;
        return Ok(full(&c));
    }
    let list: Vec<Value> = if d.all {
        commands().iter().map(full).collect()
    } else {
        commands().iter().map(|c| json!({"name": c.name, "description": c.summary})).collect()
    };
    Ok(json!({
        "protocol": PROTOCOL_VERSION,
        "request_format": "{\"cmd\": \"<name>\", ...params, \"id\"?: any}",
        "response_format": "{\"ok\": true, \"result\": ..., \"changes\"?: {...}} or {\"ok\": false, \"error\": {\"code\", \"message\", \"hint\"}}",
        "commands": list,
        "hint": "describe_schema {\"command\": \"<name>\"} gives the full parameter schema and an example",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggestions() {
        assert_eq!(closest_command("extrud"), Some("extrude"));
        assert_eq!(closest_command("list_face"), Some("list_faces"));
        assert_eq!(closest_command("zzzzzzzzzzzz"), None);
    }

    #[test]
    fn every_schema_is_an_object_schema_and_examples_conform() {
        for c in commands() {
            let s = (c.schema)();
            assert_eq!(s["type"], "object", "{}", c.name);
            assert!(!c.summary.is_empty());
            let ex = (c.example)();
            assert_eq!(ex["cmd"], c.name, "example of {}", c.name);
            let parsed: Result<crate::protocol::Command, _> = serde_json::from_value(ex.clone());
            assert!(parsed.is_ok(), "example of {} failed Command deserialization: {:?}", c.name, parsed.err());
            if let (Some(obj), Some(props)) = (ex.as_object(), s["properties"].as_object()) {
                for key in obj.keys() {
                    if !matches!(key.as_str(), "cmd" | "id" | "v") {
                        assert!(props.contains_key(key), "command {} example uses undocumented property '{key}'", c.name);
                    }
                }
            }
        }
    }
}
