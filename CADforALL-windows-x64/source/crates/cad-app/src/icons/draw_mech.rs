//! Mechanical element icons: gear and thread.

use super::{Icon, Pen};
use std::f32::consts::TAU;

/// Outline of a small spur gear: `n` trapezoidal teeth between radii.
fn gear_outline(n: usize, c: (f32, f32), r_root: f32, r_tip: f32) -> Vec<(f32, f32)> {
    let mut pts = Vec::new();
    let pitch = TAU / n as f32;
    for k in 0..n {
        let a = k as f32 * pitch;
        // root land, flank up, tip land, flank down (fractions of the pitch)
        for (f, r) in [(-0.5, r_root), (-0.22, r_root), (-0.12, r_tip), (0.12, r_tip), (0.22, r_root)] {
            let t = a + f * pitch;
            pts.push((c.0 + r * t.cos(), c.1 + r * t.sin()));
        }
    }
    pts
}

pub fn draw(p: &Pen, icon: Icon) -> bool {
    match icon {
        Icon::Gear => {
            let pts = gear_outline(8, (0.5, 0.5), 0.33, 0.46);
            p.poly(&pts, p.fill_alpha());
            p.closed(&pts);
            p.accent_circle((0.5, 0.5), 0.12);
        }
        Icon::Thread => {
            // A bolt shank with slanted thread crests.
            p.line(&[(0.32, 0.08), (0.32, 0.92)]);
            p.line(&[(0.68, 0.08), (0.68, 0.92)]);
            for i in 0..5 {
                let y = 0.18 + i as f32 * 0.16;
                p.accent_line(&[(0.26, y + 0.06), (0.74, y - 0.06)]);
            }
        }
        _ => return false,
    }
    true
}
