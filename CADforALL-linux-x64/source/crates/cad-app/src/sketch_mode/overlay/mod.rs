//! Build the styled [`SketchOverlay`] of the edited sketch: entities coloured
//! by constraint state, dimensions with arrows, and the interactive decor.

pub mod dims;
mod entities;
pub mod glyphs;

use super::api::SketchHit;
use super::dim_value::dimension_text;
use super::editor::SketchEditor;
use super::gesture::Gesture;
use super::infer::glyph_kind;
use super::tools::{Preview, PreviewCx};
use crate::scene::{ConstraintGlyph, DecorLine, DecorRole, GlyphState, SketchDecor, SketchDimension, SketchOverlay, SnapGlyph};
use cad_core::DVec2;
use cad_sketch::infer::SnapKind;

impl SketchEditor {
    pub fn overlay(&self) -> SketchOverlay {
        SketchOverlay {
            id: self.overlay_id,
            origin: self.plane.origin,
            x_dir: self.plane.x_dir,
            y_dir: self.plane.y_dir,
            entities: entities::entities(&self.sketch, &self.report, self.conflicting(), self.pixel_size),
            dimensions: self.dimensions(),
            visible: true,
            active: true,
            decor: self.decor(),
        }
    }

    fn dimensions(&self) -> Vec<SketchDimension> {
        let mut out = vec![];
        for c in self.sketch.constraints.values().filter(|c| c.dimension.is_some()) {
            let Some(label) = self.dim_label(c.id) else { continue };
            let Some(l) = dims::layout(&self.sketch, &c.kind, label, self.pixel_size) else { continue };
            let text = match &self.edit {
                Some(e) if e.constraint == c.id => format!("{}▏", e.text),
                _ => dimension_text(c, &self.units),
            };
            out.push(SketchDimension { id: c.id, anchor: l.anchor, text, lines: l.lines });
        }
        out
    }

    /// The active tool's preview for the current cursor.
    fn preview(&self) -> Preview {
        let mut p = Preview::default();
        if let (Some(t), Some(c)) = (&self.tool, &self.cursor) {
            let cx = PreviewCx { units: &self.units, vars: &self.vars, construction: self.construction_mode, pixel_size: self.pixel_size };
            t.preview(&self.sketch, c, &cx, &mut p);
        }
        p
    }

    fn decor(&self) -> SketchDecor {
        let mut d = SketchDecor {
            selected: self.sel.entities.clone(),
            selected_dimensions: self.sel.constraints.clone(),
            editing_dimension: self.edit.as_ref().map(|e| e.constraint),
            ..Default::default()
        };
        match self.hover {
            Some(SketchHit::Entity(e)) => d.hovered = Some(e),
            Some(SketchHit::Dimension(c)) => d.hovered_dimension = Some(c),
            _ => {}
        }
        // entities related to a hovered or selected constraint
        let focus = self.hover.and_then(SketchHit::constraint).into_iter().chain(self.sel.constraints.iter().copied());
        for c in focus {
            if let Some(con) = self.sketch.constraints.get(&c) {
                d.related.extend(con.kind.refs());
            }
        }
        let conflicts = self.conflicting();
        d.glyphs = glyphs::layout(&self.sketch, self.pixel_size, self.show_coincident_glyphs)
            .into_iter()
            .map(|g| {
                let state = if self.sel.constraints.contains(&g.constraint) {
                    GlyphState::Selected
                } else if self.hover == Some(SketchHit::Constraint(g.constraint)) {
                    GlyphState::Hovered
                } else if conflicts.contains(&g.constraint) {
                    GlyphState::Conflict
                } else {
                    GlyphState::Normal
                };
                ConstraintGlyph { id: g.constraint, pos: g.pos, icon: g.icon, state }
            })
            .collect();
        if let Some(t) = &self.tool {
            d.related.extend(t.picked());
        }
        let p = self.preview();
        d.lines = p.lines;
        d.labels = p.labels;
        d.related.extend(p.emphasize);
        if let Some(src) = p.external
            && let Some((_, c)) = self.ext.curves.iter().find(|(s, _)| *s == src)
        {
            d.lines.push(DecorLine { points: c.tessellate(self.pixel_size), role: DecorRole::Preview, dashed: false });
        }
        self.snap_decor(&mut d);
        if let Gesture::Box { from, to } = &self.gesture {
            let (a, b) = (*from, *to);
            d.lines.push(DecorLine {
                points: vec![a, DVec2::new(b.x, a.y), b, DVec2::new(a.x, b.y), a],
                role: DecorRole::BoxSelect,
                dashed: b.x < a.x,
            });
        }
        d
    }

    /// Snap glyphs and dashed alignment / direction guides.
    fn snap_decor(&self, d: &mut SketchDecor) {
        let Some(c) = &self.cursor else { return };
        let (tmp, _) = self.ext.inference_sketch(&self.sketch);
        for s in &c.snaps {
            d.snaps.push(SnapGlyph { pos: c.pos, kind: glyph_kind(s.kind) });
            let guide_from = match s.kind {
                SnapKind::HorizontalAlign | SnapKind::VerticalAlign => s.targets.first().and_then(|t| tmp.point_pos(*t)),
                SnapKind::Horizontal | SnapKind::Vertical | SnapKind::Perpendicular | SnapKind::Tangent => {
                    self.tool.as_ref().and_then(|t| t.inference()).and_then(|r| r.anchor).and_then(|a| self.sketch.point_pos(a))
                }
                _ => None,
            };
            if let Some(from) = guide_from {
                let dir = (c.pos - from).normalize_or_zero();
                let ext = dir * 20.0 * self.pixel_size;
                d.lines.push(DecorLine { points: vec![from - ext, c.pos + ext], role: DecorRole::Inference, dashed: true });
            }
        }
    }
}
