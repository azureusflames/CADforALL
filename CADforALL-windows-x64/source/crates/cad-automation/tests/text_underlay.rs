//! Sketch text (emboss / engrave), the engraved_label example, image underlays (ADR-031).
mod common;
use cad_automation::cli::run_script;
use cad_automation::Automation;
use common::*;
use serde_json::{json, Value};
use std::path::PathBuf;

fn letters_area(sk: &Value) -> f64 {
    // letters = regions that are not counters (fills_hole) of other letters
    sk["regions"].as_array().unwrap().iter().filter(|r| r["fills_hole"] != true).map(|r| f(&r["area"])).sum()
}

#[test]
fn engraved_label_example() {
    let mut a = Automation::default();
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/ai/engraved_label.json");
    let (resps, all_ok) = run_script(&mut a, &path, false).unwrap();
    assert!(all_ok, "{}", resps.iter().find(|r| r["ok"] != true).unwrap());
    let sk = ok(&mut a, json!({"cmd": "get_sketch", "sketch": "Label text"}));
    let text = &sk["entities"].as_array().unwrap().iter().find(|e| e["type"] == "text").unwrap().clone();
    assert_eq!(text["glyphs"], 9, "{text}");
    let area = letters_area(&sk);
    assert!(area > 100.0 && area < 400.0, "{area}");
    let v = total_volume(&mut a);
    let plate = 90.0 * 30.0 * 5.0;
    let removed = plate - v;
    assert!((removed - area * 1.0).abs() < 0.03 * area, "removed {removed}, letters area {area}");
    // parametric text height
    ok(&mut a, json!({"cmd": "set_variable", "name": "text_h", "value": "10 mm"}));
    let removed2 = plate - total_volume(&mut a);
    assert!(removed2 > removed * 1.4, "{removed2} vs {removed}");
}

#[test]
fn embossed_text_adds_letter_volume() {
    let mut a = Automation::default();
    ok(&mut a, json!({"cmd": "primitive", "shape": "box", "size": [60, 20, 4]}));
    let sk = ok(&mut a, json!({"cmd": "create_sketch", "plane": {"face": "top"},
        "entities": [{"text": {"text": "AB08", "position": [0, 0], "height": 10, "align": "center", "valign": "middle"}}]}));
    let regions = sk["regions"].as_array().unwrap();
    assert_eq!(regions.len(), 10, "4 letters + 6 counters");
    let area = letters_area(&sk);
    ok(&mut a, json!({"cmd": "extrude", "regions": "text", "depth": "2 mm"}));
    let added = total_volume(&mut a) - 60.0 * 20.0 * 4.0;
    assert!((added - 2.0 * area).abs() < 0.03 * 2.0 * area, "added {added}, expected {}", 2.0 * area);
}

#[test]
fn text_errors_are_helpful() {
    let mut a = Automation::default();
    let e = err(&mut a, json!({"cmd": "create_sketch", "entities": [{"text": {"text": "X", "position": [0, 0], "height": 5, "font": "/no/such.ttf"}}]}));
    assert!(e["message"].as_str().unwrap().contains("font"), "{e}");
    let e = err(&mut a, json!({"cmd": "create_sketch", "entities": [{"text": {"text": "X", "position": [0, 0], "height": 5, "align": "diagonal"}}]}));
    assert!(e["message"].as_str().unwrap().contains("align"));
}

fn png_file(dir: &std::path::Path) -> PathBuf {
    let p = dir.join("ref.png");
    let mut out = Vec::new();
    {
        let mut e = png::Encoder::new(&mut out, 40, 20);
        e.set_color(png::ColorType::Rgb);
        let mut w = e.write_header().unwrap();
        w.write_image_data(&vec![200u8; 40 * 20 * 3]).unwrap();
    }
    std::fs::write(&p, out).unwrap();
    p
}

#[test]
fn image_underlay_persists_and_calibrates() {
    let dir = tmp_dir("underlay");
    let img = png_file(&dir);
    let mut a = Automation::default();
    ok(&mut a, json!({"cmd": "create_sketch", "entities": [{"circle": {"center": [0, 0], "radius": 5}}]}));
    let r = ok(&mut a, json!({"cmd": "add_image_underlay", "path": img.to_string_lossy(), "width": 80,
        "calibrate": {"points": [[-40, 0], [0, 0]], "distance": 20}}));
    let size = &r["underlay"]["size"];
    assert!((f(&size[0]) - 40.0).abs() < 1e-6, "{r}");
    let file = dir.join("u.cadfa");
    ok(&mut a, json!({"cmd": "save", "path": file.to_string_lossy()}));
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("base64"), "picture embedded in the file");
    // undo works (compact snapshots) and redo restores the picture
    ok(&mut a, json!({"cmd": "undo"}));
    let sk = ok(&mut a, json!({"cmd": "get_sketch"}));
    assert!(sk.get("underlays").is_none());
    ok(&mut a, json!({"cmd": "redo"}));
    let mut b = Automation::default();
    ok(&mut b, json!({"cmd": "open", "path": file.to_string_lossy()}));
    let sk = ok(&mut b, json!({"cmd": "get_sketch"}));
    assert_eq!(sk["underlays"][0]["pixels"], json!([40, 20]));
    assert_eq!(sk["regions"].as_array().unwrap().len(), 1, "underlays are not geometry");
    let e = err(&mut b, json!({"cmd": "add_image_underlay", "base64": "aGVsbG8="}));
    assert!(e["message"].as_str().unwrap().contains("PNG"), "{e}");
}
