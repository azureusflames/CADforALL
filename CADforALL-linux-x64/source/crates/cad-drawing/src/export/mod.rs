//! Exporters for rendered sheets.

mod dxf;
mod pdf;
mod svg;

pub use dxf::to_dxf;
pub use pdf::to_pdf;
pub use svg::to_svg;

/// Format a coordinate compactly (4 decimals, trailing zeros trimmed).
pub(crate) fn num(v: f64) -> String {
    let s = format!("{:.4}", if v.abs() < 5e-5 { 0.0 } else { v });
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-" { "0".into() } else { s.to_string() }
}

#[cfg(test)]
mod tests {
    #[test]
    fn number_format() {
        assert_eq!(super::num(1.5), "1.5");
        assert_eq!(super::num(2.0), "2");
        assert_eq!(super::num(-0.00001), "0");
    }
}
