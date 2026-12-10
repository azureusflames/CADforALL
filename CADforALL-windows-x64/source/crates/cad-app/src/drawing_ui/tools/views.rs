//! View tools: base, projected, section and detail views.

use super::DrawTool;
use crate::drawing_ui::cache::GeometryCache;
use crate::drawing_ui::hit::view_at;
use crate::drawing_ui::placement::{model_extent, next_label, projected_position, side_from_offset, snap_line, suggest_scale};
use crate::drawing_ui::snap::{snap_point, to_local};
use cad_core::DVec2;
use cad_drawing::{Drawing, SourceBody, ViewId, ViewKind, ViewOrientation};

pub const ORIENTATIONS: [(ViewOrientation, &str); 7] = [
    (ViewOrientation::Front, "Front"),
    (ViewOrientation::Top, "Top"),
    (ViewOrientation::Right, "Right"),
    (ViewOrientation::Back, "Back"),
    (ViewOrientation::Bottom, "Bottom"),
    (ViewOrientation::Left, "Left"),
    (ViewOrientation::Isometric, "Isometric"),
];

/// Options of the base-view tool (edited in the panel).
#[derive(Clone, Debug, PartialEq)]
pub struct BaseViewForm {
    pub orientation: usize,
    pub auto_scale: bool,
    pub scale: f64,
    pub show_hidden: bool,
}

impl Default for BaseViewForm {
    fn default() -> Self {
        BaseViewForm { orientation: 0, auto_scale: true, scale: 1.0, show_hidden: false }
    }
}

impl BaseViewForm {
    pub fn orientation(&self) -> ViewOrientation {
        ORIENTATIONS[self.orientation.min(ORIENTATIONS.len() - 1)].0
    }
    /// Scale to use for the model on this sheet.
    pub fn effective_scale(&self, d: &Drawing, sources: &[SourceBody]) -> f64 {
        if !self.auto_scale {
            return self.scale.max(1e-6);
        }
        let (lo, hi) = d.sheet.frame();
        let area = DVec2::new(hi[0] - lo[0], hi[1] - lo[1]);
        match model_extent(sources, &self.orientation().frame()) {
            Some((a, b)) => suggest_scale(b - a, area, 0.3),
            None => 1.0,
        }
    }
}

pub struct ToolCtx<'a> {
    pub drawing: &'a mut Drawing,
    pub cache: &'a GeometryCache,
    pub sources: &'a [SourceBody],
    /// Snap / pick tolerance in sheet mm.
    pub tol: f64,
    pub form: &'a BaseViewForm,
    pub note_text: &'a str,
}

/// Outcome of a tool click.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClickOutcome {
    pub changed: bool,
    pub status: Option<String>,
    pub created_view: Option<ViewId>,
}

impl ClickOutcome {
    pub fn status(s: impl Into<String>) -> Self {
        ClickOutcome { status: Some(s.into()), ..Default::default() }
    }
    pub fn created(id: ViewId) -> Self {
        ClickOutcome { changed: true, created_view: Some(id), status: None }
    }
}

/// Snap a click to a feature of `view` if one is close, else the raw local point.
fn local_point(c: &ToolCtx, view: ViewId, p: DVec2) -> Option<DVec2> {
    let v = c.drawing.view(view).ok()?;
    let snapped = c.cache.features(view).and_then(|f| snap_point(f, v, p, c.tol)).map(|s| s.local);
    Some(snapped.unwrap_or_else(|| to_local(v, p)))
}

/// Position of a new projected view for the cursor.
pub fn projected_target(d: &Drawing, parent: ViewId, p: DVec2) -> Option<(cad_drawing::Side, DVec2)> {
    let pv = d.view(parent).ok()?;
    let side = side_from_offset(p - pv.position);
    Some((side, projected_position(pv.position, side, p)))
}

