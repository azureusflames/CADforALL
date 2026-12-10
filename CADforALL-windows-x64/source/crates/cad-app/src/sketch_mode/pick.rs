//! Plane-space picking of sketch items (glyphs, points, dimension texts, curves).

use super::api::SketchHit;
use super::editor::SketchEditor;
use super::overlay::glyphs::{layout, GLYPH_PICK_PX};
use cad_core::DVec2;
use cad_sketch::geom::closest_point;

/// Text hit radius in pixels.
const DIM_PICK_PX: f64 = 16.0;

impl SketchEditor {
    /// Item under plane point `p` (`tol` in mm).
    pub fn pick(&self, p: DVec2, tol: f64) -> Option<SketchHit> {
        let px = self.pixel_size;
        let glyph = layout(&self.sketch, px, self.show_coincident_glyphs)
            .into_iter()
            .map(|g| (g.constraint, (g.pos - p).length()))
            .filter(|(_, d)| *d <= GLYPH_PICK_PX * px)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((c, _)) = glyph {
            return Some(SketchHit::Constraint(c));
        }
        let sk = &self.sketch;
        let point = sk
            .entities
            .values()
            .filter_map(|e| sk.point_pos(e.id).map(|q| (e.id, (q - p).length())))
            .filter(|(_, d)| *d <= tol)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((id, _)) = point {
            return Some(SketchHit::Entity(id));
        }
        let dim = sk
            .constraints
            .values()
            .filter(|c| c.dimension.is_some())
            .filter_map(|c| self.dim_label(c.id).map(|l| (c.id, (l - p).length())))
            .filter(|(_, d)| *d <= DIM_PICK_PX * px)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((id, _)) = dim {
            return Some(SketchHit::Dimension(id));
        }
        sk.curve_ids()
            .into_iter()
            .filter_map(|id| sk.entity_curve(id).map(|c| (id, closest_point(&c, p).distance)))
            .filter(|(_, d)| *d <= tol)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| SketchHit::Entity(id))
            .or_else(|| super::text::pick_text(sk, p, tol))
    }
}
