//! Face/edge selectors on a stepped block with a hole.
mod common;
use cad_automation::Automation;
use common::*;
use serde_json::{json, Value};

/// 40x30x10 block (centred in XY) with a 10x30x10 step on top at x>10 and a d=6 hole.
fn stepped() -> Automation {
    let mut a = Automation::default();
    ok(&mut a, json!({"cmd": "primitive", "shape": "box", "size": [40, 30, 10]}));
    ok(&mut a, json!({"cmd": "primitive", "shape": "box", "size": [10, 30, 10], "position": [15, 0, 10]}));
    ok(&mut a, json!({"cmd": "create_sketch", "plane": "Top", "entities": [{"circle": {"center": [-10, 0], "diameter": 6}}]}));
    ok(&mut a, json!({"cmd": "extrude", "op": "remove", "through_all": true}));
    a
}

fn faces(a: &mut Automation, sel: Value) -> Vec<Value> {
    ok(a, json!({"cmd": "list_faces", "select": sel}))["faces"].as_array().unwrap().clone()
}

fn edges(a: &mut Automation, sel: Value) -> Vec<Value> {
    ok(a, json!({"cmd": "list_edges", "select": sel}))["edges"].as_array().unwrap().clone()
}

#[test]
fn face_selectors() {
    let mut a = stepped();
    let top = faces(&mut a, json!("top"));
    assert_eq!(top.len(), 1);
    assert_eq!(top[0]["centroid"][2], json!(20.0));
    let ups = faces(&mut a, json!({"type": "plane", "normal": "+Z"}));
    assert_eq!(ups.len(), 2, "lower top + step top");
    let lower = faces(&mut a, json!({"normal": "+Z", "extreme": "min"}));
    assert_eq!(lower[0]["centroid"][2], json!(10.0));
    let big = faces(&mut a, json!({"normal": "+Z", "largest": true}));
    assert_eq!(big.len(), 1);
    assert_eq!(big[0]["centroid"][2], json!(10.0));
    let cyl = faces(&mut a, json!({"type": "cylinder", "radius": "3 mm"}));
    assert_eq!(cyl.len(), 1);
    assert_eq!(cyl[0]["radius"], json!(3.0));
    assert_eq!(faces(&mut a, json!({"type": "cylinder", "radius": 5})).len(), 0);
    let near = faces(&mut a, json!({"near": [20, 0, 15]}));
    assert_eq!(near.len(), 1);
    assert_eq!(near[0]["normal"], json!([1.0, 0.0, 0.0]));
    let union = faces(&mut a, json!(["top", "bottom"]));
    assert_eq!(union.len(), 2);
    let or = faces(&mut a, json!({"or": ["top", "bottom"], "normal": "-Z"}));
    assert_eq!(or.len(), 1);
    // by id round-trip, by creating feature, by role
    let id = top[0]["id"].clone();
    assert_eq!(faces(&mut a, id.clone())[0]["id"], id);
    assert!(!faces(&mut a, json!({"created_by": "Primitive 2"})).is_empty());
    assert!(faces(&mut a, json!({"role": "side", "type": "cylinder"})).len() == 1);
    for bad in [json!("upwards"), json!({"normal": "+W"}), json!({"extreme": "most"}), json!({"wat": 1}), json!(5), json!("face:1:zz")] {
        err(&mut a, json!({"cmd": "list_faces", "select": bad}));
    }
    // exactly-one selectors give a helpful ambiguity error
    let e = err(&mut a, json!({"cmd": "create_sketch", "plane": {"face": {"normal": "+Z"}}, "entities": []}));
    assert!(e["message"].as_str().unwrap().contains("matches 2"), "{e}");
}

#[test]
fn edge_selectors() {
    let mut a = stepped();
    let top_edges = edges(&mut a, json!({"of_face": "top"}));
    assert_eq!(top_edges.len(), 4);
    let circles = edges(&mut a, json!({"type": "circle"}));
    assert_eq!(circles.len(), 2);
    assert_eq!(edges(&mut a, json!({"type": "circle", "radius": "3 mm", "extreme": "max"})).len(), 1);
    assert_eq!(edges(&mut a, json!({"axis": "Z"})).len(), 2);
    let vertical = edges(&mut a, json!({"parallel_to": "Z"}));
    assert!(vertical.iter().all(|e| e["type"] == "line"));
    assert!(vertical.len() >= 6, "{}", vertical.len());
    let horiz = edges(&mut a, json!({"perpendicular_to": "Z", "type": "line"}));
    assert!(!horiz.is_empty() && horiz.iter().all(|e| e["direction"][2] == json!(0.0)));
    let between = edges(&mut a, json!({"between": ["top", {"normal": "+X", "extreme": "max"}]}));
    assert_eq!(between.len(), 1);
    assert_eq!(between[0]["length"], json!(30.0));
    let near = edges(&mut a, json!({"near": [-20, -15, 5]}));
    assert_eq!(near.len(), 1);
    assert_eq!(near[0]["direction"].as_array().unwrap()[2].as_f64().unwrap().abs(), 1.0);
    assert_eq!(edges(&mut a, json!({"length": "40 mm"})).len(), 2, "only the bottom long edges are 40 mm (the step splits the top ones)");
    let id = top_edges[0]["id"].clone();
    assert_eq!(edges(&mut a, id.clone())[0]["id"], id);
    assert!(!edges(&mut a, json!({"created_by": "Primitive 1", "type": "line"})).is_empty());
    for bad in [json!("edgy"), json!({"parallel_to": 3}), json!({"between": ["top"]}), json!({"type": 1})] {
        err(&mut a, json!({"cmd": "list_edges", "select": bad}));
    }
    // used by features: chamfer the step's top edges only
    let before = total_volume(&mut a);
    ok(&mut a, json!({"cmd": "chamfer", "edges": {"of_face": "top", "parallel_to": "Y"}, "distance": "1 mm"}));
    let after = total_volume(&mut a);
    assert!((before - after - 2.0 * 0.5 * 30.0).abs() < 0.5, "{before} -> {after}");
}
