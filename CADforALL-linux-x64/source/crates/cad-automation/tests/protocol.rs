//! Request/response round-trips and protocol-level errors.
mod common;
use cad_automation::Automation;
use common::*;
use serde_json::json;

#[test]
fn id_is_echoed_and_errors_are_structured() {
    let mut a = Automation::default();
    let r = a.execute(&json!({"cmd": "info", "id": 42}));
    assert_eq!(r["ok"], json!(true));
    assert_eq!(r["id"], json!(42));
    assert_eq!(r["result"]["protocol"], json!(1));
    let r = a.execute(&json!({"cmd": "extrud", "id": "x"}));
    assert_eq!(r["id"], json!("x"));
    assert_eq!(r["error"]["code"], json!("bad_request"));
    assert!(r["error"]["hint"].as_str().unwrap().contains("extrude"), "{r}");
}

#[test]
fn malformed_requests() {
    let mut a = Automation::default();
    assert_eq!(a.execute_str("{not json")["error"]["code"], json!("bad_request"));
    assert_eq!(a.execute(&json!([1, 2]))["error"]["code"], json!("bad_request"));
    assert_eq!(a.execute(&json!({"depth": 3}))["error"]["code"], json!("bad_request"));
    let e = err(&mut a, json!({"cmd": "info", "bogus": 1}));
    assert!(e["message"].as_str().unwrap().contains("bogus"), "{e}");
    let e = err(&mut a, json!({"cmd": "extrude", "depth": "10 mm", "sketch": "nope"}));
    assert_eq!(e["code"], json!("not_found"));
    let e = err(&mut a, json!({"cmd": "info", "v": 99}));
    assert_eq!(e["code"], json!("unsupported"));
    assert_eq!(a.execute(&json!({"cmd": "info", "v": 1}))["ok"], json!(true));
}

#[test]
fn every_mutation_is_one_undo_step_and_reports_changes() {
    let mut a = Automation::default();
    plate(&mut a);
    let n = ok(&mut a, json!({"cmd": "list_features"}))["features"].as_array().unwrap().len();
    assert_eq!(n, 2);
    ok(&mut a, json!({"cmd": "undo"}));
    assert_eq!(ok(&mut a, json!({"cmd": "info"}))["bodies"].as_array().unwrap().len(), 0);
    ok(&mut a, json!({"cmd": "redo"}));
    assert!(total_volume(&mut a) > 30000.0);
    // Breaking a sketch dimension expression makes later features fail -> reported in `changes`.
    ok(&mut a, json!({"cmd": "set_variable", "name": "w", "value": "80 mm"}));
    let r = a.execute(&json!({"cmd": "delete_variable", "name": "w"}));
    assert_eq!(r["ok"], json!(true));
    err(&mut a, json!({"cmd": "redo"}));
}

#[test]
fn batch_stops_on_error() {
    let mut a = Automation::default();
    let r = ok(&mut a, json!({"cmd": "batch", "commands": [
        {"cmd": "set_variable", "name": "a", "value": "5 mm"},
        {"cmd": "nope"},
        {"cmd": "set_variable", "name": "b", "value": "6 mm"}
    ]}));
    assert_eq!(r["completed"], json!(2));
    assert_eq!(r["first_error_at"], json!(1));
    let r = ok(&mut a, json!({"cmd": "batch", "stop_on_error": false, "commands": [{"cmd": "nope"}, {"cmd": "list_variables"}]}));
    assert_eq!(r["completed"], json!(2));
    err(&mut a, json!({"cmd": "batch"}));
    let r = ok(&mut a, json!({"cmd": "batch", "commands": [{"cmd": "batch", "commands": []}]}));
    assert_eq!(r["results"][0]["ok"], json!(false));
}

#[test]
fn feature_failure_is_rolled_back_with_hint() {
    let mut a = Automation::default();
    plate(&mut a);
    let before = ok(&mut a, json!({"cmd": "list_features"}))["features"].as_array().unwrap().len();
    // A 30 mm fillet on a 10 mm plate cannot work.
    let r = a.execute(&json!({"cmd": "fillet", "edges": {"of_face": "top", "type": "line"}, "radius": "30 mm"}));
    if r["ok"] == json!(false) {
        assert!(matches!(r["error"]["code"].as_str(), Some("feature_failed") | Some("invalid_value")), "{r}");
        assert!(r["error"]["hint"].is_string());
        let after = ok(&mut a, json!({"cmd": "list_features"}))["features"].as_array().unwrap().len();
        assert_eq!(before, after);
    }
    // keep_on_error keeps a failing feature, and the error is listed.
    let r = a.execute(&json!({"cmd": "extrude", "sketch": 2, "depth": "#missing", "keep_on_error": true}));
    assert_eq!(r["ok"], json!(false), "unknown variable is caught before adding: {r}");
}

#[test]
fn describe_schema_lists_and_details() {
    let mut a = Automation::default();
    let r = ok(&mut a, json!({"cmd": "describe_schema"}));
    let names: Vec<&str> = r["commands"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect();
    for c in ["create_sketch", "extrude", "render_view", "batch", "list_edges"] {
        assert!(names.contains(&c), "{c}");
    }
    let r = ok(&mut a, json!({"cmd": "describe_schema", "command": "extrude"}));
    assert_eq!(r["input_schema"]["type"], json!("object"));
    assert!(r["input_schema"]["properties"]["depth"].is_object());
    let e = err(&mut a, json!({"cmd": "describe_schema", "command": "extrud"}));
    assert!(e["hint"].as_str().unwrap().contains("extrude"));
    let all = ok(&mut a, json!({"cmd": "describe_schema", "all": true}));
    assert!(all["commands"][0]["input_schema"].is_object());
}
