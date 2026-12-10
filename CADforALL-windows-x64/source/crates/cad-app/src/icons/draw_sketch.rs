//! Sketch tool and constraint icons.

use super::{Icon, Pen};
use std::f32::consts::PI;

pub fn draw(p: &Pen, icon: Icon) -> bool {
    match icon {
        Icon::Sketch => {
            p.poly(&[(0.05, 0.75), (0.3, 0.45), (0.95, 0.45), (0.7, 0.75)], p.fill_alpha());
            p.line(&[(0.45, 0.62), (0.85, 0.08)]);
            p.dot((0.45, 0.62), 0.05);
        }
        Icon::Line => {
            p.line(&[(0.15, 0.85), (0.85, 0.15)]);
            p.accent_dot((0.15, 0.85), 0.08);
            p.accent_dot((0.85, 0.15), 0.08);
        }
        Icon::Rectangle => {
            p.closed(&[(0.12, 0.25), (0.88, 0.25), (0.88, 0.75), (0.12, 0.75)]);
            p.accent_dot((0.12, 0.25), 0.07);
            p.accent_dot((0.88, 0.75), 0.07);
        }
        Icon::CenterRectangle => {
            p.closed(&[(0.12, 0.25), (0.88, 0.25), (0.88, 0.75), (0.12, 0.75)]);
            p.accent_dot((0.5, 0.5), 0.07);
            p.accent_dot((0.88, 0.75), 0.07);
        }
        Icon::Circle => {
            p.circle((0.5, 0.5), 0.38);
            p.accent_dot((0.5, 0.5), 0.07);
        }
        Icon::Arc => {
            p.arc((0.5, 0.65), 0.4, PI, 2.0 * PI);
            for c in [(0.1, 0.65), (0.5, 0.25), (0.9, 0.65)] {
                p.accent_dot(c, 0.07);
            }
        }
        Icon::TangentArc => {
            p.line(&[(0.05, 0.85), (0.45, 0.85)]);
            p.arc((0.45, 0.5), 0.35, 0.5 * PI, -0.5 * PI + 0.4);
            p.accent_dot((0.45, 0.85), 0.07);
        }
        Icon::Spline => {
            let pts: Vec<(f32, f32)> = (0..=20).map(|i| i as f32 / 20.0).map(|t| (0.1 + 0.8 * t, 0.5 - 0.3 * (t * 2.0 * PI).sin())).collect();
            p.line(&pts);
            p.accent_dot((0.1, 0.5), 0.06);
            p.accent_dot((0.9, 0.5), 0.06);
        }
        Icon::Point | Icon::Origin => {
            p.accent_dot((0.5, 0.5), 0.12);
            if icon == Icon::Origin {
                p.line(&[(0.5, 0.05), (0.5, 0.95)]);
                p.line(&[(0.05, 0.5), (0.95, 0.5)]);
            }
        }
        Icon::Slot => {
            p.arc((0.3, 0.5), 0.2, 0.5 * PI, 1.5 * PI);
            p.arc((0.7, 0.5), 0.2, -0.5 * PI, 0.5 * PI);
            p.line(&[(0.3, 0.3), (0.7, 0.3)]);
            p.line(&[(0.3, 0.7), (0.7, 0.7)]);
        }
        Icon::Polygon => {
            let pts: Vec<(f32, f32)> = (0..6).map(|i| i as f32 * PI / 3.0).map(|a| (0.5 + 0.4 * a.cos(), 0.5 + 0.4 * a.sin())).collect();
            p.closed(&pts);
        }
        Icon::Construction => {
            p.dashed((0.1, 0.9), (0.9, 0.1));
        }
        Icon::Trim => {
            p.line(&[(0.1, 0.5), (0.45, 0.5)]);
            p.dashed((0.55, 0.5), (0.9, 0.5));
            p.accent_line(&[(0.5, 0.1), (0.5, 0.9)]);
        }
        Icon::Extend => {
            p.line(&[(0.1, 0.5), (0.45, 0.5)]);
            p.accent_line(&[(0.85, 0.1), (0.85, 0.9)]);
            p.arrow((0.45, 0.5), (0.8, 0.5));
        }
        Icon::Offset => {
            p.arc((0.5, 0.9), 0.35, PI, 2.0 * PI);
            p.accent_arc((0.5, 0.9), 0.6, PI, 2.0 * PI);
        }
        Icon::Mirror => {
            p.dashed((0.5, 0.05), (0.5, 0.95));
            p.closed(&[(0.1, 0.3), (0.38, 0.5), (0.1, 0.7)]);
            p.poly(&[(0.9, 0.3), (0.9, 0.7), (0.62, 0.5)], p.fill_alpha());
        }
        Icon::Project => {
            p.poly(&[(0.05, 0.8), (0.3, 0.6), (0.95, 0.6), (0.7, 0.8)], p.fill_alpha());
            p.line(&[(0.3, 0.1), (0.7, 0.1)]);
            p.dashed((0.3, 0.1), (0.3, 0.68));
            p.dashed((0.7, 0.1), (0.7, 0.68));
        }
        Icon::Dimension => {
            p.line(&[(0.1, 0.2), (0.1, 0.8)]);
            p.line(&[(0.9, 0.2), (0.9, 0.8)]);
            p.arrow((0.5, 0.6), (0.12, 0.6));
            p.arrow((0.5, 0.6), (0.88, 0.6));
            p.text((0.5, 0.33), "10", 0.35);
        }
        Icon::Coincident => {
            p.line(&[(0.1, 0.8), (0.5, 0.5)]);
            p.line(&[(0.5, 0.5), (0.9, 0.75)]);
            p.accent_dot((0.5, 0.5), 0.1);
        }
        Icon::Horizontal => {
            p.line(&[(0.1, 0.5), (0.9, 0.5)]);
            p.text((0.5, 0.25), "H", 0.35);
        }
        Icon::Vertical => {
            p.line(&[(0.5, 0.1), (0.5, 0.9)]);
            p.text((0.25, 0.5), "V", 0.35);
        }
        Icon::Parallel => {
            p.line(&[(0.3, 0.9), (0.55, 0.1)]);
            p.line(&[(0.5, 0.9), (0.75, 0.1)]);
        }
        Icon::Perpendicular => {
            p.line(&[(0.15, 0.85), (0.85, 0.85)]);
            p.line(&[(0.5, 0.85), (0.5, 0.15)]);
            p.accent_line(&[(0.5, 0.65), (0.7, 0.65), (0.7, 0.85)]);
        }
        Icon::Tangent => {
            p.circle((0.5, 0.6), 0.3);
            p.accent_line(&[(0.05, 0.3), (0.95, 0.3)]);
        }
        Icon::Equal => {
            p.line(&[(0.2, 0.38), (0.8, 0.38)]);
            p.line(&[(0.2, 0.62), (0.8, 0.62)]);
        }
        Icon::Midpoint => {
            p.line(&[(0.1, 0.7), (0.9, 0.7)]);
            p.accent_dot((0.5, 0.7), 0.09);
            p.line(&[(0.5, 0.15), (0.5, 0.55)]);
        }
        Icon::Concentric => {
            p.circle((0.5, 0.5), 0.4);
            p.circle((0.5, 0.5), 0.2);
            p.accent_dot((0.5, 0.5), 0.05);
        }
        Icon::Symmetric => {
            p.dashed((0.5, 0.05), (0.5, 0.95));
            p.accent_dot((0.2, 0.5), 0.08);
            p.accent_dot((0.8, 0.5), 0.08);
        }
        Icon::Fix => {
            p.accent_circle((0.5, 0.35), 0.18);
            p.line(&[(0.5, 0.53), (0.5, 0.95)]);
            p.line(&[(0.25, 0.95), (0.75, 0.95)]);
        }
        _ => return false,
    }
    true
}
