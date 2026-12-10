//! Clickable navigation cube drawn in a corner of the viewport.

use super::camera::{Camera, StandardView};
use crate::theme::Theme;
use cad_core::DVec3;
use egui::{Align2, FontId, Pos2, Rect, Sense, Stroke, Ui};

type Face = (DVec3, &'static str, StandardView);

const FACES: [Face; 6] = [
    (DVec3::NEG_Y, "Front", StandardView::Front),
    (DVec3::Y, "Back", StandardView::Back),
    (DVec3::NEG_X, "Left", StandardView::Left),
    (DVec3::X, "Right", StandardView::Right),
    (DVec3::Z, "Top", StandardView::Top),
    (DVec3::NEG_Z, "Bottom", StandardView::Bottom),
];

/// Four corners of the unit cube face with outward normal `n`.
fn face_corners(n: DVec3) -> [DVec3; 4] {
    let u = if n.z.abs() > 0.5 { DVec3::X } else { DVec3::Z };
    let v = n.cross(u);
    [n - u - v, n + u - v, n + u + v, n - u + v]
}

fn inside(p: Pos2, poly: &[Pos2]) -> bool {
    let mut sign = 0.0f32;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let c = (b - a).x * (p - a).y - (b - a).y * (p - a).x;
        if c.abs() < 1e-6 {
            continue;
        }
        if sign == 0.0 {
            sign = c.signum();
        } else if c.signum() != sign {
            return false;
        }
    }
    true
}

/// Draws the cube; returns a view to switch to when clicked.
pub fn show(ui: &mut Ui, viewport: Rect, cam: &Camera, theme: &Theme) -> Option<StandardView> {
    let size = 96.0;
    let rect = Rect::from_min_size(Pos2::new(viewport.max.x - size - 12.0, viewport.min.y + 12.0), egui::vec2(size, size + 26.0));
    let resp = ui.interact(rect, ui.scope_id().with("view_cube"), Sense::click());
    let painter = ui.painter_at(rect.expand(2.0));
    let center = rect.min + egui::vec2(size / 2.0, size / 2.0);
    let scale = size as f64 * 0.26;
    let (r, u, f) = (cam.right(), cam.up(), cam.forward());
    let to_screen = |p: DVec3| center + egui::vec2((p.dot(r) * scale) as f32, (-p.dot(u) * scale) as f32);
    let mut faces: Vec<_> = FACES.iter().filter(|(n, _, _)| n.dot(-f) > 0.05).collect();
    faces.sort_by(|a, b| a.0.dot(-f).partial_cmp(&b.0.dot(-f)).unwrap());
    let hover = resp.hover_pos();
    let v = &theme.viewport;
    let mut clicked = None;
    // topmost (most facing) face drawn last; hit-test in reverse order
    let polys: Vec<(Vec<Pos2>, &Face)> = faces.iter().map(|fc| (face_corners(fc.0).iter().map(|p| to_screen(*p)).collect(), *fc)).collect();
    let hovered_idx = hover.and_then(|h| polys.iter().rposition(|(poly, _)| inside(h, poly)));
    for (i, (poly, (n, label, view))) in polys.iter().enumerate() {
        let fill = if Some(i) == hovered_idx { v.view_cube_hover } else { v.view_cube_face };
        painter.add(egui::Shape::convex_polygon(poly.clone(), fill, Stroke::new(1.0, theme.ui.border)));
        let facing = n.dot(-f) as f32;
        if facing > 0.35 {
            let c = to_screen(*n);
            let size = (13.0 * facing).max(9.0);
            painter.text(c, Align2::CENTER_CENTER, *label, FontId::proportional(size), v.view_cube_text);
        }
        if Some(i) == hovered_idx && resp.clicked() {
            clicked = Some(*view);
        }
    }
    // small axis triad at the cube's corner
    let o = to_screen(DVec3::new(-1.3, -1.3, -1.3));
    for (d, c) in [(DVec3::X, v.axis_x), (DVec3::Y, v.axis_y), (DVec3::Z, v.axis_z)] {
        painter.line_segment([o, o + (to_screen(d * 0.9) - center)], Stroke::new(2.0, c));
    }
    // iso / home button under the cube
    let home = Rect::from_center_size(Pos2::new(center.x, rect.max.y - 11.0), egui::vec2(44.0, 20.0));
    let hov = hover.is_some_and(|h| home.contains(h));
    painter.rect(home, 4.0, if hov { v.view_cube_hover } else { theme.ui.button_fill }, Stroke::new(1.0, theme.ui.button_stroke), egui::StrokeKind::Inside);
    painter.text(home.center(), Align2::CENTER_CENTER, "Iso", FontId::proportional(14.0), theme.ui.button_text);
    if hov && resp.clicked() {
        clicked = Some(StandardView::Iso);
    }
    resp.on_hover_text("Click a face to view it; Iso for isometric");
    clicked
}

/// Area occupied by the cube (to suppress viewport picking there).
pub fn area(viewport: Rect) -> Rect {
    Rect::from_min_size(Pos2::new(viewport.max.x - 96.0 - 12.0, viewport.min.y + 12.0), egui::vec2(96.0, 122.0))
}
