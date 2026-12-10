//! Part feature icons.

use super::{Icon, Pen};
use std::f32::consts::PI;

fn block(p: &Pen, h: f32) {
    let top = 0.55 - h;
    p.poly(&[(0.1, 0.75), (0.6, 0.75), (0.9, 0.55), (0.4, 0.55)], p.fill_alpha());
    p.line(&[(0.1, 0.75), (0.1, 0.75 - h)]);
    p.line(&[(0.6, 0.75), (0.6, 0.75 - h)]);
    p.line(&[(0.9, 0.55), (0.9, top)]);
    p.closed(&[(0.1, 0.75 - h), (0.6, 0.75 - h), (0.9, top), (0.4, top)]);
}

pub fn draw(p: &Pen, icon: Icon) -> bool {
    match icon {
        Icon::Extrude => {
            block(p, 0.35);
            p.accent_line(&[(0.5, 0.2), (0.5, 0.02)]);
        }
        Icon::Revolve => {
            p.dashed((0.15, 0.05), (0.15, 0.95));
            p.closed(&[(0.3, 0.25), (0.6, 0.25), (0.6, 0.75), (0.3, 0.75)]);
            p.accent_arc((0.15, 0.5), 0.75, -0.35 * PI, 0.35 * PI);
        }
        Icon::Sweep => {
            p.arc((0.1, 0.9), 0.7, -0.5 * PI, 0.0);
            p.accent_circle((0.1, 0.2), 0.1);
            p.accent_circle((0.8, 0.9), 0.08);
        }
        Icon::Loft => {
            p.closed(&[(0.15, 0.75), (0.85, 0.75), (0.85, 0.9), (0.15, 0.9)]);
            p.accent_circle((0.5, 0.2), 0.12);
            p.line(&[(0.15, 0.75), (0.38, 0.2)]);
            p.line(&[(0.85, 0.75), (0.62, 0.2)]);
        }
        Icon::Fillet => {
            p.line(&[(0.15, 0.1), (0.15, 0.5)]);
            p.accent_arc((0.5, 0.5), 0.35, PI, 0.5 * PI);
            p.line(&[(0.5, 0.85), (0.9, 0.85)]);
        }
        Icon::Chamfer => {
            p.line(&[(0.15, 0.1), (0.15, 0.5)]);
            p.accent_line(&[(0.15, 0.5), (0.5, 0.85)]);
            p.line(&[(0.5, 0.85), (0.9, 0.85)]);
        }
        Icon::Shell => {
            p.closed(&[(0.1, 0.2), (0.9, 0.2), (0.9, 0.9), (0.1, 0.9)]);
            p.poly(&[(0.22, 0.2), (0.78, 0.2), (0.78, 0.78), (0.22, 0.78)], p.fill_alpha());
        }
        Icon::Hole => {
            block(p, 0.2);
            p.accent_circle((0.5, 0.45), 0.1);
        }
        Icon::Draft => {
            p.closed(&[(0.25, 0.15), (0.75, 0.15), (0.9, 0.9), (0.1, 0.9)]);
            p.dashed((0.25, 0.15), (0.25, 0.9));
        }
        Icon::LinearPattern => {
            for x in [0.2, 0.5, 0.8] {
                p.closed(&[(x - 0.1, 0.4), (x + 0.1, 0.4), (x + 0.1, 0.6), (x - 0.1, 0.6)]);
            }
            p.arrow((0.1, 0.85), (0.9, 0.85));
        }
        Icon::CircularPattern => {
            for i in 0..6 {
                let a = i as f32 * PI / 3.0;
                p.accent_dot((0.5 + 0.35 * a.cos(), 0.5 + 0.35 * a.sin()), 0.07);
            }
            p.circle((0.5, 0.5), 0.1);
        }
        Icon::Boolean => {
            p.circle((0.38, 0.5), 0.27);
            p.accent_circle((0.62, 0.5), 0.27);
        }
        Icon::Split => {
            block(p, 0.35);
            p.accent_line(&[(0.02, 0.45), (0.98, 0.45)]);
        }
        Icon::Body => block(p, 0.35),
        Icon::Feature => {
            block(p, 0.25);
        }
        Icon::PartStudio => {
            block(p, 0.3);
        }
        Icon::Assembly => {
            p.closed(&[(0.08, 0.5), (0.45, 0.5), (0.45, 0.9), (0.08, 0.9)]);
            p.poly(&[(0.4, 0.15), (0.9, 0.15), (0.9, 0.6), (0.4, 0.6)], p.fill_alpha());
        }
        Icon::Drawing => {
            p.closed(&[(0.05, 0.15), (0.95, 0.15), (0.95, 0.85), (0.05, 0.85)]);
            p.closed(&[(0.15, 0.3), (0.45, 0.3), (0.45, 0.6), (0.15, 0.6)]);
            p.line(&[(0.6, 0.7), (0.9, 0.7)]);
            p.line(&[(0.6, 0.6), (0.9, 0.6)]);
        }
        _ => return false,
    }
    true
}
