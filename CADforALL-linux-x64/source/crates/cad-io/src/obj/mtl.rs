//! MTL material colours (`newmtl`, `Kd`, `d`/`Tr`).

use std::collections::HashMap;
use std::fmt::Write;

pub fn parse_mtl(text: &str) -> HashMap<String, [f32; 4]> {
    let mut out = HashMap::new();
    let mut cur: Option<String> = None;
    for line in text.lines() {
        let mut it = line.split_whitespace();
        let nums = |it: std::str::SplitWhitespace| -> Vec<f32> { it.filter_map(|s| s.parse().ok()).collect() };
        match it.next() {
            Some("newmtl") => {
                let name = it.collect::<Vec<_>>().join(" ");
                out.insert(name.clone(), [0.8, 0.8, 0.8, 1.0]);
                cur = Some(name);
            }
            Some("Kd") => {
                let v = nums(it);
                if let (Some(c), 3..) = (cur.as_ref().and_then(|n| out.get_mut(n)), v.len()) {
                    c[..3].copy_from_slice(&v[..3]);
                }
            }
            Some(k @ ("d" | "Tr")) => {
                let v = nums(it);
                if let (Some(c), Some(&a)) = (cur.as_ref().and_then(|n| out.get_mut(n)), v.first()) {
                    c[3] = if k == "d" { a } else { 1.0 - a };
                }
            }
            _ => {}
        }
    }
    out
}

/// Write an MTL file for (name, colour) pairs.
pub fn write_mtl(materials: &[(String, [f32; 4])]) -> String {
    let mut s = String::from("# CADforALL materials\n");
    for (n, c) in materials {
        let _ = writeln!(s, "newmtl {n}\nKd {:.6} {:.6} {:.6}\nKa 0 0 0\nd {:.6}\nillum 1\n", c[0], c[1], c[2], c[3]);
    }
    s
}
