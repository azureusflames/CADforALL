//! `list_standard_parts`, `insert_standard_part`, `fit` and the
//! examples/ai/bolted_plate.json script.
mod common;
use cad_automation::cli::run_script;
use cad_automation::Automation;
use common::*;
use serde_json::json;
use std::path::PathBuf;

#[test]
fn bolted_plate_example() {
    let mut a = Automation::default();
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/ai/bolted_plate.json");
    let (resps, all_ok) = run_script(&mut a, &path, false).expect("script readable");
    assert!(all_ok, "{}", resps.iter().find(|r| r["ok"] != true).unwrap());
    let st = a.session.doc.studios[0].id;
    let res = a.session.result(st).unwrap();
    assert_eq!(res.bodies.len(), 9, "plate + washer + 3 screws + bolt + 2 nuts + dowel");
    assert!(res.errors.is_empty(), "{:?}", res.errors);
    assert!(res.bodies.iter().all(|b| cad_kernel::is_watertight(&b.solid.mesh)));
    // Screw on the washer: head top at 8 + 1.6 + 6.
    let screw = &res.bodies[2];
    assert!((screw.solid.bbox().max.z - 15.6).abs() < 1e-6);
    // The fit grew the dowel hole to Ø6.3.
    let fit = resps.iter().rev().find(|r| r["result"]["fit"].is_object()).unwrap();
    assert!((f(&fit["result"]["fit"]["hole_removal"]) - 0.15).abs() < 1e-9);
}

#[test]
fn catalog_queries() {
    let mut a = Automation::default();
    let all = ok(&mut a, json!({"cmd": "list_standard_parts"}));
    assert_eq!(all["categories"].as_array().unwrap().len(), 9);
    let rings = ok(&mut a, json!({"cmd": "list_standard_parts", "part": "DIN 471", "size": "20"}));
    assert!(rings["dimensions"].as_array().unwrap().iter().any(|d| d["label"] == "Groove Ø" && f(&d["value"]) == 19.0));
    let sizes = ok(&mut a, json!({"cmd": "list_standard_parts", "part": "ISO 4032"}));
    assert!(sizes["sizes"].as_array().unwrap().iter().any(|s| s == "M8"));
    let m6 = ok(&mut a, json!({"cmd": "list_standard_parts", "part": "socket_head_cap_screw", "size": "M6"}));
    assert!(m6["lengths"].as_array().unwrap().len() > 5);
    let dims = m6["dimensions"].as_array().unwrap();
    assert!(dims.iter().any(|d| d["label"] == "Head Ø" && f(&d["value"]) == 10.0));
    assert!(dims.iter().any(|d| d["label"] == "Clearance hole (ISO 273)" && f(&d["value"]) == 6.6));
    let e = err(&mut a, json!({"cmd": "list_standard_parts", "part": "hex_nut", "size": "M7"}));
    assert!(e["hint"].as_str().unwrap().contains("M8"));
    err(&mut a, json!({"cmd": "insert_standard_part", "part": "unobtainium"}));
}

#[test]
fn insert_and_fit_commands() {
    let mut a = Automation::default();
    ok(&mut a, json!({"cmd": "insert_standard_part", "part": "ball_bearing", "size": "608", "detailed": true}));
    let r = ok(&mut a, json!({"cmd": "insert_standard_part", "part": "flat_washer", "size": "M8", "position": [40, 0]}));
    assert_eq!(r["part"]["designation"], "ISO 7089 M8");
    // ISO fit between the washer bore (hole side) — a planar test is not
    // possible on a washer, so use its bore and check the feature result.
    let fit = ok(&mut a, json!({"cmd": "fit", "hole": {"type": "cylinder", "created_by": "ISO 7089 M8", "radius": 4.2}, "preset": "H7/h6", "side": "split"}));
    assert!(f(&fit["fit"]["hole_removal"]) > 0.0 && f(&fit["fit"]["hole_removal"]) < 0.01);
    err(&mut a, json!({"cmd": "fit", "preset": "snug"}));
    // Assembly insert.
    a.session.edit("asm", |d| d.add_assembly("Assembly 1"));
    let r = ok(&mut a, json!({"cmd": "insert_standard_part", "part": "hex_nut", "size": "M6", "assembly": "Assembly 1", "at": [10, 0, 0]}));
    assert!(r["instance"].as_u64().is_some() && r["connector"].as_u64().is_some());
    let schema = ok(&mut a, json!({"cmd": "describe_schema", "command": "fit"}));
    assert_eq!(schema["name"], "fit");
}

#[test]
fn default_length_follows_doc_units_and_add_feature_accepts_hole() {
    let mut a = Automation::default();
    ok(&mut a, json!({"cmd": "set_units", "length": "in"}));
    let m6 = ok(&mut a, json!({"cmd": "list_standard_parts", "part": "socket_head_cap_screw", "size": "M6"}));
    assert!((f(&m6["default_length"]) - 14.0 / 25.4).abs() < 1e-5, "{m6}");

    // `add_feature` normalizes lowercase `"hole"` via `KINDS`.
    ok(&mut a, json!({"cmd": "set_units", "length": "mm"}));
    ok(&mut a, json!({"cmd": "primitive", "shape": "box", "size": [30, 30, 10]}));
    let added = ok(&mut a, json!({
        "cmd": "add_feature",
        "definition": {
            "hole": {
                "locations": [{"FacePoint": {"face": {"$face": "top"}, "x": "0 mm", "y": "0 mm"}}],
                "size": "M6"
            }
        }
    }));
    assert_eq!(added["type"], "Hole");
}
