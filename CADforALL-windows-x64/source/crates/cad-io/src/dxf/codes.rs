//! Group-code tokenizer.

use crate::{IoError, Result};

/// One entity/table record: its type name and the following pairs.
#[derive(Debug, Default, Clone)]
pub struct Rec {
    pub kind: String,
    pub pairs: Vec<(i32, String)>,
}

impl Rec {
    pub fn str(&self, code: i32) -> Option<&str> {
        self.pairs.iter().find(|p| p.0 == code).map(|p| p.1.as_str())
    }
    pub fn f(&self, code: i32) -> Option<f64> {
        self.str(code).and_then(|s| s.trim().parse().ok()).filter(|v: &f64| v.is_finite())
    }
    pub fn fd(&self, code: i32, d: f64) -> f64 {
        self.f(code).unwrap_or(d)
    }
    pub fn i(&self, code: i32) -> Option<i64> {
        self.str(code).and_then(|s| s.trim().parse::<f64>().ok()).map(|v| v as i64)
    }
    pub fn all_f(&self, code: i32) -> Vec<f64> {
        self.pairs.iter().filter(|p| p.0 == code).filter_map(|p| p.1.trim().parse().ok()).collect()
    }
}

/// Split DXF text into (code, value) pairs.
pub fn pairs(text: &str) -> Result<Vec<(i32, String)>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = text.split('\n');
    let mut out = Vec::new();
    while let Some(c) = lines.next() {
        let c = c.trim_matches([' ', '\t', '\r']);
        if c.is_empty() {
            continue;
        }
        let code: i32 = c.parse().map_err(|_| IoError::parse("DXF", format!("bad group code '{c}' near pair {}", out.len())))?;
        let Some(v) = lines.next() else { break };
        let v = v.trim_end_matches('\r');
        let v = if (0..=9).contains(&code) || code == 100 { v.trim_start_matches(' ') } else { v.trim() };
        let is_eof = code == 0 && v.eq_ignore_ascii_case("EOF");
        out.push((code, v.to_string()));
        if is_eof {
            break;
        }
    }
    Ok(out)
}

/// Group pairs into records starting at each code-0 pair.
pub fn records(pairs: Vec<(i32, String)>) -> Vec<Rec> {
    let mut out: Vec<Rec> = Vec::new();
    for (c, v) in pairs {
        if c == 0 {
            out.push(Rec { kind: v.trim().to_ascii_uppercase(), pairs: Vec::new() });
        } else if let Some(r) = out.last_mut() {
            r.pairs.push((c, v));
        }
    }
    out
}
