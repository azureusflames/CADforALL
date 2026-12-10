//! View placement math: projected-view side and alignment, base-view scale
//! suggestion, model extents in a view frame, section-line snapping, labels.

use cad_core::{BBox3, DVec2, DVec3};
use cad_drawing::{Drawing, Side, SourceBody, ViewFrame, ViewKind};

/// Standard drawing scales, largest first.
pub const STANDARD_SCALES: [f64; 15] = [20.0, 10.0, 5.0, 4.0, 2.0, 1.0, 0.5, 0.4, 0.25, 0.2, 0.1, 0.05, 0.02, 0.01, 0.005];

/// Side of the parent a projected view goes to, from the drag direction (sheet mm).
pub fn side_from_offset(delta: DVec2) -> Side {
    if delta.x.abs() >= delta.y.abs() {
        if delta.x >= 0.0 { Side::Right } else { Side::Left }
    } else if delta.y >= 0.0 {
        Side::Above
    } else {
        Side::Below
    }
}

/// Projected views stay aligned with their parent: only the coordinate
/// along the projection direction follows the cursor.
pub fn projected_position(parent: DVec2, side: Side, cursor: DVec2) -> DVec2 {
    match side {
        Side::Right | Side::Left => DVec2::new(cursor.x, parent.y),
        Side::Above | Side::Below => DVec2::new(parent.x, cursor.y),
    }
}

/// Constrain a dragged view position: projected views keep their alignment.
pub fn constrain_move(kind: &ViewKind, parent_pos: Option<DVec2>, wanted: DVec2) -> DVec2 {
    match (kind, parent_pos) {
        (ViewKind::Projected { side, .. }, Some(pp)) => projected_position(pp, *side, wanted),
        _ => wanted,
    }
}

/// World bbox of all source bodies.
pub fn sources_bbox(sources: &[SourceBody]) -> BBox3 {
    BBox3::from_points(sources.iter().flat_map(|b| b.mesh.positions.iter().map(|p| b.transform.transform_point3(*p))))
}

/// 2D extents (min, max) of the model in a view frame, relative to the
/// common anchor (bbox center) used by cad-drawing.
pub fn model_extent(sources: &[SourceBody], frame: &ViewFrame) -> Option<(DVec2, DVec2)> {
    let b = sources_bbox(sources);
    if b.is_empty() {
        return None;
    }
    let c = b.center();
    let corners = (0..8).map(|i| DVec3::new(if i & 1 == 0 { b.min.x } else { b.max.x }, if i & 2 == 0 { b.min.y } else { b.max.y }, if i & 4 == 0 { b.min.z } else { b.max.z }));
    let pts: Vec<DVec2> = corners.map(|p| frame.project(p, c)).collect();
    let lo = pts.iter().copied().fold(DVec2::splat(f64::INFINITY), DVec2::min);
    let hi = pts.iter().copied().fold(DVec2::splat(f64::NEG_INFINITY), DVec2::max);
    Some((lo, hi))
}

/// Largest standard scale at which `size` (model mm) fits in `fraction` of the drawing area.
pub fn suggest_scale(size: DVec2, area: DVec2, fraction: f64) -> f64 {
    STANDARD_SCALES
        .iter()
        .copied()
        .find(|s| size.x * s <= area.x * fraction && size.y * s <= area.y * fraction)
        .unwrap_or(*STANDARD_SCALES.last().unwrap_or(&1.0))
}

/// Snap a cutting line to horizontal / vertical when within 5°.
pub fn snap_line(a: DVec2, b: DVec2) -> DVec2 {
    let d = b - a;
    let ang = d.y.atan2(d.x).abs();
    let tol = 5f64.to_radians();
    if ang < tol || (std::f64::consts::PI - ang) < tol {
        DVec2::new(b.x, a.y)
    } else if (ang - std::f64::consts::FRAC_PI_2).abs() < tol {
        DVec2::new(a.x, b.y)
    } else {
        b
    }
}

/// Next free section / detail label: A, B, … (skipping I, O, Q), then AA, AB, …
pub fn next_label(d: &Drawing) -> String {
    let used: Vec<&str> = d.views.iter().filter(|v| matches!(v.kind, ViewKind::Section { .. } | ViewKind::Detail { .. })).map(|v| v.label.as_str()).collect();
    let letters: Vec<char> = ('A'..='Z').filter(|c| !matches!(c, 'I' | 'O' | 'Q')).collect();
    let single = letters.iter().map(|c| c.to_string());
    let double = letters.iter().flat_map(|a| letters.iter().map(move |b| format!("{a}{b}")));
    single.chain(double).find(|l| !used.contains(&l.as_str())).unwrap_or_else(|| "X".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing_ui::test_util::box_body;
    use cad_drawing::{Sheet, ViewOrientation};

    #[test]
    fn projected_side_and_alignment() {
        assert_eq!(side_from_offset(DVec2::new(30.0, 5.0)), Side::Right);
        assert_eq!(side_from_offset(DVec2::new(-30.0, 5.0)), Side::Left);
        assert_eq!(side_from_offset(DVec2::new(3.0, 50.0)), Side::Above);
        assert_eq!(side_from_offset(DVec2::new(3.0, -50.0)), Side::Below);
        let parent = DVec2::new(100.0, 80.0);
        assert_eq!(projected_position(parent, Side::Right, DVec2::new(200.0, 95.0)), DVec2::new(200.0, 80.0));
        assert_eq!(projected_position(parent, Side::Above, DVec2::new(110.0, 150.0)), DVec2::new(100.0, 150.0));
        let k = ViewKind::Projected { parent: cad_drawing::ViewId(1), side: Side::Below };
        assert_eq!(constrain_move(&k, Some(parent), DVec2::new(7.0, 9.0)), DVec2::new(100.0, 9.0));
    }

    #[test]
    fn extents_and_scale() {
        let src = [box_body(100.0, 20.0, 40.0)];
        let (lo, hi) = model_extent(&src, &ViewOrientation::Front.frame()).unwrap();
        assert!((lo - DVec2::new(-50.0, -20.0)).length() < 1e-9 && (hi - DVec2::new(50.0, 20.0)).length() < 1e-9);
        assert_eq!(suggest_scale(hi - lo, DVec2::new(390.0, 277.0), 0.35), 1.0);
        assert_eq!(suggest_scale(DVec2::new(1000.0, 100.0), DVec2::new(390.0, 277.0), 0.35), 0.1);
        assert_eq!(suggest_scale(DVec2::new(5.0, 5.0), DVec2::new(390.0, 277.0), 0.35), 10.0);
    }

    #[test]
    fn line_snap_and_labels() {
        assert_eq!(snap_line(DVec2::ZERO, DVec2::new(10.0, 0.5)), DVec2::new(10.0, 0.0));
        assert_eq!(snap_line(DVec2::ZERO, DVec2::new(-0.3, -8.0)), DVec2::new(0.0, -8.0));
        assert_eq!(snap_line(DVec2::ZERO, DVec2::new(5.0, 5.0)), DVec2::new(5.0, 5.0));
        let mut d = Drawing::new(Sheet::default());
        assert_eq!(next_label(&d), "A");
        let b = d.add_base_view(ViewOrientation::Front, DVec2::ZERO, 1.0);
        d.add_section_view(b, [DVec2::ZERO, DVec2::X], DVec2::ZERO, "A").unwrap();
        d.add_detail_view(b, DVec2::ZERO, 1.0, DVec2::ZERO, 2.0, "B").unwrap();
        assert_eq!(next_label(&d), "C");
    }
}
