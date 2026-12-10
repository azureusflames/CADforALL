//! Happy path + an error path for every command.
mod common;
use cad_automation::Automation;
use common::*;
use serde_json::{json, Value};

fn plate_auto() -> Automation {
    let mut a = Automation::default();
    plate(&mut a);
    a
}

#[test]
fn document_commands() {
    let mut a = Automation::default();
    let dir = tmp_dir("doc");
    let p = dir.join("d.cadfa");
    ok(&mut a, json!({"cmd": "new_document", "name": "T", "units": "in"}));
    assert_eq!(ok(&mut a, json!({"cmd": "info"}))["units"]["length"], json!("in"));
    err(&mut a, json!({"cmd": "new_document", "units": "furlong"}));
    err(&mut a, json!({"cmd": "save"}));
    ok(&mut a, json!({"cmd": "set_units", "length": "mm", "angle": "rad"}));
    err(&mut a, json!({"cmd": "set_units", "angle": "gon"}));
    plate(&mut a);
    ok(&mut a, json!({"cmd": "save", "path": p.to_str().unwrap()}));
    ok(&mut a, json!({"cmd": "new_document"}));
    let info = ok(&mut a, json!({"cmd": "open", "path": p.to_str().unwrap()}));
    assert_eq!(info["bodies"].as_array().unwrap().len(), 1);
    assert_eq!(info["units"]["angle"], json!("rad"));
    err(&mut a, json!({"cmd": "open", "path": dir.join("missing.cadfa").to_str().unwrap()}));
    ok(&mut a, json!({"cmd": "set_active_studio", "studio": "Part Studio 1"}));
    err(&mut a, json!({"cmd": "set_active_studio", "studio": "Nope"}));
    // Live-link engines may not replace the document.
    a.engine.allow_replace_document = false;
    assert_eq!(err(&mut a, json!({"cmd": "new_document"}))["code"], json!("unsupported"));
}

#[test]
fn history_commands() {
    let mut a = plate_auto();
    let f = ok(&mut a, json!({"cmd": "get_feature", "feature": "Extrude 1"}));
    assert!(f["definition"]["Extrude"].is_object());
    err(&mut a, json!({"cmd": "get_feature", "feature": 999}));
    let r = ok(&mut a, json!({"cmd": "update_feature", "feature": "Extrude 1", "patch": {"Extrude": {"end": {"Blind": "20 mm"}}}}));
    assert_eq!(r["name"], json!("Extrude 1"));
    assert!(total_volume(&mut a) > 70000.0);
    err(&mut a, json!({"cmd": "update_feature", "feature": "Extrude 1"}));
    err(&mut a, json!({"cmd": "update_feature", "feature": "Extrude 1", "definition": {"Bogus": {}}}));
    // A failing update is undone unless keep_on_error; with it, `changes` reports the error.
    assert_eq!(err(&mut a, json!({"cmd": "update_feature", "feature": "Extrude 1", "patch": {"Extrude": {"end": {"Blind": "#nope"}}}}))["code"], json!("feature_failed"));
    let r = a.execute(&json!({"cmd": "update_feature", "feature": "Extrude 1", "keep_on_error": true, "patch": {"Extrude": {"end": {"Blind": "#nope"}}}}));
    assert_eq!(r["ok"], json!(true));
    assert!(r["changes"]["new_errors"].as_array().is_some_and(|e| !e.is_empty()), "{r}");
    ok(&mut a, json!({"cmd": "undo"}));
    ok(&mut a, json!({"cmd": "rename_feature", "feature": "Extrude 1", "name": "Base"}));
    err(&mut a, json!({"cmd": "rename_feature", "feature": "Base", "name": " "}));
    ok(&mut a, json!({"cmd": "suppress", "feature": "Base"}));
    assert_eq!(ok(&mut a, json!({"cmd": "info"}))["bodies"].as_array().unwrap().len(), 0);
    ok(&mut a, json!({"cmd": "suppress", "feature": "Base", "suppressed": false}));
    err(&mut a, json!({"cmd": "suppress", "feature": "Ghost"}));
    let r = ok(&mut a, json!({"cmd": "set_rollback", "index": 1}));
    assert_eq!(r["active"], json!(1));
    ok(&mut a, json!({"cmd": "set_rollback", "after": "Base"}));
    err(&mut a, json!({"cmd": "set_rollback", "index": 99}));
    ok(&mut a, json!({"cmd": "set_rollback"}));
    err(&mut a, json!({"cmd": "move_feature", "feature": "Base", "index": 0}));
    let feats = ok(&mut a, json!({"cmd": "list_features"}));
    assert_eq!(feats["features"][1]["name"], json!("Base"));
    err(&mut a, json!({"cmd": "delete_feature", "feature": "Sketch 1"}));
    let r = ok(&mut a, json!({"cmd": "delete_feature", "feature": "Sketch 1", "with_dependents": true}));
    assert_eq!(r["deleted"].as_array().unwrap().len(), 2);
    ok(&mut a, json!({"cmd": "undo"}));
    ok(&mut a, json!({"cmd": "delete_feature", "feature": "Base"}));
    let mut fresh = Automation::default();
    err(&mut fresh, json!({"cmd": "undo"}));
}

