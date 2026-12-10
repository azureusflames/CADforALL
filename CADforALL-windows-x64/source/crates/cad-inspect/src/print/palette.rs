//! Overlay colours (sRGB) and legends, shared by the GUI and `render_view`.

use super::overhang::OverhangClass;

pub type Rgb = [u8; 3];

pub const OVERHANG: Rgb = [235, 90, 40];
pub const FLAT: Rgb = [200, 30, 120];
pub const BED: Rgb = [60, 120, 230];
pub const THIN: Rgb = [220, 30, 30];
pub const NEAR_THIN: Rgb = [245, 190, 40];
pub const SMALL: Rgb = [160, 60, 220];

/// Colour of an overhang class (`None` = keep the body colour).
pub fn overhang_color(c: OverhangClass) -> Option<Rgb> {
    match c {
        OverhangClass::Ok => None,
        OverhangClass::Bed => Some(BED),
        OverhangClass::Overhang => Some(OVERHANG),
        OverhangClass::Flat => Some(FLAT),
    }
}

/// Thin = below `min_wall`; near-thin = below 1.5 × `min_wall`.
pub fn thickness_color(t: f64, min_wall: f64) -> Option<Rgb> {
    if t < min_wall {
        Some(THIN)
    } else if t < min_wall * 1.5 {
        Some(NEAR_THIN)
    } else {
        None
    }
}

pub fn overhang_legend(angle_deg: f64) -> Vec<(Rgb, String)> {
    vec![
        (OVERHANG, format!("Overhang > {angle_deg:.0}° (needs support)")),
        (FLAT, "Flat underside (bridge / support)".into()),
        (BED, "On the build plate".into()),
    ]
}

pub fn thickness_legend(min_wall: f64) -> Vec<(Rgb, String)> {
    vec![(THIN, format!("Wall < {min_wall} mm")), (NEAR_THIN, format!("Wall < {} mm", min_wall * 1.5)), (SMALL, "Hole / pin too small".into())]
}
