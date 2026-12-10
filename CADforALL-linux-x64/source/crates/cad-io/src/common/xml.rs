//! Tiny XML helpers on top of quick-xml.

use quick_xml::events::BytesStart;
use std::collections::HashMap;

/// Escape text for attribute values / element content.
pub fn escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&apos;"),
            c if (c as u32) < 0x20 && !matches!(c, '\t' | '\n' | '\r') => {}
            c => o.push(c),
        }
    }
    o
}

/// Local (prefix-stripped) element name.
pub fn local_name(e: &BytesStart) -> String {
    let n = e.name();
    let s: &str = n.as_ref();
    s.rsplit(':').next().unwrap_or(s).to_string()
}

/// Attributes keyed by their full (possibly prefixed) name, plus by local name.
pub fn attrs(e: &BytesStart) -> HashMap<String, String> {
    let mut m = HashMap::new();
    for a in e.attributes().flatten() {
        let k: &str = a.key.as_ref();
        let v = a
            .normalized_value(quick_xml::XmlVersion::Implicit1_0)
            .map(|c| c.into_owned())
            .unwrap_or_else(|_| a.value.to_string());
        let local = k.rsplit(':').next().unwrap_or(k).to_string();
        m.entry(local).or_insert_with(|| v.clone());
        m.insert(k.to_string(), v);
    }
    m
}

/// Parse `#RRGGBB` / `#RRGGBBAA` into RGBA 0..1.
pub fn parse_hex_color(s: &str) -> Option<[f32; 4]> {
    let h = s.trim().strip_prefix('#')?;
    if !(h.len() == 6 || h.len() == 8) || !h.is_ascii() {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok().map(|b| b as f32 / 255.0);
    Some([byte(0)?, byte(2)?, byte(4)?, if h.len() == 8 { byte(6)? } else { 1.0 }])
}

pub fn hex_color(c: [f32; 4]) -> String {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02X}{:02X}{:02X}{:02X}", b(c[0]), b(c[1]), b(c[2]), b(c[3]))
}
