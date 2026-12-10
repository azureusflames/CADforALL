//! View, pane and layout icons.

use super::{Icon, Pen};

/// Isometric cube with one face highlighted (0 = top, 1 = front, 2 = right, 3 = none).
fn cube(p: &Pen, face: u8) {
    let top = [(0.5, 0.08), (0.92, 0.3), (0.5, 0.52), (0.08, 0.3)];
    let front = [(0.08, 0.3), (0.5, 0.52), (0.5, 0.95), (0.08, 0.72)];
    let right = [(0.5, 0.52), (0.92, 0.3), (0.92, 0.72), (0.5, 0.95)];
    for (i, f) in [top, front, right].iter().enumerate() {
        let fill = if i as u8 == face { p.accent } else { egui::Color32::TRANSPARENT };
        p.poly(f, fill);
    }
}

fn magnifier(p: &Pen) {
    p.circle((0.42, 0.42), 0.3);
    p.line(&[(0.64, 0.64), (0.92, 0.92)]);
}

fn window(p: &Pen) {
    p.closed(&[(0.08, 0.12), (0.92, 0.12), (0.92, 0.88), (0.08, 0.88)]);
}

pub fn draw(p: &Pen, icon: Icon) -> bool {
    match icon {
        Icon::ViewTop => cube(p, 0),
        Icon::ViewFront => cube(p, 1),
        Icon::ViewRight => cube(p, 2),
        Icon::ViewIso => cube(p, 3),
        Icon::ViewBack | Icon::ViewLeft | Icon::ViewBottom => {
            cube(p, 3);
            let c = match icon {
                Icon::ViewBack => "B",
                Icon::ViewLeft => "L",
                _ => "U",
            };
            p.text((0.5, 0.55), c, 0.4);
        }
        Icon::NormalTo => {
            p.poly(&[(0.1, 0.65), (0.6, 0.65), (0.9, 0.9), (0.4, 0.9)], p.fill_alpha());
            p.arrow((0.5, 0.78), (0.5, 0.08));
        }
        Icon::ZoomFit => {
            for (a, b, c) in [((0.08, 0.3), (0.08, 0.08), (0.3, 0.08)), ((0.7, 0.08), (0.92, 0.08), (0.92, 0.3)), ((0.92, 0.7), (0.92, 0.92), (0.7, 0.92)), ((0.3, 0.92), (0.08, 0.92), (0.08, 0.7))] {
                p.line(&[a, b, c]);
            }
            p.poly(&[(0.3, 0.3), (0.7, 0.3), (0.7, 0.7), (0.3, 0.7)], p.fill_alpha());
        }
        Icon::ZoomIn => {
            magnifier(p);
            p.line(&[(0.27, 0.42), (0.57, 0.42)]);
            p.line(&[(0.42, 0.27), (0.42, 0.57)]);
        }
        Icon::ZoomOut => {
            magnifier(p);
            p.line(&[(0.27, 0.42), (0.57, 0.42)]);
        }
        Icon::Projection => {
            p.closed(&[(0.1, 0.25), (0.45, 0.25), (0.45, 0.75), (0.1, 0.75)]);
            p.closed(&[(0.6, 0.1), (0.95, 0.25), (0.95, 0.75), (0.6, 0.9)]);
        }
        Icon::Grid => {
            for t in [0.1, 0.37, 0.63, 0.9] {
                p.line(&[(t, 0.1), (t, 0.9)]);
                p.line(&[(0.1, t), (0.9, t)]);
            }
        }
        Icon::Plane => p.poly(&[(0.05, 0.7), (0.35, 0.25), (0.95, 0.25), (0.65, 0.7)], p.fill_alpha()),
        Icon::Edge => {
            cube(p, 3);
            p.accent_line(&[(0.5, 0.52), (0.5, 0.95)]);
        }
        Icon::Tree => {
            p.line(&[(0.2, 0.15), (0.2, 0.85)]);
            for y in [0.2, 0.5, 0.8] {
                p.line(&[(0.2, y), (0.4, y)]);
                p.closed(&[(0.45, y - 0.08), (0.9, y - 0.08), (0.9, y + 0.08), (0.45, y + 0.08)]);
            }
        }
        Icon::Properties => {
            window(p);
            for y in [0.35, 0.55, 0.75] {
                p.line(&[(0.2, y), (0.42, y)]);
                p.closed(&[(0.5, y - 0.07), (0.82, y - 0.07), (0.82, y + 0.07), (0.5, y + 0.07)]);
            }
        }
        Icon::Log => {
            window(p);
            for y in [0.32, 0.5, 0.68] {
                p.line(&[(0.2, y), (0.8, y)]);
            }
        }
        Icon::Toolbar => {
            window(p);
            p.poly(&[(0.08, 0.12), (0.92, 0.12), (0.92, 0.35), (0.08, 0.35)], p.fill_alpha());
        }
        Icon::StatusBar => {
            window(p);
            p.poly(&[(0.08, 0.7), (0.92, 0.7), (0.92, 0.88), (0.08, 0.88)], p.fill_alpha());
        }
        Icon::Tabs => {
            p.line(&[(0.05, 0.85), (0.95, 0.85)]);
            p.poly(&[(0.1, 0.85), (0.15, 0.5), (0.45, 0.5), (0.5, 0.85)], p.fill_alpha());
            p.line(&[(0.5, 0.85), (0.55, 0.55), (0.85, 0.55), (0.9, 0.85)]);
        }
        Icon::Layout => {
            window(p);
            p.line(&[(0.35, 0.12), (0.35, 0.88)]);
            p.line(&[(0.35, 0.6), (0.92, 0.6)]);
        }
        _ => return false,
    }
    true
}