pub fn click(tool: &mut DrawTool, c: &mut ToolCtx, p: DVec2) -> ClickOutcome {
    match tool {
        DrawTool::BaseView => {
            if c.sources.is_empty() {
                return ClickOutcome::status("The source part studio has no bodies");
            }
            let scale = c.form.effective_scale(c.drawing, c.sources);
            let id = c.drawing.add_base_view(c.form.orientation(), p, scale);
            if let Ok(v) = c.drawing.view_mut(id) {
                v.show_hidden = c.form.show_hidden;
            }
            *tool = DrawTool::Projected { parent: Some(id) };
            ClickOutcome::created(id)
        }
        DrawTool::Projected { parent } => match parent {
            None => {
                *parent = view_at(c.drawing, c.cache, p, 2.0);
                if parent.is_none() { ClickOutcome::status("Click inside a view") } else { ClickOutcome::default() }
            }
            Some(pid) => {
                let Some((side, pos)) = projected_target(c.drawing, *pid, p) else { return ClickOutcome::status("View no longer exists") };
                match c.drawing.add_projected_view(*pid, side, pos) {
                    Ok(id) => {
                        if let (Ok(src), Ok(v)) = (c.drawing.view(*pid).map(|v| v.show_hidden), c.drawing.view_mut(id)) {
                            v.show_hidden = src;
                        }
                        ClickOutcome::created(id)
                    }
                    Err(e) => ClickOutcome::status(e.to_string()),
                }
            }
        },
        DrawTool::Section { parent, line } => {
            let Some(pid) = *parent else {
                *parent = view_at(c.drawing, c.cache, p, 2.0);
                return if parent.is_none() { ClickOutcome::status("Click inside a view") } else { ClickOutcome::default() };
            };
            if line.len() < 2 {
                let Some(q) = local_point(c, pid, p) else { return ClickOutcome::status("View no longer exists") };
                let q = if let [a] = line[..] { snap_line(a, q) } else { q };
                if line.first().is_some_and(|a| (*a - q).length() < 1e-6) {
                    return ClickOutcome::status("The cutting line needs two different points");
                }
                line.push(q);
                return ClickOutcome::default();
            }
            let label = next_label(c.drawing);
            let pos = section_position(c.drawing, pid, [line[0], line[1]], p);
            match c.drawing.add_section_view(pid, [line[0], line[1]], pos, &label) {
                Ok(id) => {
                    *tool = DrawTool::Select;
                    ClickOutcome::created(id)
                }
                Err(e) => ClickOutcome::status(e.to_string()),
            }
        }
        DrawTool::Detail { parent, center, radius } => {
            let Some(pid) = *parent else {
                *parent = view_at(c.drawing, c.cache, p, 2.0);
                return if parent.is_none() { ClickOutcome::status("Click inside a view") } else { ClickOutcome::default() };
            };
            let Some(q) = local_point(c, pid, p) else { return ClickOutcome::status("View no longer exists") };
            match (*center, *radius) {
                (None, _) => *center = Some(q),
                (Some(ctr), None) => {
                    let r = (q - ctr).length();
                    if r < 1e-6 {
                        return ClickOutcome::status("Radius must be positive");
                    }
                    *radius = Some(r);
                }
                (Some(ctr), Some(r)) => {
                    let scale = c.drawing.view(pid).map(|v| v.scale * 2.0).unwrap_or(2.0);
                    let label = next_label(c.drawing);
                    return match c.drawing.add_detail_view(pid, ctr, r, p, scale, &label) {
                        Ok(id) => {
                            *tool = DrawTool::Select;
                            ClickOutcome::created(id)
                        }
                        Err(e) => ClickOutcome::status(e.to_string()),
                    };
                }
            }
            ClickOutcome::default()
        }
        _ => ClickOutcome::default(),
    }
}

/// Section views of horizontal / vertical cuts stay aligned with the parent.
pub fn section_position(d: &Drawing, parent: ViewId, line: [DVec2; 2], p: DVec2) -> DVec2 {
    let Ok(pv) = d.view(parent) else { return p };
    let dir = line[1] - line[0];
    if dir.y.abs() < 1e-9 {
        DVec2::new(pv.position.x, p.y)
    } else if dir.x.abs() < 1e-9 {
        DVec2::new(p.x, pv.position.y)
    } else {
        p
    }
}

