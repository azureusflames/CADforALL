#![allow(dead_code)]
use cad_automation::Automation;
use serde_json::{json, Value};

/// Run a command and assert success; returns `result`.
pub fn ok(a: &mut Automation, req: Value) -> Value {
    let r = a.execute(&req);
    assert_eq!(r["ok"], json!(true), "request {req} failed: {r:#}");
    r["result"].clone()
}

/// Run a command and assert failure; returns `error`.
pub fn err(a: &mut Automation, req: Value) -> Value {
    let r = a.execute(&req);
    assert_eq!(r["ok"], json!(false), "request {req} should fail: {r:#}");
    assert!(r["error"]["message"].as_str().is_some_and(|m| !m.is_empty()));
    r["error"].clone()
}

pub fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("not a number: {v}"))
}

pub fn total_volume(a: &mut Automation) -> f64 {
    let info = ok(a, json!({"cmd": "info"}));
    info["bodies"].as_array().unwrap().iter().map(|b| f(&b["volume"])).sum()
}

pub fn tmp_dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("cadfa-ai-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Plate 80x50x10 with the 4 corner holes d=8 (examples/ai/plate_with_holes.json logic).
pub fn plate(a: &mut Automation) {
    ok(a, json!({"cmd": "create_sketch", "plane": "Top", "entities": [
        {"rect": {"corner": [0, 0], "size": [80, 50]}},
        {"circle": {"center": [10, 10], "diameter": 8}},
        {"circle": {"center": [70, 10], "diameter": 8}},
        {"circle": {"center": [70, 40], "diameter": 8}},
        {"circle": {"center": [10, 40], "diameter": 8}}
    ]}));
    ok(a, json!({"cmd": "extrude", "depth": "10 mm"}));
}
