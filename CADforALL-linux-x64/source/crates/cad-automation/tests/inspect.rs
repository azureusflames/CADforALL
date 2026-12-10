//! Print checks and section views through the protocol.
mod common;
use cad_automation::Automation;
use common::*;
use serde_json::{json, Value};

fn renders() -> std::path::PathBuf {
    let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/printcheck/renders");
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn t_shape() -> Automation {
    let mut a = Automation::default();
    ok(&mut a, json!({"cmd": "primitive", "shape": "box", "size": [10, 10, 20]}));
    ok(&mut a, json!({"cmd": "primitive", "shape": "box", "size": [40, 10, 5], "position": [0, 0, 20], "op": "add"}));
    a
}

fn body0(r: &Value) -> &Value {
    &r["bodies"][0]
}

#[test]
fn print_check_finds_t_overhangs() {
    let mut a = t_shape();
    let r = ok(&mut a, json!({"cmd": "print_check"}));
    let b = body0(&r);
    assert!((f(&b["overhang"]["support_area"]) - 300.0).abs() < 1e-3, "{b:#}");
    assert!((f(&b["overhang"]["bed_contact_area"]) - 100.0).abs() < 1e-3);
    assert!(!b["overhang"]["faces"].as_array().unwrap().is_empty());
    assert_eq!(b["watertight"], json!(true));
    assert!((f(&b["volume"]) - 4000.0).abs() < 1e-3);
    assert!((f(&b["filament_g"]) - 4.96).abs() < 1e-6);
    assert_eq!(r["printable"], json!(false));
    // upside down needs no support
    let r = ok(&mut a, json!({"cmd": "print_check", "build_direction": "-Z"}));
    assert!(f(&body0(&r)["overhang"]["support_area"]) < 1e-6);
    err(&mut a, json!({"cmd": "print_check", "overhang_angle": 95}));
}

#[test]
fn thin_walls_flagged() {
    let mut a = Automation::default();
    ok(&mut a, json!({"cmd": "primitive", "shape": "box", "size": [30, 20, 0.5]}));
    let r = ok(&mut a, json!({"cmd": "print_check"}));
    let t = &body0(&r)["thickness"];
    assert!((f(&t["min"]) - 0.5).abs() < 1e-9);
    assert_eq!(t["faces"].as_array().unwrap().len(), 2, "top and bottom are 0.5 mm apart: {t}");
    let mut a = Automation::default();
    ok(&mut a, json!({"cmd": "primitive", "shape": "box", "size": [30, 20, 2]}));
    let r = ok(&mut a, json!({"cmd": "print_check"}));
    assert!(body0(&r)["thickness"]["faces"].as_array().unwrap().is_empty());
    assert_eq!(r["printable"], json!(true), "{r:#}");
}

#[test]
fn orientation_lays_a_rod_down() {
    let mut a = Automation::default();
    ok(&mut a, json!({"cmd": "primitive", "shape": "box", "size": [10, 10, 80]}));
    let r = ok(&mut a, json!({"cmd": "suggest_orientation", "apply": 1}));
    let up = &r["candidates"][0]["build_direction"];
    assert!(f(&up[2]).abs() < 1e-6, "rod should lie down: {r:#}");
    assert_eq!(r["candidates"].as_array().unwrap().len(), 3);
    let bb = ok(&mut a, json!({"cmd": "bounding_box"}));
    let (lo, hi) = (&bb["min"], &bb["max"]);
    assert!((f(&hi[2]) - f(&lo[2]) - 10.0).abs() < 1e-6, "{bb}");
    assert!(f(&lo[2]).abs() < 1e-6, "rests on z = 0: {bb}");
}

#[test]
fn split_for_bed_makes_fitting_parts() {
    let mut a = Automation::default();
    ok(&mut a, json!({"cmd": "primitive", "shape": "box", "size": [500, 60, 30]}));
    let plan = ok(&mut a, json!({"cmd": "split_for_bed", "apply": false}));
    assert_eq!(plan["pieces"], json!(3));
    assert!(plan.get("feature").is_none());
    let r = ok(&mut a, json!({"cmd": "split_for_bed", "dowels": true}));
    let parts = r["parts"].as_array().unwrap();
    let pieces: Vec<_> = parts.iter().filter(|p| !p["name"].as_str().unwrap().starts_with("Dowel")).collect();
    assert_eq!(pieces.len(), 3, "{r:#}");
    assert!(parts.iter().all(|p| p["fits_bed"] == json!(true)));
    assert_eq!(parts.len() - pieces.len(), 4, "two dowels per cut");
    let r = ok(&mut a, json!({"cmd": "print_check"}));
    assert!(r["bodies"].as_array().unwrap().iter().all(|b| b["fits_bed"] == json!(true) && b["watertight"] == json!(true)));
    // fits already: nothing to do
    let mut b = Automation::default();
    ok(&mut b, json!({"cmd": "primitive", "shape": "box", "size": [50, 50, 50]}));
    let r = ok(&mut b, json!({"cmd": "split_for_bed"}));
    assert_eq!(r["fits"], json!(true));
}

#[test]
fn render_section_and_overlays() {
    let dir = renders();
    let mut a = Automation::default();
    // bracket: L with holes
    ok(&mut a, json!({"cmd": "create_sketch", "plane": "Front", "entities": [
        {"polyline": {"points": [[0,0],[60,0],[60,8],[8,8],[8,50],[0,50]], "closed": true}}]}));
    ok(&mut a, json!({"cmd": "extrude", "depth": "40 mm", "symmetric": true}));
    ok(&mut a, json!({"cmd": "primitive", "shape": "cylinder", "radius": 4, "height": 20, "position": [40, 0, -5], "op": "remove"}));
    let p = dir.join("bracket_section.png");
    let r = ok(&mut a, json!({"cmd": "render_view", "view": "iso", "path": p.to_str().unwrap(), "section": {"plane": "Front", "offset": "0 mm"}}));
    // cut through the hole axis: L profile area minus the hole strip (8 x 8)
    let l_area = 60.0 * 8.0 + 8.0 * 42.0;
    assert!((f(&r["section_area"]) - (l_area - 64.0)).abs() < 0.5, "{r}");
    let p = dir.join("bracket_box_section.png");
    ok(&mut a, json!({"cmd": "render_view", "view": "iso", "path": p.to_str().unwrap(), "section": {"planes": ["Front", {"plane": "Right", "offset": "30 mm"}], "mode": "cut_corner"}}));
    let p = dir.join("bracket_overhang.png");
    let r = ok(&mut a, json!({"cmd": "render_view", "view": "iso_bottom", "path": p.to_str().unwrap(), "overlay": "overhang"}));
    assert_eq!(r["legend"].as_array().unwrap().len(), 3);
    let p = dir.join("t_overhang.png");
    let mut t = t_shape();
    ok(&mut t, json!({"cmd": "render_view", "view": [1, -1, -0.6], "path": p.to_str().unwrap(), "overlay": {"type": "overhang", "overhang_angle": 45}}));
    // gear section
    let mut g = Automation::default();
    ok(&mut g, json!({"cmd": "gear", "type": "helical", "teeth": 18, "module": "2 mm", "bore": "10 mm"}));
    let p = dir.join("gear_section.png");
    let r = ok(&mut g, json!({"cmd": "render_view", "view": "iso", "path": p.to_str().unwrap(), "section": "Front"}));
    assert!(f(&r["section_area"]) > 100.0);
    let p = dir.join("gear_thickness.png");
    ok(&mut g, json!({"cmd": "render_view", "view": "iso", "path": p.to_str().unwrap(), "overlay": "thickness"}));
    err(&mut g, json!({"cmd": "render_view", "section": "Sideways"}));
    err(&mut g, json!({"cmd": "render_view", "overlay": "rainbow"}));
}
