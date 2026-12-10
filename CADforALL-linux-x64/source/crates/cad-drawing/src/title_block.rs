//! Title block fields. Everything is blank by default (no personal info).

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TitleBlock {
    pub title: String,
    pub part_number: String,
    pub material: String,
    /// Free text such as "1:2"; empty = derived from the first view's scale.
    pub scale: String,
    pub date: String,
    pub drawn_by: String,
    pub revision: String,
    pub sheet: String,
}

impl TitleBlock {
    /// (label, value) rows in display order.
    pub fn rows(&self, scale_fallback: &str) -> Vec<(&'static str, String)> {
        let scale = if self.scale.is_empty() { scale_fallback.to_string() } else { self.scale.clone() };
        vec![
            ("TITLE", self.title.clone()),
            ("PART NO.", self.part_number.clone()),
            ("MATERIAL", self.material.clone()),
            ("SCALE", scale),
            ("DATE", self.date.clone()),
            ("DRAWN", self.drawn_by.clone()),
            ("REV", self.revision.clone()),
            ("SHEET", self.sheet.clone()),
        ]
    }
}

/// Format a scale factor as "2:1" / "1:5" / "1:1".
pub fn format_scale(s: f64) -> String {
    if s <= 0.0 || !s.is_finite() {
        return "-".into();
    }
    let fmt = |v: f64| {
        if (v - v.round()).abs() < 1e-6 { format!("{}", v.round() as i64) } else { format!("{v:.2}") }
    };
    if s >= 1.0 { format!("{}:1", fmt(s)) } else { format!("1:{}", fmt(1.0 / s)) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn scales() {
        assert_eq!(super::format_scale(2.0), "2:1");
        assert_eq!(super::format_scale(0.2), "1:5");
        assert_eq!(super::format_scale(1.0), "1:1");
    }
}