/// Delete views (with their dependent views and annotations).
pub fn delete_views(d: &mut Drawing, ids: &[ViewId]) -> usize {
    let mut dead: Vec<ViewId> = ids.to_vec();
    loop {
        let more: Vec<ViewId> = d.views.iter().filter(|v| !dead.contains(&v.id) && v.kind.parent().is_some_and(|p| dead.contains(&p))).map(|v| v.id).collect();
        if more.is_empty() {
            break;
        }
        dead.extend(more);
    }
    let before = d.views.len();
    d.views.retain(|v| !dead.contains(&v.id));
    d.annotations.retain(|a| a.view.is_none_or(|v| !dead.contains(&v)));
    before - d.views.len()
}

/// Move a view; projected children follow so they stay aligned.
pub fn move_view(d: &mut Drawing, id: ViewId, delta: DVec2) {
    let mut stack = vec![id];
    while let Some(v) = stack.pop() {
        if let Ok(view) = d.view_mut(v) {
            view.position += delta;
        }
        stack.extend(d.views.iter().filter(|c| matches!(c.kind, ViewKind::Projected { parent, .. } if parent == v)).map(|c| c.id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing_ui::test_util::box_body;
    use cad_drawing::annotation::{AnchorPoint, AnnotationKind};
    use cad_drawing::{Sheet, Side};

    #[test]
    fn base_then_projected_and_section_flow() {
        let mut d = Drawing::new(Sheet::default());
        let src = [box_body(40.0, 20.0, 10.0)];
        let mut cache = GeometryCache::default();
        let form = BaseViewForm::default();
        let mut tool = DrawTool::BaseView;
        let base = {
            let mut c = ToolCtx { drawing: &mut d, cache: &cache, sources: &src, tol: 2.0, form: &form, note_text: "" };
            click(&mut tool, &mut c, DVec2::new(100.0, 150.0)).created_view.unwrap()
        };
        assert_eq!(d.view(base).unwrap().scale, 2.0);
        cache.update_now(&d, &src);
        let mut c = ToolCtx { drawing: &mut d, cache: &cache, sources: &src, tol: 2.0, form: &form, note_text: "" };
        let right = click(&mut tool, &mut c, DVec2::new(220.0, 160.0)).created_view.unwrap();
        let v = c.drawing.view(right).unwrap();
        assert_eq!(v.kind, ViewKind::Projected { parent: base, side: Side::Right });
        assert_eq!(v.position, DVec2::new(220.0, 150.0));
        let mut sec = DrawTool::Section { parent: None, line: Vec::new() };
        click(&mut sec, &mut c, DVec2::new(101.0, 151.0));
        click(&mut sec, &mut c, DVec2::new(100.0, 170.0));
        click(&mut sec, &mut c, DVec2::new(100.3, 130.0));
        let DrawTool::Section { line, .. } = &sec else { panic!() };
        assert_eq!(line[1].x, line[0].x, "vertical snap");
        let s = click(&mut sec, &mut c, DVec2::new(300.0, 120.0)).created_view.unwrap();
        assert_eq!(c.drawing.view(s).unwrap().label, "A");
        assert_eq!(c.drawing.view(s).unwrap().position, DVec2::new(300.0, 150.0));
        c.drawing.add_annotation(Some(right), AnnotationKind::Note { position: AnchorPoint::new(0.0, 0.0), text: "x".into(), height: 0.0 });
        move_view(c.drawing, base, DVec2::new(0.0, -10.0));
        assert_eq!(c.drawing.view(right).unwrap().position, DVec2::new(220.0, 140.0));
        assert_eq!(c.drawing.view(s).unwrap().position, DVec2::new(300.0, 150.0));
        assert_eq!(delete_views(c.drawing, &[base]), 3);
        assert!(c.drawing.annotations.is_empty());
    }
}
