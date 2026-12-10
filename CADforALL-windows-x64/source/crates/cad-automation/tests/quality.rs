//! Output fineness (ADR-025): `set_resolution`, mesh export quality, exact STEP.
mod common;
use cad_automation::Automation;
use common::*;
use serde_json::json;

fn sphere_doc() -> Automation {
    let mut a = Automation::default();
    ok(&mut a, json!({"cmd": "primitive", "shape": "sphere", "radius": 25}));
    a
}

#[test]
fn set_resolution_presets() {
    let mut a = sphere_doc();
    assert_eq!(ok(&mut a, json!({"cmd": "info"}))["resolution"]["preset"], json!("fine"));
    let coarse = ok(&mut a, json!({"cmd": "set_resolution", "preset": "coarse"}))["triangles"].as_u64().unwrap();
    let ultra = ok(&mut a, json!({"cmd": "set_resolution", "preset": "ultra"}))["triangles"].as_u64().unwrap();
    assert!(ultra > 10 * coarse, "{ultra} vs {coarse}");
    let r = ok(&mut a, json!({"cmd": "set_resolution", "chord_tol": 0.005}));
    assert_eq!(r["resolution"]["preset"], json!("custom"));
    err(&mut a, json!({"cmd": "set_resolution", "preset": "silky"}));
    err(&mut a, json!({"cmd": "set_resolution", "chord_tol": -1}));
    ok(&mut a, json!({"cmd": "undo"}));
    assert_eq!(ok(&mut a, json!({"cmd": "info"}))["resolution"]["preset"], json!("ultra"));
}

#[test]
fn export_quality_and_exact_step() {
    let mut a = sphere_doc();
    let dir = tmp_dir("quality");
    let p = |n: &str| dir.join(n).to_str().unwrap().to_string();
    let model = ok(&mut a, json!({"cmd": "export", "path": p("m.stl"), "quality": "model"}));
    let fine = ok(&mut a, json!({"cmd": "export", "path": p("f.stl")}));
    let ultra = ok(&mut a, json!({"cmd": "export", "path": p("u.stl"), "quality": "ultra"}));
    let custom = ok(&mut a, json!({"cmd": "export", "path": p("c.3mf"), "chord_tol": 0.0005}));
    let t = |v: &serde_json::Value| v["triangles"].as_u64().unwrap();
    assert!(t(&model) < t(&fine) && t(&fine) < t(&ultra) && t(&ultra) < t(&custom));
    assert_eq!(fine["quality"], json!("Print (fine) (0.003 mm, 15°)"));
    assert!(ultra["watertight"].as_bool().unwrap());
    assert_eq!(ultra["bytes"].as_u64().unwrap(), 84 + 50 * t(&ultra));
    err(&mut a, json!({"cmd": "export", "path": p("x.stl"), "quality": "superb"}));
    // The document was not changed by the export regenerations.
    assert_eq!(ok(&mut a, json!({"cmd": "info"}))["can_undo"], json!(true));
    let s = ok(&mut a, json!({"cmd": "export", "path": p("s.step")}));
    assert_eq!(s["exact_step"], json!(true));
    assert_eq!(s["exact_faces"], json!(1));
    let text = std::fs::read_to_string(p("s.step")).unwrap();
    assert_eq!(text.matches("SPHERICAL_SURFACE(").count(), 1);
}
