//! Annotation tools: dimensions, notes, center marks, centerlines.

use super::views::{ClickOutcome, ToolCtx};
use super::{DimKind, DimPick, DrawTool};
use crate::drawing_ui::dims::{angle_points, line_intersection, linear_offset, on_circle_toward};
use crate::drawing_ui::features::SnapKind;
use crate::drawing_ui::hit::view_at;
use crate::drawing_ui::snap::{pick_edge, snap_point, to_local, EdgePick};
use cad_core::DVec2;
use cad_drawing::annotation::{AnchorPoint, AnnotationKind, LinearOrientation};
use cad_drawing::{Drawing, View, ViewId};

/// What is under the cursor in a view: a snap point beats an edge.
pub fn pick_in_view(c: &ToolCtx, view: ViewId, p: DVec2) -> Option<DimPick> {
    let v = c.drawing.view(view).ok()?;
    let f = c.cache.features(view)?;
    if let Some(s) = snap_point(f, v, p, c.tol) {
        if s.kind == SnapKind::Center
            && let Some(circ) = f.circles.iter().find(|ci| (ci.center - s.local).length() < 1e-6)
        {
            return Some(DimPick::Circle(circ.center, circ.radius));
        }
        return Some(DimPick::Point(s.local));
    }
    match pick_edge(f, v, p, c.tol)? {
        EdgePick::Line { a, b } => Some(DimPick::Line(a, b)),
        EdgePick::Circle { center, radius } => Some(DimPick::Circle(center, radius)),
    }
}

fn orientation(k: DimKind) -> LinearOrientation {
    match k {
        DimKind::Horizontal => LinearOrientation::Horizontal,
        DimKind::Vertical => LinearOrientation::Vertical,
        _ => LinearOrientation::Aligned,
    }
}

/// Build the dimension once all picks are made, placed at sheet point `p`.
pub fn build_dimension(kind: DimKind, v: &View, picks: &[DimPick], p: DVec2) -> Option<AnnotationKind> {
    match (kind, picks) {
        (DimKind::Horizontal | DimKind::Vertical | DimKind::Aligned, [DimPick::Point(a), DimPick::Point(b)] | [DimPick::Line(a, b)]) => {
            let o = orientation(kind);
            let offset = linear_offset(v.to_sheet(*a), v.to_sheet(*b), o, p);
            Some(AnnotationKind::Linear { p1: (*a).into(), p2: (*b).into(), orientation: o, offset, text_override: None })
        }
        (DimKind::Radius, [DimPick::Circle(c, r)]) => {
            Some(AnnotationKind::Radius { center: (*c).into(), on_circle: on_circle_toward(*c, *r, to_local(v, p)).into(), text_override: None })
        }
        (DimKind::Diameter, [DimPick::Circle(c, r)]) => {
            Some(AnnotationKind::Diameter { center: (*c).into(), on_circle: on_circle_toward(*c, *r, to_local(v, p)).into(), text_override: None })
        }
        (DimKind::Angle, [DimPick::Line(a1, a2), DimPick::Line(b1, b2)]) => {
            let vertex = line_intersection(*a1, *a2, *b1, *b2)?;
            let (p1, p2) = angle_points(vertex, *a2 - *a1, *b2 - *b1, to_local(v, p));
            let radius = (v.to_sheet(vertex) - p).length().max(3.0);
            Some(AnnotationKind::Angle { vertex: vertex.into(), p1: p1.into(), p2: p2.into(), radius, text_override: None })
        }
        _ => None,
    }
}

/// Picks needed before the placement click.
fn complete(kind: DimKind, picks: &[DimPick]) -> bool {
    match kind {
        DimKind::Horizontal | DimKind::Vertical | DimKind::Aligned => matches!(picks, [DimPick::Point(_), DimPick::Point(_)] | [DimPick::Line(..)]),
        DimKind::Radius | DimKind::Diameter => matches!(picks, [DimPick::Circle(..)]),
        DimKind::Angle => matches!(picks, [DimPick::Line(..), DimPick::Line(..)]),
    }
}