#[test]
fn add_feature_raw_with_placeholders() {
    let mut a = plate_auto();
    let r = ok(&mut a, json!({"cmd": "add_feature", "definition": {"fillet": {"edges": [{"$edges": {"parallel_to": "Z"}}], "radius": "2 mm"}}}));
    assert_eq!(r["type"], json!("Fillet"));
    let v = total_volume(&mut a);
    assert!(v < 37989.0 && v > 37900.0, "{v}");
    let e = err(&mut a, json!({"cmd": "add_feature", "definition": {"Shell": {"faces": [{"$face": {"type": "plane"}}], "thickness": "1 mm"}}}));
    assert_eq!(e["code"], json!("invalid_value"), "$face needs exactly one face");
    err(&mut a, json!({"cmd": "add_feature", "definition": {"Extrude": {"regions": "bad"}}}));
}

#[test]
fn variables() {
    let mut a = Automation::default();
    ok(&mut a, json!({"cmd": "set_variable", "name": "#w", "value": "25 mm"}));
    ok(&mut a, json!({"cmd": "set_variable", "name": "h", "value": "#w * 2"}));
    let v = ok(&mut a, json!({"cmd": "list_variables"}));
    assert_eq!(v["variables"][1]["value"], json!("50 mm"));
    err(&mut a, json!({"cmd": "set_variable", "name": "1bad", "value": "1 mm"}));
    err(&mut a, json!({"cmd": "set_variable", "name": "x", "value": "#undefined + 1 mm"}));
    err(&mut a, json!({"cmd": "delete_variable", "name": "w"}));
    ok(&mut a, json!({"cmd": "delete_variable", "name": "h"}));
    err(&mut a, json!({"cmd": "delete_variable", "name": "zz"}));
}

#[test]
fn sketch_happy_and_errors() {
    let mut a = Automation::default();
    let r = ok(&mut a, json!({"cmd": "create_sketch", "plane": "Front", "entities": [
        {"rect": {"center": [0, 0], "size": [40, 20]}},
        {"slot": {"start": [-10, 0], "end": [10, 0], "width": 6}},
        {"polygon": {"center": [30, 30], "sides": 6, "radius": 5}},
        {"arc": {"center": [0, 40], "radius": 5, "start_angle": 0, "end_angle": 180}},
        {"line": [[-5, 40], [5, 40]]},
        {"point": [1, 1]},
        {"arc": {"start": [50, 0], "mid": [55, 5], "end": [60, 0]}},
        {"line": [[0, -30], [0, 30]], "construction": true}
    ], "constraints": [
        {"length": "0.bottom", "value": "40 mm"}, {"length": "0.left", "value": 20},
        {"coincident": ["0.center", "origin"]}, {"diameter": "2.circle", "value": "10 mm"},
        {"horizontal": 4}, {"symmetric": ["1.center0", "1.center1", 7]}
    ]}));
    assert_eq!(r["entities"].as_array().unwrap().len(), 8);
    let regions = r["regions"].as_array().unwrap();
    assert!(regions.len() >= 3, "{r:#}");
    assert!(regions.iter().any(|g| g["fills_hole"] == json!(true)), "slot fills a hole of the rectangle");
    let sk = r["sketch"].as_u64().unwrap();
    let g = ok(&mut a, json!({"cmd": "get_sketch"}));
    assert_eq!(g["id"].as_u64(), Some(sk));
    assert!(g["status"]["dof"].is_number());
    assert!(g["plane"]["normal"].is_array());
    let line_id = r["entities"][4]["id"].clone();
    err(&mut a, json!({"cmd": "add_sketch_constraint", "sketch": sk, "constraints": [{"radius": "id:1", "value": "1 mm"}]}));
    let r = ok(&mut a, json!({"cmd": "add_sketch_constraint", "sketch": sk, "constraints": [{"length": line_id, "value": "10 mm"}]}));
    assert_eq!(r["constraints"].as_array().unwrap().len(), 1);
    ok(&mut a, json!({"cmd": "add_sketch_entities", "sketch": sk, "entities": [{"circle": {"center": [-30, 30], "radius": 3}}],
        "constraints": [{"radius": 0, "value": "4 mm"}]}));
    // errors
    err(&mut a, json!({"cmd": "create_sketch", "entities": [{"circle": {"center": [0, 0]}}]}));
    err(&mut a, json!({"cmd": "create_sketch", "entities": [{"circle": {"center": [0, 0], "radius": 1}, "line": [[0, 0], [1, 1]]}]}));
    err(&mut a, json!({"cmd": "create_sketch", "entities": [{"line": [[0, 0], [1, 0]]}], "constraints": [{"length": 5, "value": "3 mm"}]}));
    err(&mut a, json!({"cmd": "create_sketch", "entities": [{"line": [[0, 0], [1, 0]]}], "constraints": [{"length": 0}]}));
    err(&mut a, json!({"cmd": "create_sketch", "entities": [{"line": [[0, 0], [1, 0]]}], "constraints": [{"horizontal": 0, "value": "1 mm"}]}));
    err(&mut a, json!({"cmd": "create_sketch", "entities": [{"line": [[0, 0], [1, 0]]}], "constraints": [{"length": 0, "value": "1 mm"}, {"length": 0, "value": "2 mm"}]}));
    err(&mut a, json!({"cmd": "create_sketch", "plane": "Sideways", "entities": []}));
    err(&mut a, json!({"cmd": "add_sketch_constraint", "sketch": sk, "constraints": [{"horizontal": 99999}]}));
    err(&mut a, json!({"cmd": "get_sketch", "sketch": "nope"}));
}

