//! Helvetica metrics (shared by exporters for alignment).

/// Helvetica advance widths (1/1000 em) for ASCII 32..=126.
const WIDTHS: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, // ' '..'/'
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, // 0-9
    278, 278, 584, 584, 584, 556, 1015, // ':'..'@'
    667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, // A-Z
    278, 278, 278, 469, 556, 333, // '['..'`'
    556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500,
    500, 500, // a-z
    334, 260, 334, 584, // '{'..'~'
];

/// Helvetica cap height as a fraction of the font size.
pub const CAP_HEIGHT: f64 = 0.718;

fn char_width(c: char) -> u16 {
    match c {
        ' '..='~' => WIDTHS[c as usize - 32],
        '\u{d8}' => 778,
        '\u{b0}' => 400,
        '\u{b1}' => 584,
        _ => 556,
    }
}

/// Width in mm of `text` drawn with cap height `height` mm.
pub fn text_width(text: &str, height: f64) -> f64 {
    let size = height / CAP_HEIGHT;
    text.chars().map(|c| char_width(c) as f64).sum::<f64>() / 1000.0 * size
}

#[cfg(test)]
mod tests {
    #[test]
    fn width_table_aligned() {
        assert_eq!(super::char_width('A'), 667);
        assert_eq!(super::char_width('z'), 500);
        assert_eq!(super::char_width('~'), 584);
        assert_eq!(super::char_width('0'), 556);
    }
}
