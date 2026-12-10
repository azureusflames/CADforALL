//! Inspection icons: section view and print check.

use super::{Icon, Pen};

pub fn draw(p: &Pen, icon: Icon) -> bool {
    match icon {
        Icon::SectionView => {
            // a cube with its front-right corner cut away, cap in the accent colour
            let cap = [(0.5, 0.45), (0.82, 0.3), (0.82, 0.62), (0.5, 0.78)];
            p.closed(&[(0.18, 0.3), (0.5, 0.15), (0.82, 0.3), (0.5, 0.45), (0.18, 0.3)]);
            p.line(&[(0.18, 0.3), (0.18, 0.7), (0.5, 0.85), (0.5, 0.78)]);
            p.poly(&cap, p.fill_alpha());
            p.accent_line(&[cap[0], cap[1], cap[2], cap[3], cap[0]]);
            p.dashed((0.5, 0.45), (0.5, 0.78));
        }
        Icon::PrintCheck => {
            // print bed, a part with a red overhang underside, nozzle above
            p.line(&[(0.1, 0.85), (0.9, 0.85)]);
            p.closed(&[(0.35, 0.85), (0.35, 0.55), (0.75, 0.55), (0.75, 0.65), (0.5, 0.65), (0.5, 0.85)]);
            p.accent_line(&[(0.5, 0.65), (0.75, 0.65)]);
            p.closed(&[(0.48, 0.12), (0.62, 0.12), (0.58, 0.3), (0.52, 0.3)]);
            p.line(&[(0.55, 0.3), (0.55, 0.42)]);
        }
        _ => return false,
    }
    true
}