#[test]
fn convenience_features() {
    let mut a = plate_auto();
    // extrude a boss from the top face, then cut a pocket into it
    ok(&mut a, json!({"cmd": "create_sketch", "plane": {"face": "top"}, "entities": [{"circle": {"center": [0, 0], "radius": 6}}]}));
    let r = ok(&mut a, json!({"cmd": "extrude", "depth": "5 mm"}));
    assert_eq!(r["bodies"].as_array().unwrap().len(), 1);
    ok(&mut a, json!({"cmd": "create_sketch", "plane": {"face": "top"}, "entities": [{"circle": {"center": [0, 0], "radius": 3}}]}));
    let before = total_volume(&mut a);
    ok(&mut a, json!({"cmd": "extrude", "op": "remove", "depth": "4 mm"}));
    let after = total_volume(&mut a);
    assert!((before - after - std::f64::consts::PI * 9.0 * 4.0).abs() < 2.0, "{before} {after}");
    err(&mut a, json!({"cmd": "extrude"}));
    err(&mut a, json!({"cmd": "extrude", "depth": "-3 mm"}));
    err(&mut a, json!({"cmd": "extrude", "depth": "3 mm", "op": "glue"}));
    err(&mut a, json!({"cmd": "extrude", "depth": "3 mm", "regions": ["123"]}));
    // revolve / primitive / boolean / pattern / mirror / shell / chamfer / fillet
    let mut b = Automation::default();
    ok(&mut b, json!({"cmd": "create_sketch", "plane": "Front", "entities": [{"rect": {"corner": [5, 0], "size": [5, 10]}}]}));
    ok(&mut b, json!({"cmd": "revolve", "axis": "Z", "angle": "180 deg"}));
    let v = total_volume(&mut b);
    let expect = std::f64::consts::PI * (100.0 - 25.0) * 10.0 / 2.0;
    assert!((v - expect).abs() / expect < 0.01, "{v} {expect}");
    err(&mut b, json!({"cmd": "revolve", "axis": "W"}));
    let mut c = Automation::default();
    ok(&mut c, json!({"cmd": "primitive", "shape": "box", "size": [20, 20, 10]}));
    ok(&mut c, json!({"cmd": "primitive", "shape": "cylinder", "radius": 2, "height": 30, "position": [5, 0, -5], "op": "new"}));
    assert_eq!(ok(&mut c, json!({"cmd": "info"}))["bodies"].as_array().unwrap().len(), 2);
    ok(&mut c, json!({"cmd": "boolean", "op": "remove", "targets": ["Part 1"], "tools": ["Part 2"]}));
    let v = total_volume(&mut c);
    assert!((v - (4000.0 - std::f64::consts::PI * 4.0 * 10.0)).abs() < 5.0, "{v}");
    err(&mut c, json!({"cmd": "boolean", "op": "new", "targets": [1], "tools": [1]}));
    err(&mut c, json!({"cmd": "primitive", "shape": "blob"}));
    err(&mut c, json!({"cmd": "primitive", "shape": "sphere"}));
    ok(&mut c, json!({"cmd": "chamfer", "edges": {"of_face": "top", "type": "line"}, "distance": "1 mm"}));
    err(&mut c, json!({"cmd": "chamfer", "edges": "all", "distance": "1 mm", "distance2": "1 mm", "angle": "30 deg"}));
    ok(&mut c, json!({"cmd": "fillet", "edges": {"parallel_to": "Z"}, "radius": "1 mm"}));
    err(&mut c, json!({"cmd": "fillet", "edges": {"type": "spline"}, "radius": "1 mm"}));
    ok(&mut c, json!({"cmd": "pattern", "type": "linear", "direction": "X", "count": 2, "spacing": "30 mm"}));
    err(&mut c, json!({"cmd": "pattern", "type": "linear", "direction": "X", "count": 1, "spacing": "30 mm"}));
    err(&mut c, json!({"cmd": "pattern", "type": "spiral", "count": 3}));
    ok(&mut c, json!({"cmd": "mirror", "plane": "Right"}));
    err(&mut c, json!({"cmd": "mirror", "plane": {"offset": {"base": "Top", "distance": 5}}}));
    let mut d = Automation::default();
    ok(&mut d, json!({"cmd": "primitive", "shape": "box", "size": [20, 20, 20]}));
    ok(&mut d, json!({"cmd": "shell", "faces": "top", "thickness": "2 mm"}));
    let v = total_volume(&mut d);
    assert!((v - (8000.0 - 16.0 * 16.0 * 18.0)).abs() < 5.0, "{v}");
    err(&mut d, json!({"cmd": "shell", "thickness": "-1 mm"}));
    ok(&mut d, json!({"cmd": "pattern", "type": "circular", "axis": "Z", "count": 3, "merge": false}));
}

