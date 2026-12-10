//! Text and image-underlay icons (ADR-031).

use super::{Icon, Pen};

pub fn draw(p: &Pen, icon: Icon) -> bool {
    match icon {
        Icon::Text => {
            // a serif "T" with an accent baseline
            p.line(&[(0.2, 0.18), (0.8, 0.18)]);
            p.line(&[(0.2, 0.18), (0.2, 0.28)]);
            p.line(&[(0.8, 0.18), (0.8, 0.28)]);
            p.line(&[(0.5, 0.18), (0.5, 0.8)]);
            p.line(&[(0.38, 0.8), (0.62, 0.8)]);
            p.accent_line(&[(0.12, 0.9), (0.88, 0.9)]);
        }
        Icon::Image => {
            // picture frame with a mountain and a sun
            p.closed(&[(0.12, 0.2), (0.88, 0.2), (0.88, 0.8), (0.12, 0.8)]);
            p.line(&[(0.12, 0.72), (0.38, 0.45), (0.55, 0.62), (0.68, 0.5), (0.88, 0.7)]);
            p.accent_dot((0.68, 0.34), 0.07);
        }
        _ => return false,
    }
    true
}