/// Whether a pick is acceptable as the next pick.
fn accepts(kind: DimKind, picks: &[DimPick], pick: &DimPick) -> bool {
    match kind {
        DimKind::Horizontal | DimKind::Vertical | DimKind::Aligned => match picks {
            [] => matches!(pick, DimPick::Point(_) | DimPick::Line(..)),
            [DimPick::Point(_)] => matches!(pick, DimPick::Point(_)),
            _ => false,
        },
        DimKind::Radius | DimKind::Diameter => picks.is_empty() && matches!(pick, DimPick::Circle(..)),
        DimKind::Angle => picks.len() < 2 && matches!(pick, DimPick::Line(..)),
    }
}

/// Circle-center snap → Point for linear dimensions.
fn as_point_pick(kind: DimKind, pick: DimPick) -> DimPick {
    match (kind, pick) {
        (DimKind::Horizontal | DimKind::Vertical | DimKind::Aligned, DimPick::Circle(c, _)) => DimPick::Point(c),
        _ => pick,
    }
}

pub fn click(tool: &mut DrawTool, c: &mut ToolCtx, p: DVec2) -> ClickOutcome {
    match tool {
        DrawTool::Dim { kind, view, picks } => {
            let kind = *kind;
            if let Some(vid) = *view
                && complete(kind, picks)
            {
                let Ok(v) = c.drawing.view(vid) else { return ClickOutcome::status("View no longer exists") };
                let Some(a) = build_dimension(kind, v, picks, p) else { return ClickOutcome::status("Cannot build this dimension (parallel lines?)") };
                c.drawing.add_annotation(Some(vid), a);
                picks.clear();
                *view = None;
                return ClickOutcome { changed: true, ..Default::default() };
            }
            let vid = match *view {
                Some(v) => v,
                None => match view_at(c.drawing, c.cache, p, c.tol) {
                    Some(v) => v,
                    None => return ClickOutcome::status("Click geometry inside a view"),
                },
            };
            let Some(pick) = pick_in_view(c, vid, p).map(|pk| as_point_pick(kind, pk)) else { return ClickOutcome::status("Nothing to dimension here") };
            if !accepts(kind, picks, &pick) {
                return ClickOutcome::status("That geometry does not fit this dimension");
            }
            picks.push(pick);
            *view = Some(vid);
            ClickOutcome::default()
        }
        DrawTool::Note => {
            let text = if c.note_text.trim().is_empty() { "NOTE".to_string() } else { c.note_text.to_string() };
            c.drawing.add_annotation(None, AnnotationKind::Note { position: AnchorPoint::from(p), text, height: 0.0 });
            ClickOutcome { changed: true, ..Default::default() }
        }
        DrawTool::CenterMark => {
            let Some(vid) = view_at(c.drawing, c.cache, p, c.tol) else { return ClickOutcome::status("Click a circle inside a view") };
            match pick_in_view(c, vid, p) {
                Some(DimPick::Circle(center, r)) => {
                    let size = c.drawing.view(vid).map(|v| r * v.scale + 2.0).unwrap_or(5.0);
                    c.drawing.add_annotation(Some(vid), AnnotationKind::CenterMark { center: center.into(), size });
                    ClickOutcome { changed: true, ..Default::default() }
                }
                _ => ClickOutcome::status("Click a circle or arc"),
            }
        }
        DrawTool::Centerline { view, first } => {
            let vid = match *view {
                Some(v) => v,
                None => match view_at(c.drawing, c.cache, p, c.tol) {
                    Some(v) => v,
                    None => return ClickOutcome::status("Click inside a view"),
                },
            };
            let Ok(v) = c.drawing.view(vid) else { return ClickOutcome::status("View no longer exists") };
            let q = match pick_in_view(c, vid, p) {
                Some(DimPick::Point(q)) | Some(DimPick::Circle(q, _)) => q,
                _ => to_local(v, p),
            };
            match *first {
                None => {
                    *view = Some(vid);
                    *first = Some(q);
                    ClickOutcome::default()
                }
                Some(a) => {
                    c.drawing.add_annotation(Some(vid), AnnotationKind::Centerline { p1: a.into(), p2: q.into() });
                    *view = None;
                    *first = None;
                    ClickOutcome { changed: true, ..Default::default() }
                }
            }
        }
        _ => ClickOutcome::default(),
    }
}

