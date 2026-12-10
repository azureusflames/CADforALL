//! Read-only queries on a sketch.

use super::{ConstraintKind, Geometry, Sketch};
use crate::geom::convert::build_curve2;
use cad_core::DVec2;
use cad_geom::Curve2;

impl Sketch {
    pub fn geometry(&self, id: u64) -> Option<&Geometry> {
        self.entities.get(&id).map(|e| &e.geom)
    }

    pub fn point_pos(&self, id: u64) -> Option<DVec2> {
        match self.geometry(id)? {
            Geometry::Point { pos } => Some(*pos),
            _ => None,
        }
    }

    pub fn set_point_pos(&mut self, id: u64, p: DVec2) {
        if let Some(Geometry::Point { pos }) = self.entities.get_mut(&id).map(|e| &mut e.geom) {
            *pos = p;
        }
    }

    pub fn line_endpoints(&self, id: u64) -> Option<(DVec2, DVec2)> {
        match self.geometry(id)? {
            Geometry::Line { p1, p2 } => Some((self.point_pos(*p1)?, self.point_pos(*p2)?)),
            _ => None,
        }
    }

    /// Centre and radius of a circle or arc.
    pub fn circle_of(&self, id: u64) -> Option<(DVec2, f64)> {
        match self.geometry(id)? {
            Geometry::Circle { center, radius } => Some((self.point_pos(*center)?, *radius)),
            Geometry::Arc { center, start, .. } => {
                let c = self.point_pos(*center)?;
                Some((c, (self.point_pos(*start)? - c).length()))
            }
            _ => None,
        }
    }

    /// Evaluated curve of a curve entity (None for points / unknown ids).
    pub fn entity_curve(&self, id: u64) -> Option<Curve2> {
        let g = self.geometry(id)?;
        let scalar = match g {
            Geometry::Circle { radius, .. } => *radius,
            Geometry::Ellipse { minor_radius, .. } => *minor_radius,
            _ => 0.0,
        };
        build_curve2(g, &|p| self.point_pos(p), scalar)
    }

    /// Every curve of an entity: one for ordinary curves, all glyph outline curves
    /// for a text (empty for points / unknown ids / unreadable fonts).
    pub fn entity_curves(&self, id: u64) -> Vec<Curve2> {
        match self.geometry(id) {
            Some(Geometry::Text(t)) => self.point_pos(t.anchor).map(|a| t.curves(a)).unwrap_or_default(),
            _ => self.entity_curve(id).into_iter().collect(),
        }
    }

    /// Text layout of a text entity (None for other entities or font errors).
    pub fn text_layout(&self, id: u64) -> Option<cad_text::TextLayout> {
        let t = self.geometry(id)?.as_text()?;
        t.layout(self.point_pos(t.anchor)?).ok()
    }

    /// Glyph contours of a text entity as closed polylines (chord tolerance `tol`).
    pub fn text_polylines(&self, id: u64, tol: f64) -> Vec<Vec<DVec2>> {
        let Some(l) = self.text_layout(id) else { return vec![] };
        l.glyphs
            .iter()
            .flat_map(|g| g.contours.iter())
            .map(|c| {
                let mut pts: Vec<DVec2> = vec![];
                for seg in c {
                    let p = match seg {
                        Curve2::BSpline { control, .. } => {
                            // adaptive: a quadratic/cubic piece needs few points at small sizes
                            let len: f64 = control.windows(2).map(|w| (w[1] - w[0]).length()).sum();
                            let n = ((len / tol.max(1e-9)).sqrt().ceil() as usize).clamp(2, 32);
                            (0..=n).map(|i| seg.point_at(i as f64 / n as f64)).collect()
                        }
                        _ => seg.tessellate(tol),
                    };
                    let skip = usize::from(!pts.is_empty());
                    pts.extend(p.into_iter().skip(skip));
                }
                pts
            })
            .collect()
    }

    /// Ids of all text entities.
    pub fn text_ids(&self) -> Vec<u64> {
        self.entities.values().filter(|e| e.geom.is_text()).map(|e| e.id).collect()
    }

    /// Ids of all curve (non-point) entities.
    pub fn curve_ids(&self) -> Vec<u64> {
        self.entities.values().filter(|e| !e.geom.is_point()).map(|e| e.id).collect()
    }

    /// Entities whose geometry references `id`.
    pub fn users_of(&self, id: u64) -> Vec<u64> {
        self.entities.values().filter(|e| e.geom.point_refs().contains(&id)).map(|e| e.id).collect()
    }

    /// Constraints referencing entity `id`.
    pub fn constraints_of(&self, id: u64) -> Vec<u64> {
        self.constraints.values().filter(|c| c.kind.refs().contains(&id)).map(|c| c.id).collect()
    }

    /// Points coincident with `point` through `Coincident` constraints (transitively), including itself.
    pub fn coincident_group(&self, point: u64) -> Vec<u64> {
        let mut group = vec![point];
        let mut i = 0;
        while i < group.len() {
            let p = group[i];
            for c in self.constraints.values() {
                if let ConstraintKind::Coincident { a, b } = c.kind {
                    let other = if a == p { b } else if b == p { a } else { continue };
                    if self.point_pos(other).is_some() && !group.contains(&other) {
                        group.push(other);
                    }
                }
            }
            i += 1;
        }
        group
    }

    /// Open curves having an end point at `point` (directly or via coincidence):
    /// returns `(curve id, end point id used by that curve)`.
    pub fn curves_at_point(&self, point: u64) -> Vec<(u64, u64)> {
        let group = self.coincident_group(point);
        let mut out = Vec::new();
        for e in self.entities.values() {
            if let Some((a, b)) = e.geom.endpoints() {
                for p in [a, b] {
                    if group.contains(&p) {
                        out.push((e.id, p));
                    }
                }
            }
        }
        out
    }

    /// Characteristic size of the sketch (bounding-box diagonal of points, at least 1).
    pub fn characteristic_size(&self) -> f64 {
        let mut lo = DVec2::splat(f64::INFINITY);
        let mut hi = DVec2::splat(f64::NEG_INFINITY);
        let mut rmax: f64 = 0.0;
        for e in self.entities.values() {
            match &e.geom {
                Geometry::Point { pos } => {
                    lo = lo.min(*pos);
                    hi = hi.max(*pos);
                }
                Geometry::Circle { radius, .. } => rmax = rmax.max(radius.abs() * 2.0),
                Geometry::Ellipse { minor_radius, .. } => rmax = rmax.max(minor_radius.abs() * 2.0),
                Geometry::Text(t) => rmax = rmax.max(t.height.abs() * (t.text.chars().count().max(1) as f64)),
                _ => {}
            }
        }
        let diag = if lo.x <= hi.x { (hi - lo).length() } else { 0.0 };
        diag.max(rmax).max(1.0)
    }
}
