//! Sketch text (ADR-031): picking, the Text tool, and the text properties panel.

mod fields;
mod panel;
mod tool;

pub use tool::TextTool;

use super::api::SketchHit;
use cad_core::DVec2;
use cad_sketch::Sketch;

fn in_quad(p: DVec2, q: &[DVec2; 4], grow: f64) -> bool {
    let c = (q[0] + q[2]) * 0.5;
    (0..4).all(|i| {
        let (a, b) = (q[i], q[(i + 1) % 4]);
        let d = b - a;
        let n = DVec2::new(-d.y, d.x).normalize_or_zero();
        // inside = same side as the centre, grown by `grow`
        let side = (c - a).dot(n).signum();
        (p - a).dot(n) * side >= -grow
    })
}

/// Text entity whose box contains `p` (the box from descender to cap line).
pub fn pick_text(sk: &Sketch, p: DVec2, tol: f64) -> Option<SketchHit> {
    sk.text_ids().into_iter().find(|id| sk.text_layout(*id).is_some_and(|l| in_quad(p, &l.frame, tol))).map(SketchHit::Entity)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pick_inside_text_box() {
        let mut sk = Sketch::new();
        let t = sk.add_text(DVec2::ZERO, "HELLO", 10.0);
        assert_eq!(pick_text(&sk, DVec2::new(5.0, 5.0), 0.1), Some(SketchHit::Entity(t)));
        assert_eq!(pick_text(&sk, DVec2::new(5.0, 30.0), 0.1), None);
    }
}
