//! Colour conversions shared by the UI and the renderer.

use egui::{Color32, Rgba};

/// Linear-space premultiplied RGBA floats (what the GPU pipelines expect).
pub fn linear(c: Color32) -> [f32; 4] {
    let r = Rgba::from(c);
    [r.r(), r.g(), r.b(), r.a()]
}

/// Linear-space *unmultiplied* RGBA floats with an extra alpha factor.
pub fn linear_unmul(c: Color32, alpha_mul: f32) -> [f32; 4] {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    let lin = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    [lin(r), lin(g), lin(b), (a as f32 / 255.0) * alpha_mul]
}

/// Mix two colours in gamma space.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

/// Perceived luminance 0..1.
pub fn luminance(c: Color32) -> f32 {
    (0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32) / 255.0
}

/// Ensure `fill` differs visibly from `bg`: nudges lightness if too similar.
pub fn ensure_contrast(fill: Color32, bg: Color32, min_delta: f32) -> Color32 {
    let d = luminance(fill) - luminance(bg);
    if d.abs() >= min_delta {
        return fill;
    }
    let toward = if luminance(bg) > 0.5 { Color32::BLACK } else { Color32::WHITE };
    mix(fill, toward, (min_delta - d.abs()) * 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_is_enforced() {
        let bg = Color32::from_rgb(40, 40, 40);
        let f = ensure_contrast(Color32::from_rgb(42, 42, 42), bg, 0.08);
        assert!((luminance(f) - luminance(bg)).abs() >= 0.07);
    }

    #[test]
    fn linear_white_is_one() {
        assert_eq!(linear_unmul(Color32::WHITE, 1.0), [1.0, 1.0, 1.0, 1.0]);
    }
}