#[test]
fn geometry_queries() {
    let mut a = plate_auto();
    let f = ok(&mut a, json!({"cmd": "list_faces"}));
    assert!(f["count"].as_u64().unwrap() >= 10);
    let face = &f["faces"][0];
    assert!(face["id"].as_str().unwrap().starts_with("face:"));
    err(&mut a, json!({"cmd": "list_faces", "body": 999}));
    let e = ok(&mut a, json!({"cmd": "list_edges", "select": {"type": "circle"}, "limit": 3}));
    assert_eq!(e["count"], json!(8));
    assert_eq!(e["edges"].as_array().unwrap().len(), 3);
    assert!(e["truncated"].is_string());
    err(&mut a, json!({"cmd": "list_edges", "select": {"colour": "red"}}));
    let m = ok(&mut a, json!({"cmd": "measure", "a": {"face": "top"}, "b": {"face": "bottom"}}));
    assert!((f64_of(&m["distance"]) - 10.0).abs() < 1e-6, "{m}");
    let m = ok(&mut a, json!({"cmd": "measure", "a": {"edge": {"type": "circle", "near": [10, 10, 10]}}}));
    assert!((f64_of(&m["radius"]) - 4.0).abs() < 1e-3, "{m}");
    let m = ok(&mut a, json!({"cmd": "measure", "a": [0, 0, 0], "b": [3, 4, 0]}));
    assert!((f64_of(&m["distance"]) - 5.0).abs() < 1e-9);
    err(&mut a, json!({"cmd": "measure", "a": {"face": "all"}, "b": {"face": "top"}}));
    let mp = ok(&mut a, json!({"cmd": "mass_properties", "density": 7.85}));
    assert!((f64_of(&mp["total_mass_g"]) - f64_of(&mp["total_volume"]) * 7.85e-3).abs() < 1e-3);
    err(&mut a, json!({"cmd": "mass_properties", "density": -1}));
    let bb = ok(&mut a, json!({"cmd": "bounding_box"}));
    assert_eq!(bb["size"], json!([80.0, 50.0, 10.0]));
    err(&mut a, json!({"cmd": "bounding_box", "bodies": ["Part 9"]}));
    let s = ok(&mut a, json!({"cmd": "select", "faces": {"type": "cylinder"}}));
    assert_eq!(s["faces"].as_array().unwrap().len(), 4);
    err(&mut a, json!({"cmd": "select"}));
}

fn f64_of(v: &Value) -> f64 {
    f(v)
}

