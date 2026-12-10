//! Convenience constructors for entities and constraints.

use super::{Constraint, ConstraintKind, Dimension, Entity, Geometry, Sketch, SplineKind};
use cad_core::DVec2;

impl Sketch {
    /// Insert an entity with a fresh id.
    pub fn add_entity(&mut self, geom: Geometry) -> u64 {
        let id = self.alloc_id();
        self.entities.insert(id, Entity { id, geom, construction: false, external: false });
        id
    }

    pub fn add_point(&mut self, pos: DVec2) -> u64 {
        self.add_entity(Geometry::Point { pos })
    }

    /// New line with two new end points.
    pub fn add_line(&mut self, a: DVec2, b: DVec2) -> u64 {
        let p1 = self.add_point(a);
        let p2 = self.add_point(b);
        self.add_line_between(p1, p2)
    }

    /// New line between existing points.
    pub fn add_line_between(&mut self, p1: u64, p2: u64) -> u64 {
        self.add_entity(Geometry::Line { p1, p2 })
    }

    pub fn add_circle(&mut self, center: DVec2, radius: f64) -> u64 {
        let c = self.add_point(center);
        self.add_entity(Geometry::Circle { center: c, radius })
    }

    /// New arc with new centre / end points. `end` is projected onto the circle.
    pub fn add_arc(&mut self, center: DVec2, start: DVec2, end: DVec2, ccw: bool) -> u64 {
        let r = (start - center).length();
        let d = end - center;
        let end = if d.length() > 1e-12 { center + d.normalize() * r } else { end };
        let c = self.add_point(center);
        let s = self.add_point(start);
        let e = self.add_point(end);
        self.add_arc_between(c, s, e, ccw)
    }

    pub fn add_arc_between(&mut self, center: u64, start: u64, end: u64, ccw: bool) -> u64 {
        self.add_entity(Geometry::Arc { center, start, end, ccw })
    }

    pub fn add_ellipse(&mut self, center: DVec2, major_end: DVec2, minor_radius: f64) -> u64 {
        let c = self.add_point(center);
        let m = self.add_point(major_end);
        self.add_entity(Geometry::Ellipse { center: c, major: m, minor_radius })
    }

    /// New text with a new anchor point at `at`; returns the text entity id.
    pub fn add_text(&mut self, at: DVec2, text: &str, height: f64) -> u64 {
        let a = self.add_point(at);
        self.add_entity(Geometry::Text(super::SketchText::new(a, text, height)))
    }

    pub fn add_spline(&mut self, pts: &[DVec2], kind: SplineKind, degree: usize) -> u64 {
        let points = pts.iter().map(|p| self.add_point(*p)).collect();
        self.add_entity(Geometry::Spline { points, kind, degree })
    }

    /// Add a geometric constraint.
    pub fn add_constraint(&mut self, kind: ConstraintKind) -> u64 {
        let id = self.alloc_id();
        self.constraints.insert(id, Constraint { id, kind, dimension: None });
        id
    }

    /// Add a driving dimension with a literal value (internal units).
    pub fn add_dimension(&mut self, kind: ConstraintKind, value: f64) -> u64 {
        let expr = if kind.is_angular() { format!("{} deg", value.to_degrees()) } else { format!("{value} mm") };
        self.add_dimension_expr(kind, &expr, value)
    }

    /// Add a driving dimension with an expression and its current value.
    pub fn add_dimension_expr(&mut self, kind: ConstraintKind, expr: &str, value: f64) -> u64 {
        let id = self.alloc_id();
        let dimension = Some(Dimension { expr: expr.to_string(), value, driven: false, label: None });
        self.constraints.insert(id, Constraint { id, kind, dimension });
        id
    }

    /// Add a driven (reference) dimension; its value is updated by `solve`.
    pub fn add_driven_dimension(&mut self, kind: ConstraintKind) -> u64 {
        let id = self.alloc_id();
        let dimension = Some(Dimension { expr: String::new(), value: 0.0, driven: true, label: None });
        self.constraints.insert(id, Constraint { id, kind, dimension });
        id
    }

    /// Lock an entity at its current position.
    pub fn fix(&mut self, entity: u64) -> u64 {
        let values = self.deep_params(entity).into_iter().map(|k| self.param_value(k)).collect();
        self.add_constraint(ConstraintKind::Fix { entity, values })
    }

    pub fn set_construction(&mut self, id: u64, construction: bool) {
        if let Some(e) = self.entities.get_mut(&id) {
            e.construction = construction;
        }
    }

    pub fn set_external(&mut self, id: u64, external: bool) {
        if let Some(e) = self.entities.get_mut(&id) {
            e.external = external;
        }
    }

    /// Set the value of a dimensional constraint (keeps the expression in sync with a literal).
    pub fn set_dimension_value(&mut self, cid: u64, value: f64) {
        if let Some(c) = self.constraints.get_mut(&cid) {
            let angular = c.kind.is_angular();
            if let Some(d) = c.dimension.as_mut() {
                d.value = value;
                d.expr = if angular { format!("{} deg", value.to_degrees()) } else { format!("{value} mm") };
            }
        }
    }
}

impl Sketch {
    /// Add a tangency constraint, choosing internal/external tangency for two
    /// circles/arcs from the current geometry.
    pub fn add_tangent(&mut self, a: u64, b: u64) -> u64 {
        let internal = match (self.circle_of(a), self.circle_of(b)) {
            (Some((c1, r1)), Some((c2, r2))) => {
                let d = (c1 - c2).length();
                (d - (r1 - r2).abs()).abs() < (d - (r1 + r2)).abs()
            }
            _ => false,
        };
        self.add_constraint(ConstraintKind::Tangent { a, b, internal })
    }
}
