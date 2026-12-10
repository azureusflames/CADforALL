//! The example scripts in examples/ai/ run cleanly and produce the expected volumes.
mod common;
use cad_automation::cli::run_script;
use cad_automation::Automation;
use common::*;
use std::f64::consts::PI;
use std::path::PathBuf;

fn script(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/ai").join(name)
}

fn run(name: &str) -> Automation {
    let mut a = Automation::default();
    let (resps, all_ok) = run_script(&mut a, &script(name), false).expect("script readable");
    assert!(all_ok, "{name}: {}", resps.iter().find(|r| r["ok"] != true).unwrap());
    a
}

fn close(v: f64, expect: f64, rel: f64) {
    assert!((v - expect).abs() <= expect * rel, "volume {v}, expected {expect}");
}

#[test]
fn plate_with_holes() {
    let mut a = run("plate_with_holes.json");
    let chamfer = 0.5 * 1.0 * 1.0 * 2.0 * (80.0 + 50.0);
    close(total_volume(&mut a), 80.0 * 50.0 * 10.0 - 4.0 * PI * 16.0 * 10.0 - chamfer, 0.005);
    let sk = ok(&mut a, serde_json::json!({"cmd": "get_sketch", "sketch": "Plate sketch"}));
    assert_eq!(sk["status"]["fully_constrained"], true, "{}", sk["status"]);
    // parametric: widening the plate keeps the holes at the corners
    ok(&mut a, serde_json::json!({"cmd": "set_variable", "name": "width", "value": "100 mm"}));
    close(total_volume(&mut a), 100.0 * 50.0 * 10.0 - 4.0 * PI * 16.0 * 10.0 - 0.5 * 2.0 * (100.0 + 50.0), 0.005);
}

#[test]
fn revolved_knob() {
    let mut a = run("revolved_knob.json");
    let body = PI * (400.0 * 8.0 + 4.0 / 3.0 * (400.0 + 320.0 + 256.0) + 144.0 * 13.0);
    close(total_volume(&mut a), body - PI * 9.0 * 15.0, 0.01);
}

#[test]
fn bracket_with_fillets() {
    let mut a = run("bracket_with_fillets.json");
    let l = (60.0 * 8.0 + 8.0 * 42.0) * 40.0;
    let holes = 2.0 * PI * 9.0 * 8.0 + PI * 16.0 * 8.0;
    let inner = (25.0 - PI * 25.0 / 4.0) * 40.0;
    let outer = (100.0 - PI * 100.0 / 4.0) * 40.0;
    close(total_volume(&mut a), l - holes + inner - outer, 0.01);
}

#[test]
fn gear_pair_meshes_without_interference() {
    let mut a = run("gear_pair.json");
    let bodies = a.session.result(a.session.doc.studios[0].id).unwrap().bodies.clone();
    assert_eq!(bodies.len(), 2);
    let (b1, b2) = (bodies[0].solid.bbox(), bodies[1].solid.bbox());
    // Pitch radii 18 and 36 → centre distance 54; outside radii 20 and 38.
    assert!((b1.max.x - 20.0).abs() < 0.05, "{b1:?}");
    assert!(((b2.min.x + b2.max.x) / 2.0 - 54.0).abs() < 0.05, "{b2:?}");
    assert!(b1.max.x > b2.min.x, "teeth overlap radially (they mesh)");
    // Teeth interleave: no shared material.
    let inter = cad_kernel::boolean(&bodies[0].solid, &bodies[1].solid, cad_kernel::BoolOp::Intersection);
    let v = inter.map(|s| s.volume()).unwrap_or(0.0);
    assert!(v < 0.5, "interference volume {v}");
    // Parametric: more teeth on the wheel moves it out.
    ok(&mut a, serde_json::json!({"cmd": "set_variable", "name": "z2", "value": "40"}));
    let bodies = a.session.result(a.session.doc.studios[0].id).unwrap().bodies.clone();
    let b2 = bodies[1].solid.bbox();
    assert!(((b2.min.x + b2.max.x) / 2.0 - 58.0).abs() < 0.05, "{b2:?}");
    let inter = cad_kernel::boolean(&bodies[0].solid, &bodies[1].solid, cad_kernel::BoolOp::Intersection);
    assert!(inter.map(|s| s.volume()).unwrap_or(0.0) < 0.5);
}

#[test]
fn worm_pair_meshes_without_interference() {
    let mut a = run("worm_pair.json");
    let bodies = a.session.result(a.session.doc.studios[0].id).unwrap().bodies.clone();
    assert_eq!(bodies.len(), 2);
    let inter = cad_kernel::boolean(&bodies[0].solid, &bodies[1].solid, cad_kernel::BoolOp::Intersection);
    let v = inter.map(|s| s.volume()).unwrap_or(0.0);
    assert!(v < 0.05, "interference volume {v}");
    // The returned mate placement matches the script's expression.
    let r = ok(&mut a, serde_json::json!({"cmd": "gear", "type": "worm_wheel", "teeth": 30, "face_width": "12 mm", "worm_length": "36 mm", "position": [0, 200]}));
    let rot = r["gear"]["mate_worm"]["rotation_deg"].as_f64().unwrap();
    assert!((rot - (-57.29577951 * 36.0 / 2.0 - 180.0)).abs() < 1e-3, "{rot}");
    assert_eq!(r["gear"]["mate_worm"]["position"][0], 40.0);
}

#[test]
fn plate_with_hole_patterns() {
    let mut a = run("plate_with_hole_patterns.json");
    let cyl = |d: f64, h: f64| PI * d * d / 4.0 * h;
    let cbore = cyl(11.0, 6.5) + cyl(6.6, 5.5);
    let hc = 6.2 - 3.3;
    let csink = PI * hc / 3.0 * (6.2f64.powi(2) + 6.2 * 3.3 + 3.3f64.powi(2)) + cyl(6.6, 12.0 - hc);
    let tapped = cyl(6.8, 10.0) + cyl(6.8, 3.4 / 59f64.to_radians().tan()) / 3.0;
    let expect = 120.0 * 60.0 * 12.0 - 2.0 * cyl(5.5, 12.0) - 2.0 * cbore - 2.0 * csink - tapped - 2.0 * cyl(4.3, 12.0);
    close(total_volume(&mut a), expect, 0.003);
    let res = a.session.result(a.session.doc.studios[0].id).unwrap();
    assert_eq!(res.holes.len(), 5);
    assert_eq!(res.cosmetic_threads.len(), 1);
    let callouts: Vec<String> = res.holes.iter().map(|h| h.callout(true)).collect();
    assert_eq!(callouts[1], "2X ⌀6.6 THRU, ⌴ ⌀11 ↧ 6.5");
    assert_eq!(callouts[3], "⌀6.8 ↧ 10, M8x1.25 - 6H ↧ 8");
    assert!(callouts[4].starts_with("2X ⌀4.3 THRU"), "{}", callouts[4]);
}
