//! Standard-part (bolt) and Fit icons.

use super::{Icon, Pen};

pub fn draw(p: &Pen, icon: Icon) -> bool {
    match icon {
        Icon::StandardPart => {
            // hex head seen from the side + threaded shank
            p.closed(&[(0.22, 0.12), (0.78, 0.12), (0.78, 0.34), (0.22, 0.34)]);
            p.line(&[(0.41, 0.12), (0.41, 0.34)]);
            p.line(&[(0.59, 0.12), (0.59, 0.34)]);
            p.line(&[(0.38, 0.34), (0.38, 0.86), (0.62, 0.86), (0.62, 0.34)]);
            for i in 0..5 {
                let y = 0.44 + i as f32 * 0.09;
                p.accent_line(&[(0.38, y + 0.04), (0.62, y)]);
            }
        }
        Icon::Fit => {
            // a pin in a hole with the clearance gap marked
            p.circle((0.5, 0.5), 0.36);
            p.accent_circle((0.5, 0.5), 0.26);
            p.arrow((0.5, 0.5), (0.86, 0.5));
            p.line(&[(0.76, 0.42), (0.76, 0.58)]);
        }
        _ => return false,
    }
    true
}
