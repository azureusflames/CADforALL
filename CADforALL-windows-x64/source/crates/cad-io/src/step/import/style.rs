//! Colours from STYLED_ITEM presentation styles.

use crate::step::parser::{StepFile, Value};
use std::collections::HashMap;

fn named_colour(n: &str) -> Option<[f32; 4]> {
    Some(match n.to_ascii_lowercase().as_str() {
        "red" => [1.0, 0.0, 0.0, 1.0],
        "green" => [0.0, 1.0, 0.0, 1.0],
        "blue" => [0.0, 0.0, 1.0, 1.0],
        "yellow" => [1.0, 1.0, 0.0, 1.0],
        "magenta" => [1.0, 0.0, 1.0, 1.0],
        "cyan" => [0.0, 1.0, 1.0, 1.0],
        "black" => [0.0, 0.0, 0.0, 1.0],
        "white" => [1.0, 1.0, 1.0, 1.0],
        _ => return None,
    })
}

fn find_colour(f: &StepFile, v: &Value, depth: usize) -> Option<[f32; 4]> {
    if depth > 12 {
        return None;
    }
    let mut refs = Vec::new();
    v.refs(&mut refs);
    for r in refs {
        let Some(e) = f.get(r) else { continue };
        match e.kind() {
            "COLOUR_RGB" => {
                let c: Vec<f32> = e.args()[1..].iter().filter_map(|x| x.as_f64()).map(|x| x.clamp(0.0, 1.0) as f32).collect();
                if c.len() == 3 {
                    return Some([c[0], c[1], c[2], 1.0]);
                }
            }
            "DRAUGHTING_PRE_DEFINED_COLOUR" => {
                if let Some(c) = named_colour(e.name()) {
                    return Some(c);
                }
            }
            _ => {
                for a in e.parts.iter().flat_map(|p| p.1.iter()) {
                    if let Some(c) = find_colour(f, a, depth + 1) {
                        return Some(c);
                    }
                }
            }
        }
    }
    None
}

/// Styled item id → colour.
pub fn colours(f: &StepFile) -> HashMap<u64, [f32; 4]> {
    let mut out = HashMap::new();
    for kind in ["STYLED_ITEM", "OVER_RIDING_STYLED_ITEM"] {
        for e in f.of_kind(kind) {
            let (Some(styles), Some(item)) = (e.arg(1), e.arg(2).and_then(|v| v.as_ref_id())) else { continue };
            if let Some(c) = find_colour(f, styles, 0) {
                out.insert(item, c);
            }
        }
    }
    out
}

/// Colour of a solid: its own style, else the most common face colour.
pub fn body_colour(f: &StepFile, cols: &HashMap<u64, [f32; 4]>, solid: u64, faces: &[(u64, bool)]) -> Option<[f32; 4]> {
    if let Some(c) = cols.get(&solid) {
        return Some(*c);
    }
    if let Some(sh) = f.get(solid).and_then(|e| e.arg(1)).and_then(|v| v.as_ref_id()).and_then(|s| cols.get(&s)) {
        return Some(*sh);
    }
    let mut count: Vec<([f32; 4], usize)> = Vec::new();
    for (fid, _) in faces {
        if let Some(c) = cols.get(fid) {
            match count.iter_mut().find(|(k, _)| k == c) {
                Some(e) => e.1 += 1,
                None => count.push((*c, 1)),
            }
        }
    }
    count.into_iter().max_by_key(|e| e.1).map(|e| e.0)
}