/// Temporary annotation shown while placing a dimension.
pub fn preview(tool: &DrawTool, d: &Drawing, p: DVec2) -> Option<(ViewId, AnnotationKind)> {
    match tool {
        DrawTool::Dim { kind, view: Some(vid), picks } if complete(*kind, picks) => {
            let v = d.view(*vid).ok()?;
            build_dimension(*kind, v, picks, p).map(|a| (*vid, a))
        }
        DrawTool::Centerline { view: Some(vid), first: Some(a) } => {
            let v = d.view(*vid).ok()?;
            Some((*vid, AnnotationKind::Centerline { p1: (*a).into(), p2: to_local(v, p).into() }))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::views::BaseViewForm;
    use super::*;
    use crate::drawing_ui::cache::GeometryCache;
    use crate::drawing_ui::test_util::box_body;
    use cad_drawing::{Sheet, ViewOrientation};

    #[test]
    fn horizontal_dimension_between_snapped_corners() {
        let mut d = Drawing::new(Sheet::default());
        let vid = d.add_base_view(ViewOrientation::Front, DVec2::new(100.0, 100.0), 1.0);
        let src = [box_body(40.0, 20.0, 10.0)];
        let mut cache = GeometryCache::default();
        cache.update_now(&d, &src);
        let form = BaseViewForm::default();
        let mut c = ToolCtx { drawing: &mut d, cache: &cache, sources: &src, tol: 2.0, form: &form, note_text: "" };
        let mut tool = DrawTool::Dim { kind: DimKind::Horizontal, view: None, picks: Vec::new() };
        // View-local corners are (±20, ±5); click near (80.5, 95.4) → snaps to (-20,-5).
        click(&mut tool, &mut c, DVec2::new(80.5, 95.4));
        click(&mut tool, &mut c, DVec2::new(119.2, 104.6));
        let pv = preview(&tool, c.drawing, DVec2::new(100.0, 120.0)).unwrap();
        assert_eq!(pv.0, vid);
        let out = click(&mut tool, &mut c, DVec2::new(100.0, 120.0));
        assert!(out.changed);
        let a = &c.drawing.annotations[0];
        assert!((a.measured_value().unwrap() - 40.0).abs() < 1e-9);
        let AnnotationKind::Linear { offset, .. } = a.kind else { panic!() };
        assert!((offset - 15.0).abs() < 1e-9, "{offset}");
    }

    #[test]
    fn edge_pick_dimensions_and_angles() {
        let v = View::new(ViewId(1), cad_drawing::ViewKind::Base { orientation: ViewOrientation::Front }, DVec2::ZERO, 1.0);
        let lin = build_dimension(DimKind::Aligned, &v, &[DimPick::Line(DVec2::ZERO, DVec2::new(3.0, 4.0))], DVec2::new(0.0, 5.0)).unwrap();
        let ann = cad_drawing::Annotation { id: 1, view: None, kind: lin };
        assert!((ann.measured_value().unwrap() - 5.0).abs() < 1e-12);
        let ang = build_dimension(DimKind::Angle, &v, &[DimPick::Line(DVec2::ZERO, DVec2::new(10.0, 0.0)), DimPick::Line(DVec2::new(0.0, 0.0), DVec2::new(5.0, 5.0))], DVec2::new(8.0, 2.0)).unwrap();
        let ann = cad_drawing::Annotation { id: 2, view: None, kind: ang };
        assert!((ann.measured_value().unwrap() - std::f64::consts::FRAC_PI_4).abs() < 1e-9);
        let dia = build_dimension(DimKind::Diameter, &v, &[DimPick::Circle(DVec2::ZERO, 3.0)], DVec2::new(0.0, 10.0)).unwrap();
        let ann = cad_drawing::Annotation { id: 3, view: None, kind: dia };
        assert!((ann.measured_value().unwrap() - 6.0).abs() < 1e-12);
        assert!(!accepts(DimKind::Radius, &[], &DimPick::Point(DVec2::ZERO)));
    }
}