#[test]
fn export_import_render() {
    let mut a = plate_auto();
    let dir = tmp_dir("io");
    for ext in ["stl", "obj", "3mf", "step", "glb", "gltf", "pdf", "dxf", "svg"] {
        let p = dir.join(format!("plate.{ext}"));
        let r = ok(&mut a, json!({"cmd": "export", "path": p.to_str().unwrap()}));
        assert!(std::fs::metadata(&p).unwrap().len() > 100, "{ext}: {r}");
    }
    let sp = dir.join("sketch.dxf");
    ok(&mut a, json!({"cmd": "export", "path": sp.to_str().unwrap(), "sketch": "Sketch 1"}));
    err(&mut a, json!({"cmd": "export", "path": dir.join("x.xyz").to_str().unwrap()}));
    err(&mut a, json!({"cmd": "export", "path": dir.join("nodir/x.stl").to_str().unwrap()}));
    err(&mut a, json!({"cmd": "export", "path": dir.join("x.pdf").to_str().unwrap(), "drawing": "Sheet 9"}));
    let mut b = Automation::default();
    let r = ok(&mut b, json!({"cmd": "import", "path": dir.join("plate.stl").to_str().unwrap()}));
    assert_eq!(r["type"], json!("Import"));
    let v = total_volume(&mut b);
    assert!((v - 37989.0).abs() < 100.0, "{v}");
    let r = ok(&mut b, json!({"cmd": "import", "path": sp.to_str().unwrap(), "plane": "Front"}));
    assert!(!r["regions"].as_array().unwrap().is_empty());
    err(&mut b, json!({"cmd": "import", "path": dir.join("nothing.step").to_str().unwrap()}));
    // render_view
    let r = ok(&mut a, json!({"cmd": "render_view", "view": "top", "width": 200, "height": 150}));
    let png = r["png_base64"].as_str().unwrap();
    assert!(png.len() > 500 && png.starts_with("iVBORw0KGgo"), "PNG signature in base64");
    let pp = dir.join("v.png");
    let r = ok(&mut a, json!({"cmd": "render_view", "path": pp.to_str().unwrap(), "highlight": {"faces": "top"}, "sketches": true}));
    assert!(r["png_base64"].is_null());
    assert!(std::fs::read(&pp).unwrap().starts_with(b"\x89PNG"));
    err(&mut a, json!({"cmd": "render_view", "view": "sideways"}));
    err(&mut a, json!({"cmd": "render_view", "width": 5}));
}

#[test]
fn gear_and_thread_commands() {
    let mut a = Automation::default();
    let r = ok(&mut a, json!({"cmd": "gear", "teeth": 20, "module": "2 mm"}));
    assert_eq!(r["gear"]["pitch_diameter"], 40.0);
    assert_eq!(r["gear"]["outside_diameter"], 44.0);
    assert_eq!(r["gear"]["root_diameter"], 35.0);
    assert_eq!(r["gear"]["keyway"]["width"], 2.0);
    let bad = a.execute(&json!({"cmd": "gear", "type": "planetary"}));
    assert_eq!(bad["ok"], false);
    for t in ["helical", "herringbone", "internal", "rack", "bevel", "worm", "worm_wheel"] {
        let r = a.execute(&json!({"cmd": "gear", "type": t, "position": [200, 0]}));
        assert_eq!(r["ok"], true, "{t}: {r}");
    }
    let mut b = Automation::default();
    ok(&mut b, json!({"cmd": "primitive", "shape": "cylinder", "radius": 3, "height": 16}));
    let r = ok(&mut b, json!({"cmd": "thread", "face": {"type": "cylinder"}, "length": "10 mm", "chamfer": true}));
    assert_eq!(r["thread"]["size"], "M6");
    assert_eq!(r["thread"]["pitch"], 1.0);
    assert_eq!(r["thread"]["internal"], false);
    let r = ok(&mut b, json!({"cmd": "describe_schema", "command": "thread"}));
    assert!(r.to_string().contains("cosmetic"));
}

#[test]
fn gear_options_commands() {
    let mut a = Automation::default();
    ok(&mut a, json!({"cmd": "gear", "teeth": 40, "spline": "6x23x26", "tip_relief": "0.02 mm", "tip_relief_type": "parabolic"}));
    ok(&mut a, json!({"cmd": "gear", "type": "bevel", "spiral_angle": "30 deg", "position": [120, 0]}));
    let bad = a.execute(&json!({"cmd": "gear", "spline": "9x9x9"}));
    assert_eq!(bad["ok"], false);
    let r = ok(&mut a, json!({"cmd": "describe_schema", "command": "gear"}));
    assert!(r.to_string().contains("spiral_angle"));
}
