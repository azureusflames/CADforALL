//! Direct face edits and variable / corner fillets through the protocol;
//! writes renders to target/directedit/renders.
mod common;
use cad_automation::Automation;
use common::*;
use serde_json::json;

fn renders() -> std::path::PathBuf {
    let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/directedit/renders");
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn render(a: &mut Automation, name: &str) {
    let p = renders().join(name);
    ok(a, json!({"cmd": "render_view", "view": "iso", "path": p.to_str().unwrap()}));
}

#[test]
fn face_edit_commands() {
    let mut a = Automation::default();
    ok(&mut a, json!({"cmd": "primitive", "shape": "box", "size": [40, 30, 10]}));
    ok(&mut a, json!({"cmd": "primitive", "shape": "cylinder", "radius": 4, "height": 20, "position": [-8, 0, -5], "op": "remove"}));
    let v0 = total_volume(&mut a);
    ok(&mut a, json!({"cmd": "move_face", "faces": {"type": "cylinder"}, "translate": [16, 4, 0]}));
    let v1 = total_volume(&mut a);
    assert!((v1 - v0).abs() < 1e-4 * v0, "{v1} vs {v0}");
    render(&mut a, "moved_hole.png");
    ok(&mut a, json!({"cmd": "offset_face", "faces": "top", "distance": "5 mm"}));
    assert!((total_volume(&mut a) - v0 * 1.5).abs() < 1e-3 * v0);
    ok(&mut a, json!({"cmd": "draft", "faces": {"type": "plane", "normal": "+X"}, "neutral": "Top", "angle": "10 deg"}));
    ok(&mut a, json!({"cmd": "draft", "faces": {"type": "plane", "normal": "-X"}, "neutral": "Top", "angle": "10 deg"}));
    render(&mut a, "drafted_part.png");
    ok(&mut a, json!({"cmd": "delete_face", "faces": {"type": "cylinder"}}));
    let e = err(&mut a, json!({"cmd": "offset_face", "faces": "top", "distance": "-100 mm"}));
    assert!(e.to_string().contains("error") || e.is_object());
}

#[test]
fn fillet_corners_and_variable() {
    let mut a = Automation::default();
    ok(&mut a, json!({"cmd": "primitive", "shape": "box", "size": [30, 20, 15]}));
    ok(&mut a, json!({"cmd": "fillet", "edges": "all", "radius": "3 mm"}));
    render(&mut a, "box_all_edges_fillet.png");
    let mut b = Automation::default();
    ok(&mut b, json!({"cmd": "primitive", "shape": "box", "size": [40, 20, 15]}));
    ok(&mut b, json!({"cmd": "fillet", "edges": {"of_face": "top", "parallel_to": "X"}, "radius": "1 mm",
        "radius_points": [{"at": 0, "radius": "1 mm"}, {"at": 1, "radius": "6 mm"}], "smooth": true}));
    render(&mut b, "variable_fillet.png");
}
