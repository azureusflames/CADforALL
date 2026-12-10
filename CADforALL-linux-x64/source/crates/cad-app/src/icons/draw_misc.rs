//! Tool, status and miscellaneous icons.

use super::{Icon, Pen};
use std::f32::consts::PI;

pub fn draw(p: &Pen, icon: Icon) -> bool {
    match icon {
        Icon::Measure => {
            p.closed(&[(0.05, 0.35), (0.95, 0.35), (0.95, 0.65), (0.05, 0.65)]);
            for (i, x) in [0.2, 0.35, 0.5, 0.65, 0.8].iter().enumerate() {
                let h = if i % 2 == 0 { 0.52 } else { 0.47 };
                p.line(&[(*x, 0.35), (*x, h)]);
            }
        }
        Icon::Mass => {
            p.closed(&[(0.15, 0.9), (0.3, 0.35), (0.7, 0.35), (0.85, 0.9)]);
            p.circle((0.5, 0.22), 0.12);
        }
        Icon::Settings => {
            for i in 0..8 {
                let a = i as f32 * PI / 4.0;
                p.line(&[(0.5 + 0.3 * a.cos(), 0.5 + 0.3 * a.sin()), (0.5 + 0.44 * a.cos(), 0.5 + 0.44 * a.sin())]);
            }
            p.circle((0.5, 0.5), 0.3);
            p.accent_circle((0.5, 0.5), 0.12);
        }
        Icon::Info => {
            p.circle((0.5, 0.5), 0.42);
            p.dot((0.5, 0.3), 0.06);
            p.line(&[(0.5, 0.45), (0.5, 0.75)]);
        }
        Icon::Warning => {
            p.closed(&[(0.5, 0.08), (0.95, 0.9), (0.05, 0.9)]);
            p.line(&[(0.5, 0.35), (0.5, 0.62)]);
            p.dot((0.5, 0.76), 0.05);
        }
        Icon::Error => {
            p.circle((0.5, 0.5), 0.42);
            p.line(&[(0.32, 0.32), (0.68, 0.68)]);
            p.line(&[(0.68, 0.32), (0.32, 0.68)]);
        }
        Icon::Eye | Icon::EyeOff => {
            p.arc((0.5, 0.95), 0.6, -0.8 * PI, -0.2 * PI);
            p.arc((0.5, 0.05), 0.6, 0.2 * PI, 0.8 * PI);
            p.accent_dot((0.5, 0.5), 0.13);
            if icon == Icon::EyeOff {
                p.line(&[(0.1, 0.9), (0.9, 0.1)]);
            }
        }
        Icon::Suppressed => {
            p.circle((0.5, 0.5), 0.4);
            p.line(&[(0.22, 0.78), (0.78, 0.22)]);
        }
        Icon::Plus => {
            p.line(&[(0.5, 0.15), (0.5, 0.85)]);
            p.line(&[(0.15, 0.5), (0.85, 0.5)]);
        }
        Icon::Rollback => {
            p.accent_line(&[(0.05, 0.5), (0.95, 0.5)]);
            p.line(&[(0.3, 0.3), (0.1, 0.5), (0.3, 0.7)]);
        }
        Icon::Flip => {
            p.arrow((0.3, 0.9), (0.3, 0.1));
            p.arrow((0.7, 0.1), (0.7, 0.9));
        }
        _ => return false,
    }
    true
}
